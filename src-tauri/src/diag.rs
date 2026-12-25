use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::engine::proxy::Resolver;
use crate::network;
use crate::safenet::{self, Profile, Udp};

const STEP_TIMEOUT: Duration = Duration::from_secs(6);
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const BLOCK_PAGES: &[Ipv4Addr] = &[
    Ipv4Addr::new(195, 175, 254, 2),
    Ipv4Addr::new(195, 175, 254, 3),
    Ipv4Addr::new(10, 10, 34, 34),
    Ipv4Addr::new(10, 10, 34, 35),
    Ipv4Addr::new(10, 10, 34, 36),
    Ipv4Addr::new(146, 112, 61, 106),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Info,
    Warn,
    Fail,
}

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    level: Level,
    text: String,
    hint: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    id: &'static str,
    items: Vec<Item>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    sections: Vec<Section>,
    text: String,
}

pub struct Context {
    pub urls: Vec<String>,
    pub proxy_port: Option<u16>,
    pub connected: bool,
    pub custom_doh: String,
    pub windows_dns: String,
    pub turkey: bool,
    pub summary: Vec<String>,
    pub history: Vec<String>,
}

fn item(level: Level, text: impl Into<String>, hint: Option<&'static str>) -> Item {
    Item { level, text: text.into(), hint }
}

pub fn mask(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            format!("{}.x.x.{}", o[0], o[3])
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:…:{:x}", s[0], s[7])
        }
    }
}

fn ms(start: Instant) -> u128 {
    start.elapsed().as_millis()
}

#[allow(dead_code)]
fn command(program: &str, args: &[&str]) -> Option<String> {
    crate::system::run(program, args)
        .ok()
        .map(|out| crate::system::output_text(&out))
}

pub fn classify(error: &reqwest::Error) -> (&'static str, String) {
    let mut chain = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        chain.push_str(": ");
        chain.push_str(&inner.to_string());
        source = inner.source();
    }
    let lower = chain.to_ascii_lowercase();
    let code = if error.is_timeout() || lower.contains("timed out") {
        "site_timeout"
    } else if lower.contains("certificate") || lower.contains("unknownissuer") || lower.contains("unknown issuer") {
        "site_cert"
    } else if lower.contains("reset") || lower.contains("10054") || lower.contains("forcibly closed") {
        "site_reset"
    } else if lower.contains("refused") || lower.contains("10061") {
        "site_refused"
    } else if lower.contains("dns") || lower.contains("resolve") || lower.contains("no such host") {
        "site_dns"
    } else if lower.contains("eof") || lower.contains("handshake") || lower.contains("closed") {
        "site_closed"
    } else {
        "site_other"
    };
    (code, chain)
}

fn bogon(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_unspecified()
                || v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || BLOCK_PAGES.contains(v4)
        }
        IpAddr::V6(v6) => v6.is_unspecified() || v6.is_loopback(),
    }
}

fn hosts(urls: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for url in urls {
        if let Some(host) = reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)) {
            if !out.contains(&host) {
                out.push(host);
            }
        }
    }
    out
}

#[cfg(windows)]
fn vpn_hint() -> Option<String> {
    active_vpn(&command("ipconfig", &[])?)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn active_vpn(text: &str) -> Option<String> {
    const NAMES: &[&str] = &["wireguard", "openvpn", "tap-windows", "wintun", "nordlynx", "protonvpn", "vpn"];
    let mut name = None;
    for line in text.to_ascii_lowercase().lines() {
        if !line.starts_with([' ', '\t']) {
            if !line.trim().is_empty() {
                name = NAMES.iter().find(|n| line.contains(*n));
            }
        } else if line.contains("ipv4") {
            if let Some(found) = name {
                return Some(found.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn vpn_hint() -> Option<String> {
    let text = command("/usr/sbin/scutil", &["--nc", "list"])?;
    text.lines()
        .find(|l| l.contains("(Connected)"))
        .map(|l| l.trim().chars().take(60).collect())
}

#[cfg(target_os = "linux")]
fn vpn_hint() -> Option<String> {
    let text = command("ip", &["-o", "link", "show", "up"])?;
    text.lines()
        .filter_map(|l| l.split(':').nth(1).map(|n| n.trim().to_string()))
        .find(|n| ["tun", "wg", "tap", "ppp", "nordlynx", "proton"].iter().any(|p| n.starts_with(p)))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn vpn_hint() -> Option<String> {
    None
}

#[cfg(windows)]
fn other_proxy(_own_port: Option<u16>) -> Option<String> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let enabled = command("reg", &["query", key, "/v", "ProxyEnable"])?;
    if !enabled.contains("0x1") {
        return None;
    }
    let server = command("reg", &["query", key, "/v", "ProxyServer"]).unwrap_or_default();
    Some(server.split_whitespace().last().unwrap_or("?").to_string())
}

#[cfg(target_os = "macos")]
fn other_proxy(own_port: Option<u16>) -> Option<String> {
    let text = command("/usr/sbin/scutil", &["--proxy"])?;
    if !text.contains("HTTPSEnable : 1") {
        return None;
    }
    let port = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("HTTPSPort : "))
        .and_then(|p| p.trim().parse::<u16>().ok());
    let host = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("HTTPSProxy : "))
        .unwrap_or("?")
        .trim()
        .to_string();
    let ours = host == "127.0.0.1" && port.is_some() && port == own_port;
    (!ours).then(|| format!("{host}:{}", port.map_or("?".into(), |p| p.to_string())))
}

#[cfg(target_os = "linux")]
fn other_proxy(own_port: Option<u16>) -> Option<String> {
    let mode = command("gsettings", &["get", "org.gnome.system.proxy", "mode"])?;
    if !mode.contains("manual") {
        return None;
    }
    let host = command("gsettings", &["get", "org.gnome.system.proxy.https", "host"]).unwrap_or_default();
    let port = command("gsettings", &["get", "org.gnome.system.proxy.https", "port"]).unwrap_or_default();
    let ours = host.contains("127.0.0.1") && own_port.is_some_and(|p| port.trim() == p.to_string());
    (!ours).then(|| format!("{}:{}", host.trim_matches('\''), port.trim()))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn other_proxy(_own_port: Option<u16>) -> Option<String> {
    None
}

fn ipv6_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("[::]:0").ok()?;
    socket.connect("[2606:4700:4700::1111]:53").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

fn network_section(ctx: &Context) -> Section {
    let mut items = Vec::new();
    match network::local_address() {
        Some(ip) => items.push(item(Level::Ok, format!("Online, local address {}", mask(ip)), None)),
        None => items.push(item(Level::Fail, "No internet connection", Some("no_internet"))),
    }
    match ipv6_address() {
        Some(ip) => items.push(item(Level::Info, format!("IPv6 is available ({})", mask(ip)), Some("ipv6_on"))),
        None => items.push(item(Level::Info, "IPv6 is not available", None)),
    }
    match vpn_hint() {
        Some(name) => items.push(item(Level::Warn, format!("A VPN looks active ({name})"), Some("vpn"))),
        None => items.push(item(Level::Ok, "No VPN detected", None)),
    }
    match other_proxy(ctx.proxy_port) {
        Some(proxy) => items.push(item(Level::Warn, format!("Another system proxy is set: {proxy}"), Some("proxy_other"))),
        None => items.push(item(Level::Ok, "No other system proxy", None)),
    }
    for found in crate::browsers::secure_dns() {
        let text = match found.provider {
            Some(provider) => format!("{} uses its own secure DNS ({provider})", found.browser),
            None => format!("{} uses its own secure DNS", found.browser),
        };
        items.push(item(Level::Warn, text, Some("browser_doh")));
    }
    if !ctx.connected {
        items.push(item(Level::Info, "FreeDPI is not connected; site checks run directly", Some("not_connected")));
    }
    Section { id: "network", items }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn dns_query(name: &str) -> Vec<u8> {
    let mut packet = vec![0x46, 0x44, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    for label in name.split('.') {
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x01]);
    packet
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_dns_target(choice: &str) -> Option<&'static str> {
    match choice {
        "cloudflare" => Some("1.1.1.1:53"),
        "quad9" => Some("9.9.9.9:53"),
        "adguard" => Some("94.140.14.140:53"),
        "system" => None,
        _ => Some("77.88.8.8:1253"),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub async fn redirect_resolver_ok(target: &str) -> Option<u128> {
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?;
    socket.connect(target).await.ok()?;
    let start = Instant::now();
    socket.send(&dns_query("discord.com")).await.ok()?;
    let mut buffer = [0u8; 512];
    let len = timeout(Duration::from_secs(3), socket.recv(&mut buffer)).await.ok()?.ok()?;
    (len > 12 && buffer[0] == 0x46 && buffer[1] == 0x44).then(|| ms(start))
}

async fn system_lookup(host: &str) -> Result<(Vec<IpAddr>, u128), String> {
    let start = Instant::now();
    match timeout(STEP_TIMEOUT, tokio::net::lookup_host((host, 443))).await {
        Ok(Ok(addrs)) => {
            let ips: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
            if ips.is_empty() {
                Err("no address".into())
            } else {
                Ok((ips, ms(start)))
            }
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("timed out".into()),
    }
}

async fn dns_section(hosts: &[String], custom_doh: &str, windows_dns: &str) -> Section {
    let mut items = Vec::new();
    let resolver = Resolver::new();
    resolver.set_custom(custom_doh);
    #[cfg(not(windows))]
    let _ = windows_dns;
    let mut answered = false;
    for host in hosts {
        let system = system_lookup(host).await;
        let secure = timeout(STEP_TIMEOUT, resolver.lookup_secure(host)).await.ok().flatten();
        answered |= secure.is_some();
        match system {
            Err(e) => items.push(item(Level::Fail, format!("{host}: system DNS failed ({e})"), Some("dns_failed"))),
            Ok((ips, time)) => {
                let Some(&first) = ips.first() else {
                    continue;
                };
                if ips.iter().any(bogon) {
                    items.push(item(
                        Level::Fail,
                        format!("{host}: system DNS returned {first}, a blocked or private address"),
                        Some("dns_bogon"),
                    ));
                    continue;
                }
                let system_set: HashSet<IpAddr> = ips.iter().copied().collect();
                match secure {
                    Some(secure) if !secure.is_empty() && secure.iter().all(|ip| !system_set.contains(ip)) => {
                        items.push(item(
                            Level::Warn,
                            format!(
                                "{host}: system DNS {first} ({time} ms), secure DNS {}",
                                secure.first().map_or(String::new(), |ip| ip.to_string())
                            ),
                            Some("dns_mismatch"),
                        ));
                    }
                    Some(_) => items.push(item(
                        Level::Ok,
                        format!("{host}: {first} ({time} ms), matches secure DNS"),
                        None,
                    )),
                    None => items.push(item(
                        Level::Info,
                        format!("{host}: {first} ({time} ms), secure DNS unreachable"),
                        None,
                    )),
                }
            }
        }
    }
    if !hosts.is_empty() && !answered {
        items.push(item(
            Level::Warn,
            "All secure DNS servers are unreachable; falling back to system DNS",
            Some("doh_all_failed"),
        ));
    }
    #[cfg(windows)]
    match windows_dns_target(windows_dns) {
        Some(target) => match redirect_resolver_ok(target).await {
            Some(time) => items.push(item(Level::Ok, format!("FreeDPI DNS server {target} answers ({time} ms)"), None)),
            None => items.push(item(Level::Warn, format!("FreeDPI DNS server {target} does not answer"), Some("dns_redirect_fail"))),
        },
        None => items.push(item(Level::Info, "Windows DNS redirect is off (using system DNS)", None)),
    }
    Section { id: "dns", items }
}

struct Attempt {
    ok: bool,
    text: String,
    hint: Option<&'static str>,
}

async fn https(url: &str, proxy: Option<u16>) -> Attempt {
    let builder = reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .connect_timeout(STEP_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .pool_max_idle_per_host(0)
        .user_agent(concat!("FreeDPI/", env!("CARGO_PKG_VERSION")));
    let builder = match proxy.and_then(|port| reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).ok()) {
        Some(p) => builder.proxy(p),
        None => builder.no_proxy(),
    };
    let Ok(client) = builder.build() else {
        return Attempt { ok: false, text: "client error".into(), hint: Some("site_other") };
    };
    let start = Instant::now();
    match client.get(url).send().await {
        Ok(response) => {
            let status = response.status();
            let time = ms(start);
            if status.is_server_error() {
                Attempt { ok: false, text: format!("HTTPS {status} ({time} ms)"), hint: Some("site_error") }
            } else {
                Attempt { ok: true, text: format!("HTTPS {} ({time} ms)", status.as_u16()), hint: None }
            }
        }
        Err(error) => {
            let (code, detail) = classify(&error);
            let short: String = detail.chars().take(140).collect();
            Attempt { ok: false, text: format!("HTTPS failed after {} ms: {short}", ms(start)), hint: Some(code) }
        }
    }
}

const PUBLIC_CAS: &[&str] = &[
    "let's encrypt", "isrg", "digicert", "google trust services", "cloudflare", "sectigo", "comodo", "globalsign",
    "amazon", "microsoft", "entrust", "godaddy", "starfield", "identrust", "certum", "buypass", "ssl.com", "zerossl",
    "apple", "harica", "actalis", "quovadis", "telia", "baltimore", "geotrust", "thawte", "rapidssl", "usertrust",
    "certainly", "e-tugra", "turktrust", "kamu sm", "tubitak", "trustasia", "wotrus", "swisssign", "d-trust",
];

fn der(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let len = if first < 0x80 {
        first as usize
    } else {
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let len = rest[..count].iter().fold(0usize, |acc, b| (acc << 8) | *b as usize);
        rest = &rest[count..];
        len
    };
    (rest.len() >= len).then(|| (tag, &rest[..len], &rest[len..]))
}

fn issuer(cert: &[u8]) -> Option<String> {
    let (_, certificate, _) = der(cert)?;
    let (_, mut tbs, _) = der(certificate)?;
    let (tag, _, rest) = der(tbs)?;
    if tag == 0xa0 {
        tbs = rest;
    }
    let (_, _, rest) = der(tbs)?;
    let (_, _, rest) = der(rest)?;
    let (_, mut names, _) = der(rest)?;
    let (mut org, mut common) = (None, None);
    while let Some((_, set, next)) = der(names) {
        names = next;
        let Some((_, pair, _)) = der(set) else { continue };
        let Some((_, oid, value)) = der(pair) else { continue };
        let Some((_, text, _)) = der(value) else { continue };
        let text = String::from_utf8_lossy(text).trim().to_string();
        match oid {
            [0x55, 0x04, 0x0a] => org = Some(text),
            [0x55, 0x04, 0x03] => common = Some(text),
            _ => {}
        }
    }
    match (org, common) {
        (Some(o), Some(c)) if o != c => Some(format!("{o} ({c})")),
        (Some(o), _) => Some(o),
        (None, c) => c,
    }
}

async fn certificate_issuer(url: &str, proxy: Option<u16>) -> Option<String> {
    let builder = reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .connect_timeout(STEP_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .tls_danger_accept_invalid_certs(true)
        .tls_info(true);
    let builder = match proxy.and_then(|port| reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).ok()) {
        Some(p) => builder.proxy(p),
        None => builder.no_proxy(),
    };
    let response = builder.build().ok()?.head(url).send().await.ok()?;
    let info = response.extensions().get::<reqwest::tls::TlsInfo>()?;
    issuer(info.peer_certificate()?)
}

async fn inspection_section(ctx: &Context) -> Vec<Item> {
    let (portal, time, mut inspection) = tokio::join!(captive_portal(), clock(), certificate_check(ctx));
    let mut items: Vec<Item> = portal.into_iter().chain(time).collect();
    items.append(&mut inspection);
    items
}

async fn certificate_check(ctx: &Context) -> Vec<Item> {
    let mut urls: Vec<&str> = ctx.urls.iter().take(1).map(String::as_str).collect();
    urls.extend(["https://github.com/", "https://www.cloudflare.com/"]);
    let mut found = None;
    for url in urls {
        found = certificate_issuer(url, None).await;
        if found.is_none() {
            if let Some(port) = ctx.proxy_port {
                found = certificate_issuer(url, Some(port)).await;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let Some(found) = found else {
        return vec![item(Level::Info, "Could not read the site certificate to check for traffic inspection", None)];
    };
    let clean = |name: &str| vec![item(Level::Ok, format!("Secure connections are not inspected (certificate by {name})"), None)];
    if public_ca(&found) {
        return clean(&found);
    }
    for url in ["https://www.cloudflare.com/", "https://github.com/"] {
        if let Some(other) = certificate_issuer(url, None).await.filter(|name| public_ca(name)) {
            return clean(&other);
        }
    }
    vec![item(Level::Fail, format!("Secure connections are decrypted and inspected (certificate by {found})"), Some("tls_inspection"))]
}

fn public_ca(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PUBLIC_CAS.iter().any(|ca| lower.contains(ca))
}

fn insecure_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(STEP_TIMEOUT)
        .connect_timeout(STEP_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .tls_danger_accept_invalid_certs(true)
        .no_proxy()
        .build()
        .ok()
}

async fn captive_portal() -> Option<Item> {
    let response = insecure_client()?.get("http://connectivitycheck.gstatic.com/generate_204").send().await.ok()?;
    let status = response.status();
    if status.as_u16() == 204 {
        return Some(item(Level::Ok, "No sign-in page in the way", None));
    }
    let target = response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| reqwest::Url::parse(v).ok())
        .and_then(|u| u.host_str().map(String::from));
    let text = match target {
        Some(host) => format!("This network sends you to a sign-in page ({host})"),
        None => format!("This network answers with its own page (HTTP {})", status.as_u16()),
    };
    Some(item(Level::Fail, text, Some("captive_portal")))
}

fn trace_time(body: &str) -> Option<u64> {
    body.lines()
        .find_map(|l| l.strip_prefix("ts="))
        .and_then(|v| v.split('.').next())
        .and_then(|v| v.parse().ok())
}

async fn clock() -> Option<Item> {
    let body = insecure_client()?.get("https://1.1.1.1/cdn-cgi/trace").send().await.ok()?.text().await.ok()?;
    let server = trace_time(&body)?;
    let local = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let skew = local.abs_diff(server);
    if skew <= 300 {
        return Some(item(Level::Ok, "System clock is correct", None));
    }
    let minutes = skew / 60;
    let ahead = if local > server { "ahead" } else { "behind" };
    Some(item(Level::Fail, format!("System clock is {minutes} minutes {ahead}"), Some("clock_wrong")))
}

pub async fn reachable_any(ips: &[IpAddr]) -> bool {
    let mut set = tokio::task::JoinSet::new();
    for ip in ips.iter().copied().take(6) {
        set.spawn(async move { timeout(STEP_TIMEOUT, TcpStream::connect(SocketAddr::new(ip, 443))).await });
    }
    while let Some(result) = set.join_next().await {
        if matches!(result, Ok(Ok(Ok(_)))) {
            return true;
        }
    }
    false
}

async fn site(url: String, proxy: Option<u16>, connected: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let Some(host) = reqwest::Url::parse(&url).ok().and_then(|u| u.host_str().map(String::from)) else {
        return items;
    };
    let mut steps = Vec::new();
    let mut first_failure = None;
    let address = match system_lookup(&host).await {
        Ok((ips, time)) => {
            steps.push(format!("DNS {time} ms"));
            ips.first().copied()
        }
        Err(e) => {
            steps.push(format!("DNS failed ({e})"));
            first_failure = Some("site_dns");
            None
        }
    };
    if let Some(ip) = address {
        let start = Instant::now();
        match timeout(STEP_TIMEOUT, TcpStream::connect(SocketAddr::new(ip, 443))).await {
            Ok(Ok(_)) => steps.push(format!("TCP {} ms", ms(start))),
            Ok(Err(e)) => {
                first_failure = Some(if e.kind() == std::io::ErrorKind::ConnectionRefused { "site_refused" } else { "site_reset" });
                steps.push(format!("TCP failed ({e})"));
            }
            Err(_) => {
                first_failure = Some("site_timeout");
                steps.push("TCP timed out".into());
            }
        }
    }
    if matches!(first_failure, Some("site_timeout") | Some("site_reset") | Some("site_refused")) {
        if let Some(ips) = timeout(STEP_TIMEOUT, Resolver::new().lookup_secure(&host)).await.ok().flatten().filter(|ips| !ips.is_empty()) {
            if reachable_any(&ips).await {
                first_failure = Some("dns_bogon");
            } else {
                first_failure = Some(if cfg!(windows) || !ips.iter().all(crate::engine::proxy::cdn::cloudflare) {
                    "ip_block"
                } else {
                    "ip_block_cdn"
                });
                steps.push(format!("all {} secure DNS addresses unreachable", ips.len()));
            }
        }
    }
    let direct = https(&url, None).await;
    steps.push(direct.text.clone());
    let through_driver = cfg!(windows) && connected;
    let path = if through_driver { "through FreeDPI" } else { "direct" };
    let hint = if direct.ok { None } else { failure_hint(direct.hint, first_failure) };
    items.push(item(
        if direct.ok { Level::Ok } else { Level::Fail },
        format!("{host} ({path}): {}", steps.join(" · ")),
        hint,
    ));
    if let Some(port) = proxy {
        let via = https(&url, Some(port)).await;
        items.push(item(
            if via.ok { Level::Ok } else { Level::Fail },
            format!("{host} (through FreeDPI): {}", via.text),
            if via.ok { None } else { via.hint },
        ));
        match (direct.ok, via.ok) {
            (false, true) => items.push(item(Level::Info, format!("{host}: blocked directly, opens through FreeDPI"), Some("dpi_confirmed"))),
            (false, false) => items.push(item(Level::Warn, format!("{host}: does not open through FreeDPI either"), Some("both_fail"))),
            _ => {}
        }
    } else if through_driver && !direct.ok {
        items.push(item(Level::Warn, format!("{host}: does not open through FreeDPI"), Some("both_fail")));
    }
    items
}

fn failure_hint(https: Option<&'static str>, address: Option<&'static str>) -> Option<&'static str> {
    match address {
        Some("ip_block" | "ip_block_cdn" | "dns_bogon") => address,
        _ => https.or(address),
    }
}

fn profile_item(profile: Profile, connected: bool) -> Item {
    match profile {
        Profile::Family => item(Level::Warn, "Safe Internet is on (family profile)", Some("safe_internet_on")),
        Profile::Games => item(Level::Fail, "Safe Internet is on (family profile with the game filter)", Some("safe_internet_games")),
        Profile::Child => item(Level::Fail, "Safe Internet is on (child profile)", Some("safe_internet_child")),
        Profile::Off if cfg!(windows) && connected => {
            item(Level::Info, "Safe Internet cannot be ruled out while FreeDPI is connected", Some("safe_internet_retry"))
        }
        Profile::Off => item(Level::Ok, "Safe Internet is off", None),
        Profile::Unknown => item(Level::Info, "Could not read the Safe Internet profile", Some("safe_internet_unknown")),
    }
}

fn udp_item(udp: Udp, safe_internet: bool) -> Item {
    let cut = if safe_internet { "udp_cut_safe" } else { "udp_cut" };
    match udp {
        Udp::Healthy => item(Level::Ok, "UDP stayed up for 20 seconds", Some("udp_ok")),
        Udp::Blocked => item(Level::Fail, "UDP gets no answer at all", Some(cut)),
        Udp::Dies(seconds) => item(Level::Fail, format!("UDP stopped after about {seconds} seconds"), Some(cut)),
        Udp::Lossy(percent) => item(Level::Warn, format!("UDP loses {percent}% of its packets"), Some("udp_lossy")),
        Udp::Unclear => item(Level::Info, "The UDP test gave no clear result", None),
    }
}

async fn games_section(ctx: &Context) -> Section {
    let (profile, udp) = tokio::join!(
        async {
            if ctx.turkey {
                Some(safenet::profile().await)
            } else {
                None
            }
        },
        safenet::udp()
    );
    let mut items: Vec<Item> = profile.iter().map(|p| profile_item(*p, ctx.connected)).collect();
    items.push(udp_item(udp, profile.is_some_and(Profile::on)));
    Section { id: "games", items }
}

async fn sites_section(ctx: &Context) -> Section {
    let handles: Vec<_> = ctx
        .urls
        .iter()
        .cloned()
        .map(|url| tokio::spawn(site(url, ctx.proxy_port, ctx.connected)))
        .collect();
    let mut items = Vec::new();
    for handle in handles {
        if let Ok(mut result) = handle.await {
            items.append(&mut result);
        }
    }
    if !ctx.connected && items.iter().any(|i| i.level == Level::Fail) {
        items.push(item(Level::Info, "Diagnostics ran while FreeDPI was off", Some("run_connected")));
    }
    Section { id: "sites", items }
}

#[cfg(windows)]
async fn engine_section(ctx: &Context) -> Section {
    let mut items = Vec::new();
    let tasks = command("tasklist", &["/NH", "/FO", "CSV"]).unwrap_or_default().to_ascii_lowercase();
    let running = tasks.contains("\"goodbyedpi.exe\"");
    match (ctx.connected, running) {
        (true, true) => items.push(item(Level::Ok, "GoodbyeDPI engine is running", None)),
        (true, false) => items.push(item(Level::Fail, "GoodbyeDPI engine is not running", Some("engine_down"))),
        (false, true) => items.push(item(Level::Warn, "A GoodbyeDPI process runs while FreeDPI is off", Some("other_dpi"))),
        (false, false) => items.push(item(Level::Info, "Engine is stopped", None)),
    }
    let driver = command("sc", &["query", "WinDivert"]).unwrap_or_default();
    if driver.contains("RUNNING") {
        items.push(item(Level::Ok, "WinDivert driver is loaded", None));
    } else if ctx.connected {
        items.push(item(Level::Fail, "WinDivert driver is not loaded", Some("windivert_missing")));
    } else {
        items.push(item(Level::Info, "WinDivert driver loads when you connect", None));
    }
    if ["\"avp.exe\"", "\"avpui.exe\"", "\"ksde.exe\""].iter().any(|p| tasks.contains(p)) {
        items.push(item(Level::Fail, "Kaspersky is running", Some("kaspersky")));
    }
    if tasks.contains("\"winws.exe\"") {
        items.push(item(Level::Warn, "zapret (winws.exe) is running", Some("other_dpi")));
    }
    Section { id: "engine", items }
}

#[cfg(not(windows))]
async fn engine_section(ctx: &Context) -> Section {
    let mut items = Vec::new();
    match ctx.proxy_port {
        Some(port) => {
            let up = timeout(Duration::from_secs(2), TcpStream::connect(("127.0.0.1", port)))
                .await
                .is_ok_and(|r| r.is_ok());
            if up {
                items.push(item(Level::Ok, format!("Local proxy listens on 127.0.0.1:{port}"), None));
            } else {
                items.push(item(Level::Fail, format!("Local proxy on 127.0.0.1:{port} does not answer"), Some("engine_down")));
            }
            #[cfg(target_os = "macos")]
            {
                let text = command("/usr/sbin/scutil", &["--proxy"]).unwrap_or_default();
                let set = text.contains("HTTPSEnable : 1") && text.contains(&format!("HTTPSPort : {port}"));
                if set {
                    items.push(item(Level::Ok, "System proxy points to FreeDPI", None));
                } else {
                    items.push(item(Level::Fail, "System proxy does not point to FreeDPI", Some("sysproxy_missing")));
                }
            }
            #[cfg(target_os = "linux")]
            {
                let mode = command("gsettings", &["get", "org.gnome.system.proxy", "mode"]).unwrap_or_default();
                if mode.contains("manual") {
                    items.push(item(Level::Ok, "GNOME system proxy is set", None));
                } else {
                    items.push(item(
                        Level::Info,
                        format!("System proxy is not set on this desktop; use 127.0.0.1:{port} in apps"),
                        Some("sysproxy_manual"),
                    ));
                }
            }
        }
        None => items.push(item(Level::Info, "Engine is stopped", None)),
    }
    Section { id: "engine", items }
}

fn history_section(ctx: &Context) -> Section {
    let mut items: Vec<Item> = ctx.summary.iter().map(|line| item(Level::Info, line.clone(), None)).collect();
    for line in &ctx.history {
        let level = if line.contains(" [E] ") {
            Level::Fail
        } else if line.contains(" [W] ") {
            Level::Warn
        } else {
            Level::Info
        };
        items.push(item(level, line.clone(), None));
    }
    Section { id: "history", items }
}

pub fn hint_text(code: &str) -> &'static str {
    match code {
        "no_internet" => "There is no internet connection.",
        "ipv6_on" => "IPv6 is on. Some filters treat IPv6 differently.",
        "vpn" => "A VPN is active. It can conflict with FreeDPI.",
        "proxy_other" => "Another proxy is set in the system. It can conflict with FreeDPI.",
        "not_connected" => "FreeDPI is off, so site checks show your plain connection.",
        "dns_failed" => "DNS could not find this address.",
        "dns_bogon" => "Your provider's DNS returned a fake or empty address: DNS blocking.",
        "dns_mismatch" => "Your provider's DNS and secure DNS disagree. Normal for some CDNs, but it can also be DNS blocking.",
        "dns_redirect_fail" => "The DNS server FreeDPI uses on Windows cannot be reached. School and workplace networks often block it: choose System DNS under Settings > Advanced.",
        "doh_all_failed" => "All secure DNS servers were blocked or unreachable, so FreeDPI fell back to your network's DNS. School and workplace networks often do this.",
        "site_reset" => "The connection was reset: most likely DPI blocking.",
        "site_timeout" => "Timed out: packets are dropped or the site is slow.",
        "site_cert" => "Certificate error: something sits in between (antivirus or provider).",
        "site_refused" => "The server refused the connection.",
        "site_closed" => "The secure connection was cut off: possibly DPI blocking.",
        "site_dns" => "The address could not be found.",
        "site_error" => "The site returned a server error; the problem may be on the site.",
        "site_other" => "The site could not be opened.",
        "dpi_confirmed" => "Blocked directly but opens through FreeDPI: the block is DPI and FreeDPI works.",
        "both_fail" => "Does not open through FreeDPI either. Try another region or reconnect.",
        "engine_down" => "The engine is not running. Disconnect and connect again.",
        "windivert_missing" => "The WinDivert driver did not load. An antivirus may block it.",
        "kaspersky" => "Kaspersky blocks the WinDivert driver. Remove it or add FreeDPI to its exclusions.",
        "other_dpi" => "Another DPI tool is running. Close it, it conflicts with FreeDPI.",
        "sysproxy_missing" => "The system proxy is not set to FreeDPI. Disconnect and connect again.",
        "sysproxy_manual" => "This desktop has no system proxy. Set the proxy address in your apps.",
        "captive_portal" => "Sign in to this Wi-Fi in your browser first (school, hotel or café networks). Nothing works until you do.",
        "clock_wrong" => "Your computer's clock is wrong, so secure sites fail with certificate errors. Turn on automatic date and time.",
        "run_connected" => "Some sites failed while FreeDPI was off. Connect and run diagnostics again to see whether FreeDPI fixes them.",
        "tls_inspection" => "Secure connections are decrypted and read, either by this network (often a school or workplace firewall) or by an antivirus on this computer. Splitting packets hides nothing from it, so FreeDPI cannot work while this is on.",
        "ip_block" => "Every address of this site is unreachable: it is blocked by IP address. FreeDPI cannot bypass IP blocking; only a VPN or proxy server abroad can.",
        "ip_block_cdn" => "This site's addresses are blocked by IP. On macOS and Linux FreeDPI tries other Cloudflare addresses, which helps when only some of them are blocked.",
        "safe_internet_on" => "Your provider filters this connection. Online games may disconnect or lose packets. FreeDPI cannot undo this; ask your provider to turn Safe Internet off, it is free.",
        "safe_internet_games" => "Your provider blocks games on this connection. FreeDPI cannot undo this; ask your provider to turn Safe Internet off, it is free.",
        "safe_internet_child" => "Only sites on an approved list open on this connection. FreeDPI cannot undo this; ask your provider to turn Safe Internet off, it is free.",
        "safe_internet_retry" => "Disconnect FreeDPI and run diagnostics again for a reliable answer.",
        "safe_internet_unknown" => "The official test did not answer clearly. You can check it yourself at guvenlinet.org.tr/test.",
        "udp_ok" => "General UDP works. A single game or server can still be blocked; this test cannot see that.",
        "udp_cut" => "Online games and voice chat need UDP, and it is being cut on this network. Check your modem and firewall, or ask your provider or network administrator.",
        "udp_cut_safe" => "Online games and voice chat need UDP, and it is being cut. Safe Internet is on, so ask your provider to turn it off and test again.",
        "udp_lossy" => "Packets are getting lost. Try a cable instead of Wi-Fi first, then ask your provider.",
        "browser_doh" => "This browser skips FreeDPI's DNS. If sites show certificate errors, turn off Secure DNS in its settings.",
        _ => "",
    }
}

fn render(sections: &[Section]) -> String {
    let mut out = vec![
        format!("FreeDPI {} diagnostics", env!("CARGO_PKG_VERSION")),
        format!("{} {} · {}", std::env::consts::OS, std::env::consts::ARCH, crate::log::timestamp()),
    ];
    for section in sections {
        out.push(String::new());
        out.push(format!("## {}", section.id));
        for entry in &section.items {
            let tag = match entry.level {
                Level::Ok => "OK  ",
                Level::Info => "INFO",
                Level::Warn => "WARN",
                Level::Fail => "FAIL",
            };
            out.push(format!("[{tag}] {}", entry.text));
            if let Some(code) = entry.hint {
                out.push(format!("       {}", hint_text(code)));
            }
        }
    }
    out.join("\n")
}

pub async fn run(ctx: Context) -> Report {
    let names = hosts(&ctx.urls);
    let mut network = network_section(&ctx);
    let (inspection, dns, sites, engine, games) = tokio::join!(
        inspection_section(&ctx),
        dns_section(&names, &ctx.custom_doh, &ctx.windows_dns),
        sites_section(&ctx),
        engine_section(&ctx),
        games_section(&ctx)
    );
    network.items.extend(inspection);
    let sections = vec![network, dns, sites, games, engine, history_section(&ctx)];
    let text = render(&sections);
    Report { sections, text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_addresses() {
        assert_eq!(mask("192.168.1.42".parse().unwrap()), "192.x.x.42");
    }

    #[test]
    fn detects_bogon_answers() {
        assert!(bogon(&"0.0.0.0".parse().unwrap()));
        assert!(bogon(&"195.175.254.2".parse().unwrap()));
        assert!(bogon(&"10.10.34.34".parse().unwrap()));
        assert!(bogon(&"146.112.61.106".parse().unwrap()));
        assert!(!bogon(&"162.159.135.232".parse().unwrap()));
    }

    #[test]
    fn builds_dns_query() {
        let packet = dns_query("discord.com");
        assert_eq!(&packet[12..20], b"\x07discord");
        assert_eq!(packet.len(), 12 + 13 + 4);
    }

    #[test]
    fn reads_trace_time() {
        assert_eq!(trace_time("fl=1
ts=1733822222.123
visit_scheme=https
"), Some(1733822222));
        assert_eq!(trace_time("fl=1
"), None);
    }

    #[test]
    fn reads_certificate_issuer() {
        let name = |oid: &[u8], text: &str| {
            let mut value = vec![0x0c, text.len() as u8];
            value.extend_from_slice(text.as_bytes());
            let mut pair = vec![0x06, oid.len() as u8];
            pair.extend_from_slice(oid);
            pair.extend(value);
            let mut seq = vec![0x30, pair.len() as u8];
            seq.extend(pair);
            let mut set = vec![0x31, seq.len() as u8];
            set.extend(seq);
            set
        };
        let mut names = name(&[0x55, 0x04, 0x0a], "Fortinet");
        names.extend(name(&[0x55, 0x04, 0x03], "FortiGate CA"));
        let mut issuer_seq = vec![0x30, names.len() as u8];
        issuer_seq.extend(names);
        let mut tbs_body = vec![0xa0, 0x03, 0x02, 0x01, 0x02, 0x02, 0x01, 0x01, 0x30, 0x00];
        tbs_body.extend(issuer_seq);
        let mut tbs = vec![0x30, tbs_body.len() as u8];
        tbs.extend(tbs_body);
        let mut cert = vec![0x30, tbs.len() as u8];
        cert.extend(tbs);
        assert_eq!(issuer(&cert).as_deref(), Some("Fortinet (FortiGate CA)"));
    }

    #[tokio::test]
    #[ignore]
    async fn checks_portal_and_clock() {
        let portal = captive_portal().await.unwrap();
        let time = clock().await.unwrap();
        println!("{} / {}", portal.text, time.text);
        assert_eq!(portal.level, Level::Ok);
        assert_eq!(time.level, Level::Ok);
    }

    #[tokio::test]
    #[ignore]
    async fn reads_real_issuer() {
        let found = certificate_issuer("https://github.com/", None).await;
        println!("{found:?}");
        assert!(found.is_some());
    }

    #[test]
    fn address_blocks_win_over_the_symptom() {
        assert_eq!(failure_hint(Some("site_timeout"), Some("ip_block")), Some("ip_block"));
        assert_eq!(failure_hint(Some("site_reset"), Some("site_timeout")), Some("site_reset"));
        assert_eq!(failure_hint(None, Some("site_dns")), Some("site_dns"));
    }

    #[test]
    fn ignores_a_vpn_adapter_that_is_not_connected() {
        let idle = "Unknown adapter OpenVPN TAP:\n\n   Media State . . : Media disconnected\n\nEthernet adapter Ethernet:\n\n   IPv4 Address. . : 192.168.1.2\n";
        let active = "Unknown adapter OpenVPN TAP:\n\n   IPv4 Address. . : 10.8.0.2\n";
        assert_eq!(active_vpn(idle), None);
        assert_eq!(active_vpn(active).as_deref(), Some("openvpn"));
    }

    #[test]
    fn every_hint_has_text() {
        for code in [
            "no_internet", "ipv6_on", "vpn", "proxy_other", "not_connected", "dns_failed", "dns_bogon",
            "dns_mismatch", "dns_redirect_fail", "doh_all_failed", "site_reset", "site_timeout", "site_cert", "site_refused",
            "site_closed", "site_dns", "site_error", "site_other", "dpi_confirmed", "both_fail", "engine_down",
            "windivert_missing", "kaspersky", "other_dpi", "sysproxy_missing", "sysproxy_manual", "browser_doh", "ip_block", "ip_block_cdn", "tls_inspection", "captive_portal", "clock_wrong", "run_connected",
            "safe_internet_on", "safe_internet_games", "safe_internet_child", "safe_internet_retry", "safe_internet_unknown",
            "udp_ok", "udp_cut", "udp_cut_safe", "udp_lossy",
        ] {
            assert!(!hint_text(code).is_empty(), "{code}");
        }
    }
}
