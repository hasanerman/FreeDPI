use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

const NAMES: [&str; 6] = ["g", "g1", "k1", "k2", "o1", "o2"];
const PAGE_TIMEOUT: Duration = Duration::from_secs(4);
const RETRY_AFTER: Duration = Duration::from_secs(1);
const STUN_SERVERS: [&str; 2] = ["stun.l.google.com:19302", "stun.cloudflare.com:3478"];
const STUN_COOKIE: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];
const PACKETS: usize = 100;
const PER_WINDOW: usize = 25;
const PACKET_GAP: Duration = Duration::from_millis(200);
const LAST_REPLY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Off,
    Family,
    Games,
    Child,
    Unknown,
}

impl Profile {
    pub fn on(self) -> bool {
        matches!(self, Profile::Family | Profile::Games | Profile::Child)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Udp {
    Healthy,
    Blocked,
    Dies(u64),
    Lossy(usize),
    Unclear,
}

impl Udp {
    pub fn cut(self) -> bool {
        matches!(self, Udp::Blocked | Udp::Dies(_))
    }
}

fn page(name: &str) -> (String, String) {
    match name {
        "g" => ("https://aileprofili.com/g.js".into(), "varg2=1;".into()),
        _ => (format!("https://{name}.aileprofili.com/{name}.js"), format!("var{name}=1;")),
    }
}

async fn loads(client: reqwest::Client, name: &'static str) -> bool {
    let (url, expected) = page(name);
    let Ok(response) = client.get(url).send().await else {
        return false;
    };
    if response.status().as_u16() != 200 {
        return false;
    }
    let body = response.text().await.unwrap_or_default();
    body.split_whitespace().collect::<String>() == expected
}

async fn load_all(client: &reqwest::Client, names: &[&'static str]) -> Vec<&'static str> {
    let mut set = tokio::task::JoinSet::new();
    for name in names.iter().copied() {
        let client = client.clone();
        set.spawn(async move { loads(client, name).await.then_some(name) });
    }
    let mut loaded = Vec::new();
    while let Some(result) = set.join_next().await {
        if let Ok(Some(name)) = result {
            loaded.push(name);
        }
    }
    loaded
}

fn judge(loaded: &[&str]) -> Profile {
    let has = |name: &str| loaded.contains(&name);
    match (has("k1"), has("k2")) {
        (true, true) => Profile::Off,
        (false, false) => match (has("g") && has("g1"), has("g") || has("g1"), has("o1"), has("o2")) {
            (true, _, _, true) => Profile::Family,
            (true, _, _, false) => Profile::Games,
            (false, false, true, false) => Profile::Child,
            _ => Profile::Unknown,
        },
        _ => Profile::Unknown,
    }
}

pub async fn profile() -> Profile {
    let Ok(client) = reqwest::Client::builder()
        .timeout(PAGE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
    else {
        return Profile::Unknown;
    };
    let mut loaded = load_all(&client, &NAMES).await;
    if loaded.is_empty() || loaded.len() == NAMES.len() {
        return judge(&loaded);
    }
    tokio::time::sleep(RETRY_AFTER).await;
    let missing: Vec<&'static str> = NAMES.into_iter().filter(|n| !loaded.contains(n)).collect();
    loaded.extend(load_all(&client, &missing).await);
    judge(&loaded)
}

fn stun_request(key: u64, number: u32) -> [u8; 20] {
    let mut packet = [0u8; 20];
    packet[1] = 1;
    packet[4..8].copy_from_slice(&STUN_COOKIE);
    packet[8..16].copy_from_slice(&key.to_be_bytes());
    packet[16..20].copy_from_slice(&number.to_be_bytes());
    packet
}

fn stun_reply(data: &[u8], key: u64) -> Option<usize> {
    if data.len() < 20 || data[..2] != [0x01, 0x01] || data[4..8] != STUN_COOKIE || data[8..16] != key.to_be_bytes() {
        return None;
    }
    let number = u32::from_be_bytes(data[16..20].try_into().ok()?) as usize;
    (number < PACKETS).then_some(number)
}

async fn exchange(server: &str) -> Option<Vec<bool>> {
    let address = timeout(PAGE_TIMEOUT, tokio::net::lookup_host(server)).await.ok()?.ok()?.find(|a| a.is_ipv4())?;
    let socket = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    socket.connect(address).await.ok()?;
    let key = std::collections::hash_map::RandomState::new().build_hasher().finish();
    let mut replies = vec![false; PACKETS];
    let mut buffer = [0u8; 512];
    let start = Instant::now();
    for number in 0..PACKETS {
        if number == PER_WINDOW && !replies.contains(&true) {
            break;
        }
        let _ = socket.send(&stun_request(key, number as u32)).await;
        let wait = if number + 1 == PACKETS { LAST_REPLY } else { PACKET_GAP };
        let until = start + PACKET_GAP * number as u32 + wait;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match timeout(left, socket.recv(&mut buffer)).await {
                Ok(Ok(len)) => {
                    if let Some(answered) = stun_reply(&buffer[..len], key) {
                        replies[answered] = true;
                    }
                }
                Ok(Err(_)) => tokio::time::sleep(left.min(Duration::from_millis(20))).await,
                Err(_) => break,
            }
        }
    }
    Some(replies)
}

async fn tcp_works() -> bool {
    let mut good = 0;
    for _ in 0..5 {
        let started = Instant::now();
        for host in ["1.1.1.1:443", "8.8.8.8:443"] {
            if matches!(timeout(Duration::from_secs(2), TcpStream::connect(host)).await, Ok(Ok(_))) {
                good += 1;
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(4).saturating_sub(started.elapsed())).await;
    }
    good >= 4
}

fn received(replies: &[bool]) -> usize {
    replies.iter().filter(|ok| **ok).count()
}

fn healthy(replies: &[bool]) -> bool {
    received(replies) * 100 >= replies.len() * 95 && replies.chunks(PER_WINDOW).all(|w| received(w) * 100 >= w.len() * 80)
}

fn dies(replies: &[bool]) -> Option<u64> {
    let windows: Vec<usize> = replies.chunks(PER_WINDOW).map(|w| received(w) * 100 / w.len()).collect();
    let last_two = &windows[windows.len().saturating_sub(2)..];
    if windows.first().is_none_or(|w| *w < 90) || last_two.iter().any(|w| *w > 20) {
        return None;
    }
    let answered = received(replies) as u64;
    Some((answered * PACKET_GAP.as_millis() as u64).div_ceil(1000))
}

fn verdict(first: Option<&[bool]>, second: Option<&[bool]>, tcp: bool) -> Udp {
    if first.is_some_and(healthy) || second.is_some_and(healthy) {
        return Udp::Healthy;
    }
    let (Some(first), Some(second), true) = (first, second, tcp) else {
        return Udp::Unclear;
    };
    if received(first) + received(second) == 0 {
        return Udp::Blocked;
    }
    if let (Some(a), Some(b)) = (dies(first), dies(second)) {
        return Udp::Dies(a.max(b));
    }
    if received(first) == 0 || received(second) == 0 {
        return Udp::Unclear;
    }
    let sent = first.len() + second.len();
    Udp::Lossy(100 - (received(first) + received(second)) * 100 / sent)
}

async fn udp_once() -> Udp {
    let (first, second, tcp) = tokio::join!(exchange(STUN_SERVERS[0]), exchange(STUN_SERVERS[1]), tcp_works());
    verdict(first.as_deref(), second.as_deref(), tcp)
}

pub async fn udp() -> Udp {
    let first = udp_once().await;
    if !first.cut() {
        return first;
    }
    let second = udp_once().await;
    if second.cut() {
        second
    } else {
        Udp::Unclear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(good: usize) -> Vec<bool> {
        (0..PACKETS).map(|i| i < good).collect()
    }

    #[test]
    fn reads_the_profile() {
        assert_eq!(judge(&NAMES), Profile::Off);
        assert_eq!(judge(&["g", "g1", "o1", "o2"]), Profile::Family);
        assert_eq!(judge(&["g", "g1", "o1"]), Profile::Games);
        assert_eq!(judge(&["o1"]), Profile::Child);
        assert_eq!(judge(&[]), Profile::Unknown);
        assert_eq!(judge(&["k1", "g", "g1", "o1", "o2"]), Profile::Unknown);
        assert_eq!(judge(&["g", "o1", "o2"]), Profile::Unknown);
    }

    #[test]
    fn spots_udp_that_dies_after_ten_seconds() {
        let cut = pattern(50);
        assert_eq!(verdict(Some(&cut), Some(&cut), true), Udp::Dies(10));
        assert_eq!(verdict(Some(&cut), Some(&cut), false), Udp::Unclear);
        assert_eq!(verdict(Some(&cut), Some(&pattern(100)), true), Udp::Healthy);
    }

    #[test]
    fn separates_blocked_lossy_and_healthy() {
        let none = pattern(0);
        let all = pattern(100);
        let lossy: Vec<bool> = (0..PACKETS).map(|i| i % 5 != 0).collect();
        assert_eq!(verdict(Some(&all), Some(&all), true), Udp::Healthy);
        assert_eq!(verdict(Some(&none), Some(&none), true), Udp::Blocked);
        assert_eq!(verdict(Some(&lossy), Some(&lossy), true), Udp::Lossy(20));
        assert_eq!(verdict(Some(&none), Some(&lossy), true), Udp::Unclear);
        assert_eq!(verdict(None, None, true), Udp::Unclear);
    }

    #[test]
    fn matches_replies_to_requests() {
        let mut reply = stun_request(7, 42);
        assert_eq!(stun_reply(&reply, 7), None);
        reply[0] = 1;
        assert_eq!(stun_reply(&reply, 7), Some(42));
        assert_eq!(stun_reply(&reply, 8), None);
    }

    #[tokio::test]
    #[ignore]
    async fn checks_this_line() {
        let (profile, udp) = tokio::join!(profile(), udp());
        println!("{profile:?} {udp:?}");
        assert_ne!(profile, Profile::Unknown);
        assert_eq!(udp, Udp::Healthy);
    }
}
