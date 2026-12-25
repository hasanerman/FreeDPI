pub(crate) mod cdn;
mod desync;
mod dns;
pub(crate) mod tls;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{ReadHalf, WriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub use desync::Method;
pub use dns::Resolver;

pub const PREFERRED_PORT: u16 = 18080;
const HEAD_LIMIT: usize = 16 * 1024;
const HELLO_LIMIT: usize = 64 * 1024;
const MAX_CONNECTIONS: usize = 512;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(7);
const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const FIRST_BYTE_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const SPARE_DELAY: Duration = Duration::from_secs(2);
const BIND_TRIES: usize = 5;

pub struct Server {
    port: u16,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(method: Method, resolver: Arc<Resolver>, only: Option<Arc<Vec<String>>>, excluded: Arc<Vec<String>>) -> io::Result<Self> {
        let listener = listen().await?;
        let port = listener.local_addr()?.port();
        let method = Arc::new(method);
        let limit = Arc::new(Semaphore::new(MAX_CONNECTIONS));
        let task = tokio::spawn(async move {
            loop {
                let Ok(permit) = limit.clone().acquire_owned().await else {
                    break;
                };
                match listener.accept().await {
                    Ok((client, _)) => {
                        let method = method.clone();
                        let resolver = resolver.clone();
                        let rules = Rules { only: only.clone(), excluded: excluded.clone() };
                        tokio::spawn(async move {
                            let _permit = permit;
                            let _ = serve(client, &method, &resolver, &rules).await;
                        });
                    }
                    Err(_) => {
                        drop(permit);
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        });
        Ok(Self { port, task })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub async fn stop(mut self) {
        self.task.abort();
        let _ = (&mut self.task).await;
    }
}

async fn listen() -> io::Result<TcpListener> {
    for attempt in 0..BIND_TRIES {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if let Ok(listener) = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], PREFERRED_PORT))).await {
            return Ok(listener);
        }
    }
    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Rules {
    only: Option<Arc<Vec<String>>>,
    excluded: Arc<Vec<String>>,
}

impl Rules {
    fn bypass(&self, host: &str) -> bool {
        self.only.as_deref().is_none_or(|domains| crate::catalog::covers(domains, host))
            && !crate::catalog::covers(&self.excluded, host)
    }
}

enum Request {
    Connect { host: String, port: u16 },
    Forward { host: String, port: u16, head: Vec<u8> },
}

async fn serve(mut client: TcpStream, method: &Method, resolver: &Resolver, rules: &Rules) -> io::Result<()> {
    client.set_nodelay(true)?;
    let mut first = [0u8; 1];
    if timeout(IO_TIMEOUT, client.peek(&mut first)).await.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?? == 1 && first[0] == 5 {
        return socks(client, method, resolver, rules).await;
    }
    let (head, body) = timeout(IO_TIMEOUT, read_head(&mut client))
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
    let request = parse_request(&head).ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;

    match request {
        Request::Connect { host, port } => {
            let mut upstream = match connect(resolver, &host, port).await {
                Ok(stream) => stream,
                Err(e) => {
                    let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n").await;
                    return Err(e);
                }
            };
            client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
            let hello = read_first(&mut client, &upstream, body).await?;
            let bypass = rules.bypass(&host);
            if bypass && !hello.is_empty() {
                method.send(&mut upstream, &hello).await?;
            } else {
                upstream.write_all(&hello).await?;
            }
            relay(&mut client, &mut upstream, IDLE_TIMEOUT).await?;
        }
        Request::Forward { host, port, head } => {
            let mut upstream = connect(resolver, &host, port).await?;
            let bypass = rules.bypass(&host);
            if bypass && !head.is_empty() {
                method.send(&mut upstream, &head).await?;
            } else {
                upstream.write_all(&head).await?;
            }
            if !body.is_empty() {
                upstream.write_all(&body).await?;
            }
            relay(&mut client, &mut upstream, IDLE_TIMEOUT).await?;
        }
    }
    Ok(())
}

async fn socks(mut client: TcpStream, method: &Method, resolver: &Resolver, rules: &Rules) -> io::Result<()> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut greeting = [0u8; 2];
    timeout(IO_TIMEOUT, client.read_exact(&mut greeting)).await.map_err(|_| invalid())??;
    let mut methods = vec![0u8; greeting[1] as usize];
    timeout(IO_TIMEOUT, client.read_exact(&mut methods)).await.map_err(|_| invalid())??;
    if !methods.contains(&0) {
        client.write_all(&[5, 0xff]).await?;
        return Err(invalid());
    }
    client.write_all(&[5, 0]).await?;

    let mut header = [0u8; 4];
    timeout(IO_TIMEOUT, client.read_exact(&mut header)).await.map_err(|_| invalid())??;
    let host = match header[3] {
        1 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip).await?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        4 => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip).await?;
            std::net::Ipv6Addr::from(ip).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            client.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| invalid())?
        }
        _ => {
            client.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            return Err(invalid());
        }
    };
    let mut port = [0u8; 2];
    client.read_exact(&mut port).await?;
    let port = u16::from_be_bytes(port);
    if header[0] != 5 || header[1] != 1 {
        client.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(invalid());
    }

    let mut upstream = match connect(resolver, &host, port).await {
        Ok(stream) => stream,
        Err(e) => {
            let _ = client.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            return Err(e);
        }
    };
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    let first = read_first(&mut client, &upstream, Vec::new()).await?;
    if rules.bypass(&host) && !first.is_empty() {
        method.send(&mut upstream, &first).await?;
    } else {
        upstream.write_all(&first).await?;
    }
    relay(&mut client, &mut upstream, IDLE_TIMEOUT).await
}

async fn relay(client: &mut TcpStream, upstream: &mut TcpStream, idle: Duration) -> io::Result<()> {
    let started = Instant::now();
    let last = AtomicU64::new(0);
    let (client_read, client_write) = client.split();
    let (upstream_read, upstream_write) = upstream.split();
    let both = async {
        tokio::try_join!(
            pump(client_read, upstream_write, started, &last),
            pump(upstream_read, client_write, started, &last)
        )
        .map(|_| ())
    };
    let quiet = async {
        loop {
            let silent = started.elapsed().saturating_sub(Duration::from_millis(last.load(Ordering::Relaxed)));
            match idle.checked_sub(silent).filter(|left| !left.is_zero()) {
                Some(left) => tokio::time::sleep(left).await,
                None => break,
            }
        }
    };
    tokio::select! {
        result = both => result,
        _ = quiet => Ok(()),
    }
}

async fn pump(mut from: ReadHalf<'_>, mut to: WriteHalf<'_>, started: Instant, last: &AtomicU64) -> io::Result<()> {
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let n = from.read(&mut buffer).await?;
        last.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
        if n == 0 {
            let _ = to.shutdown().await;
            return Ok(());
        }
        to.write_all(&buffer[..n]).await?;
        last.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
}

async fn read_head(stream: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = buf.split_off(end + 4);
            return Ok((buf, rest));
        }
        if buf.len() > HEAD_LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
}

async fn read_first(client: &mut TcpStream, upstream: &TcpStream, body: Vec<u8>) -> io::Result<Vec<u8>> {
    if body.is_empty() {
        tokio::select! {
            ready = timeout(FIRST_BYTE_TIMEOUT, client.readable()) => {
                ready.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
            }
            _ = upstream.readable() => return Ok(body),
        }
    }
    read_client_hello(client, body).await
}

async fn read_client_hello(stream: &mut TcpStream, mut buf: Vec<u8>) -> io::Result<Vec<u8>> {
    let mut chunk = [0u8; 4096];
    loop {
        if !buf.is_empty() {
            if !tls::is_handshake(&buf) {
                return Ok(buf);
            }
            if tls::record_len(&buf).is_some_and(|len| buf.len() >= len) {
                return Ok(buf);
            }
        }
        if buf.len() > HELLO_LIMIT {
            return Ok(buf);
        }
        match timeout(IO_TIMEOUT, stream.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) => return Ok(buf),
            Ok(Ok(n)) => buf.extend_from_slice(&chunk[..n]),
            Ok(Err(e)) => return Err(e),
        }
    }
}

fn parse_request(head: &[u8]) -> Option<Request> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (verb, target, version) = (first.next()?, first.next()?, first.next()?);

    if verb.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target, 443)?;
        return Some(Request::Connect { host, port });
    }

    let rest = target.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = split_host_port(authority, 80)?;

    let mut out = format!("{verb} {path} {version}\r\n");
    for line in lines.filter(|l| !l.is_empty()) {
        let name = line.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        if matches!(name.as_str(), "proxy-connection" | "connection" | "keep-alive" | "proxy-authorization") {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    Some(Request::Forward { host, port, head: out.into_bytes() })
}

fn split_host_port(value: &str, default: u16) -> Option<(String, u16)> {
    if let Some(rest) = value.strip_prefix('[') {
        let (host, tail) = rest.split_once(']')?;
        let port = match tail.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None => default,
        };
        return Some((host.to_string(), port));
    }
    match value.rsplit_once(':') {
        Some((host, port)) => Some((host.to_string(), port.parse().ok()?)),
        None if !value.is_empty() => Some((value.to_string(), default)),
        None => None,
    }
}

async fn connect(resolver: &Resolver, host: &str, port: u16) -> io::Result<TcpStream> {
    let ips = resolver.lookup(host).await?;
    if ips.is_empty() || !ips.iter().all(cdn::cloudflare) {
        return race(&ips, port).await;
    }
    let direct = race(&ips, port);
    let spare = async {
        tokio::time::sleep(SPARE_DELAY).await;
        spare_connect(resolver, host, port, &ips).await
    };
    tokio::pin!(direct, spare);
    tokio::select! {
        result = &mut direct => match result {
            Ok(stream) => Ok(stream),
            Err(error) => spare.await.map_err(|_| error),
        },
        result = &mut spare => match result {
            Ok(stream) => Ok(stream),
            Err(_) => direct.await,
        },
    }
}

async fn spare_connect(resolver: &Resolver, host: &str, port: u16, ips: &[IpAddr]) -> io::Result<TcpStream> {
    let mut spare = Vec::new();
    for name in cdn::CLOUDFLARE_HOSTS {
        if let Ok(found) = resolver.lookup(name).await {
            spare.extend(found.into_iter().filter(|ip| cdn::cloudflare(ip) && !ips.contains(ip)));
        }
    }
    spare.sort();
    spare.dedup();
    let stream = race(&spare, port).await?;
    if let Ok(peer) = stream.peer_addr() {
        let mut known = vec![peer.ip()];
        known.extend_from_slice(ips);
        resolver.remember(host, known);
    }
    crate::log::write(format!("{host}: its addresses were unreachable, connected through another Cloudflare address"));
    Ok(stream)
}

async fn race(ips: &[std::net::IpAddr], port: u16) -> io::Result<TcpStream> {
    let mut tasks = tokio::task::JoinSet::new();
    for (index, ip) in ips.iter().copied().take(6).enumerate() {
        tasks.spawn(async move {
            tokio::time::sleep(Duration::from_millis(index as u64 * 250)).await;
            match timeout(CONNECT_TIMEOUT, TcpStream::connect((ip, port))).await {
                Ok(result) => result,
                Err(_) => Err(io::ErrorKind::TimedOut.into()),
            }
        });
    }
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(stream)) => {
                stream.set_nodelay(true)?;
                return Ok(stream);
            }
            Ok(Err(e)) => last = e,
            Err(_) => {}
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (near, far) = tokio::join!(TcpStream::connect(listener.local_addr().unwrap()), listener.accept());
        (near.unwrap(), far.unwrap().0)
    }

    #[tokio::test]
    async fn does_not_wait_when_the_server_speaks_first() {
        let (_app, mut client) = pair().await;
        let (upstream, mut server) = pair().await;
        server.write_all(b"SSH-2.0-test").await.unwrap();
        let first = timeout(Duration::from_secs(2), read_first(&mut client, &upstream, Vec::new())).await.unwrap().unwrap();
        assert!(first.is_empty());
    }

    #[tokio::test]
    async fn a_stuck_upload_does_not_stop_the_download() {
        let (mut app, mut client) = pair().await;
        let (mut upstream, mut server) = pair().await;
        let task = tokio::spawn(async move { relay(&mut client, &mut upstream, Duration::from_secs(30)).await });
        let block = vec![0u8; 1024 * 1024];
        while timeout(Duration::from_millis(300), app.write(&block)).await.is_ok() {}
        server.write_all(b"still here").await.unwrap();
        let mut answer = [0u8; 10];
        timeout(Duration::from_secs(3), app.read_exact(&mut answer)).await.unwrap().unwrap();
        assert_eq!(&answer, b"still here");
        task.abort();
    }

    #[test]
    fn parses_connect() {
        match parse_request(b"CONNECT discord.com:443 HTTP/1.1\r\nHost: discord.com:443\r\n\r\n") {
            Some(Request::Connect { host, port }) => {
                assert_eq!(host, "discord.com");
                assert_eq!(port, 443);
            }
            _ => panic!("expected connect"),
        }
    }

    #[test]
    fn rewrites_plain_http() {
        let head = b"GET http://example.com:8080/a?b=1 HTTP/1.1\r\nHost: example.com:8080\r\nProxy-Connection: keep-alive\r\n\r\n";
        match parse_request(head) {
            Some(Request::Forward { host, port, head }) => {
                assert_eq!(host, "example.com");
                assert_eq!(port, 8080);
                let text = String::from_utf8(head).unwrap();
                assert!(text.starts_with("GET /a?b=1 HTTP/1.1\r\n"));
                assert!(text.contains("Host: example.com:8080\r\n"));
                assert!(!text.to_ascii_lowercase().contains("proxy-connection"));
                assert!(text.ends_with("Connection: close\r\n\r\n"));
            }
            _ => panic!("expected forward"),
        }
    }

    #[test]
    fn splits_ipv6_authority() {
        assert_eq!(split_host_port("[::1]:8443", 443), Some(("::1".into(), 8443)));
        assert_eq!(split_host_port("[::1]", 443), Some(("::1".into(), 443)));
        assert_eq!(split_host_port("host", 80), Some(("host".into(), 80)));
        assert_eq!(split_host_port("host:x", 80), None);
    }

    #[tokio::test]
    async fn tunnels_tls_through_desync() {
        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_port = upstream.local_addr().unwrap().port();
        let hello = tls::client_hello("discord.com");
        let expected = hello.clone();

        let server_side = tokio::spawn(async move {
            let (mut socket, _) = upstream.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0u8; 1024];
            while received.len() < expected.len() + 5 {
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&chunk[..n]);
            }
            socket.write_all(b"pong").await.unwrap();
            received
        });

        let method = Method::parse("tlsrec=sni+1 split=sni+3").unwrap();
        let server = Server::start(method, Arc::new(Resolver::new()), None, Arc::default()).await.unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", server.port())).await.unwrap();
        client
            .write_all(format!("CONNECT 127.0.0.1:{upstream_port} HTTP/1.1\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut reply = [0u8; 39];
        client.read_exact(&mut reply).await.unwrap();
        assert!(reply.starts_with(b"HTTP/1.1 200"));

        client.write_all(&hello).await.unwrap();
        let mut pong = [0u8; 4];
        client.read_exact(&mut pong).await.unwrap();
        assert_eq!(&pong, b"pong");

        let received = server_side.await.unwrap();
        assert_eq!(received.len(), hello.len() + 5);
        assert_eq!(tls::record_len(&received), tls::sni_offset(&hello).map(|s| s + 1));
    }

    #[tokio::test]
    async fn tunnels_socks5() {
        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_port = upstream.local_addr().unwrap().port();
        let server_side = tokio::spawn(async move {
            let (mut socket, _) = upstream.accept().await.unwrap();
            let mut ping = [0u8; 4];
            socket.read_exact(&mut ping).await.unwrap();
            socket.write_all(b"pong").await.unwrap();
            ping
        });

        let method = Method::parse("split=1").unwrap();
        let server = Server::start(method, Arc::new(Resolver::new()), None, Arc::default()).await.unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", server.port())).await.unwrap();
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut choice = [0u8; 2];
        client.read_exact(&mut choice).await.unwrap();
        assert_eq!(choice, [5, 0]);
        let mut request = vec![5, 1, 0, 1, 127, 0, 0, 1];
        request.extend_from_slice(&upstream_port.to_be_bytes());
        client.write_all(&request).await.unwrap();
        let mut reply = [0u8; 10];
        client.read_exact(&mut reply).await.unwrap();
        assert_eq!(reply[1], 0);
        client.write_all(b"ping").await.unwrap();
        let mut pong = [0u8; 4];
        client.read_exact(&mut pong).await.unwrap();
        assert_eq!(&pong, b"pong");
        assert_eq!(&server_side.await.unwrap(), b"ping");
    }

    #[test]
    fn exclusions_win_over_bypass() {
        let rules = Rules { only: None, excluded: Arc::new(vec!["bank.com".into()]) };
        assert!(rules.bypass("discord.com"));
        assert!(!rules.bypass("www.bank.com"));
        let rules = Rules { only: Some(Arc::new(vec!["discord.com".into()])), excluded: Arc::default() };
        assert!(!rules.bypass("example.com"));
    }

    #[tokio::test]
    async fn forwards_plain_http_through_desync() {
        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_port = upstream.local_addr().unwrap().port();

        let server_side = tokio::spawn(async move {
            let (mut socket, _) = upstream.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0u8; 1024];
            while !received.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                received.extend_from_slice(&chunk[..n]);
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await
                .unwrap();
            received
        });

        let method = Method::parse("tlsrec=sni+1 split=sni+3").unwrap();
        let server = Server::start(method, Arc::new(Resolver::new()), None, Arc::default()).await.unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", server.port())).await.unwrap();
        let req = format!("GET http://127.0.0.1:{upstream_port}/ping HTTP/1.1\r\nHost: 127.0.0.1:{upstream_port}\r\n\r\n");
        client.write_all(req.as_bytes()).await.unwrap();

        let mut reply = Vec::new();
        client.read_to_end(&mut reply).await.unwrap();
        assert!(reply.ends_with(b"ok"));

        let received = server_side.await.unwrap();
        let text = String::from_utf8(received).unwrap();
        assert!(text.starts_with("GET /ping HTTP/1.1\r\n"));
        assert!(text.contains(&format!("Host: 127.0.0.1:{upstream_port}\r\n")));
    }

    #[tokio::test]
    async fn relay_closes_on_idle_timeout() {
        let l1 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let l2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let p1 = l1.local_addr().unwrap().port();
        let p2 = l2.local_addr().unwrap().port();
        let (a, b) = tokio::join!(TcpStream::connect(("127.0.0.1", p1)), TcpStream::connect(("127.0.0.1", p2)));
        let (_s1, _s2) = tokio::join!(l1.accept(), l2.accept());
        let (mut a, mut b) = (a.unwrap(), b.unwrap());
        let started = std::time::Instant::now();
        relay(&mut a, &mut b, Duration::from_millis(60)).await.unwrap();
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    #[ignore]
    async fn serve_for_manual_testing() {
        let spec = std::env::var("FREEDPI_METHOD").unwrap_or_else(|_| "split=1".into());
        let server = Server::start(Method::parse(&spec).unwrap(), Arc::new(Resolver::new()), None, Arc::default()).await.unwrap();
        eprintln!("listening on {} with {spec}", server.port());
        tokio::time::sleep(Duration::from_secs(90)).await;
    }

    #[tokio::test]
    #[ignore]
    async fn reaches_discord_through_proxy() {
        let resolver = Arc::new(Resolver::new());
        let urls = vec!["https://discord.com/api/v9/gateway".to_string()];
        let mut working = Vec::new();
        for profile in crate::catalog::proxy_profiles(crate::catalog::Region::Auto) {
            let server = Server::start(Method::parse(profile).unwrap(), resolver.clone(), None, Arc::default()).await.unwrap();
            let ok = crate::probe::after_start(&urls, Some(server.port())).await.iter().all(|r| *r);
            eprintln!("{profile:<28} {}", if ok { "ok" } else { "blocked" });
            if ok {
                working.push(profile);
            }
        }
        assert!(!working.is_empty());
    }
}
