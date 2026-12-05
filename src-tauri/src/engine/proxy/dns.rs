use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ENDPOINTS: &[&str] = &[
    "https://1.1.1.1/dns-query",
    "https://8.8.8.8/dns-query",
    "https://9.9.9.9/dns-query",
    "https://94.140.14.140/dns-query",
];
const TTL: Duration = Duration::from_secs(300);
const TYPE_A: u16 = 1;
const TYPE_AAAA: u16 = 28;
const CLASS_IN: u16 = 1;

static DOH_FAILED: AtomicBool = AtomicBool::new(false);
static WARNED: AtomicBool = AtomicBool::new(false);

pub struct Resolver {
    client: reqwest::Client,
    cache: Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>,
    custom: Mutex<Option<String>>,
    preferred: AtomicUsize,
}

impl Resolver {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self {
            client,
            cache: Mutex::new(HashMap::new()),
            custom: Mutex::new(None),
            preferred: AtomicUsize::new(0),
        }
    }

    pub fn set_custom(&self, url: &str) {
        let next = (!url.trim().is_empty()).then(|| url.trim().to_string());
        if let Ok(mut slot) = self.custom.lock() {
            if *slot != next {
                *slot = next;
                if let Ok(mut cache) = self.cache.lock() {
                    cache.clear();
                }
            }
        }
    }

    pub fn all_doh_failed() -> bool {
        DOH_FAILED.load(Ordering::Relaxed)
    }

    pub async fn lookup_secure(&self, host: &str) -> Option<Vec<IpAddr>> {
        let host = host.to_ascii_lowercase();
        if !is_hostname(&host) {
            return None;
        }
        let query_a = encode_query_for(&host, TYPE_A)?;
        let query_aaaa = encode_query_for(&host, TYPE_AAAA)?;

        let custom = self.custom.lock().ok().and_then(|g| g.clone());
        if let Some(endpoint) = custom {
            if let Some(ips) = self.query_both(&endpoint, &query_a, &query_aaaa).await {
                DOH_FAILED.store(false, Ordering::Relaxed);
                WARNED.store(false, Ordering::Relaxed);
                return Some(ips);
            }
        }

        let start = self.preferred.load(Ordering::Relaxed) % ENDPOINTS.len();
        for offset in 0..ENDPOINTS.len() {
            let idx = (start + offset) % ENDPOINTS.len();
            if let Some(ips) = self.query_both(ENDPOINTS[idx], &query_a, &query_aaaa).await {
                self.preferred.store(idx, Ordering::Relaxed);
                DOH_FAILED.store(false, Ordering::Relaxed);
                WARNED.store(false, Ordering::Relaxed);
                return Some(ips);
            }
        }
        DOH_FAILED.store(true, Ordering::Relaxed);
        if !WARNED.swap(true, Ordering::Relaxed) {
            crate::log::warn("all secure DNS endpoints failed, falling back to system DNS");
        }
        None
    }

    async fn query_both(&self, endpoint: &str, query_a: &[u8], query_aaaa: &[u8]) -> Option<Vec<IpAddr>> {
        // aaaa fallback for ipv6
        if let Some(ips) = self.query(endpoint, query_a).await {
            return Some(ips);
        }
        self.query(endpoint, query_aaaa).await
    }

    pub async fn lookup(&self, host: &str) -> io::Result<Vec<IpAddr>> {
        if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        let host = host.to_ascii_lowercase();
        if let Some(ips) = self.cached(&host) {
            return Ok(ips);
        }
        if let Some(ips) = self.lookup_secure(&host).await {
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(host.clone(), (ips.clone(), Instant::now()));
            }
            return Ok(ips);
        }
        let ips: Vec<IpAddr> = tokio::net::lookup_host((host.as_str(), 0)).await?.map(|a| a.ip()).collect();
        if ips.is_empty() {
            Err(io::ErrorKind::NotFound.into())
        } else {
            Ok(ips)
        }
    }

    fn cached(&self, host: &str) -> Option<Vec<IpAddr>> {
        let cache = self.cache.lock().ok()?;
        cache
            .get(host)
            .filter(|(_, at)| at.elapsed() < TTL)
            .map(|(ips, _)| ips.clone())
    }

    async fn query(&self, endpoint: &str, packet: &[u8]) -> Option<Vec<IpAddr>> {
        // rfc 8484 wire format
        let response = self
            .client
            .post(endpoint)
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .body(packet.to_vec())
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let bytes = response.bytes().await.ok()?;
        let ips = parse_records(&bytes);
        (!ips.is_empty()).then_some(ips)
    }
}

fn encode_query_for(host: &str, qtype: u16) -> Option<Vec<u8>> {
    let trimmed = host.trim_end_matches('.');
    if trimmed.is_empty() {
        return None;
    }
    let mut out = vec![0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0x00);
    out.extend_from_slice(&qtype.to_be_bytes());
    out.extend_from_slice(&CLASS_IN.to_be_bytes());
    Some(out)
}

fn be16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

fn skip_name(data: &[u8], pos: &mut usize) -> Option<()> {
    loop {
        let len = *data.get(*pos)?;
        if len == 0 {
            *pos += 1;
            return Some(());
        }
        if len & 0xc0 == 0xc0 {
            if *pos + 1 >= data.len() {
                return None;
            }
            *pos += 2;
            return Some(());
        }
        if len & 0xc0 != 0 {
            return None;
        }
        *pos += 1 + len as usize;
        if *pos > data.len() {
            return None;
        }
    }
}

fn parse_records(data: &[u8]) -> Vec<IpAddr> {
    let mut ips = Vec::new();
    if data.len() < 12 || (data[3] & 0x0f) != 0 {
        return ips;
    }
    let Some(qdcount) = be16(data, 4) else {
        return ips;
    };
    let Some(ancount) = be16(data, 6) else {
        return ips;
    };
    let mut pos = 12;
    for _ in 0..qdcount {
        if skip_name(data, &mut pos).is_none() || pos + 4 > data.len() {
            return ips;
        }
        pos += 4;
    }
    for _ in 0..ancount {
        if skip_name(data, &mut pos).is_none() || pos + 10 > data.len() {
            return ips;
        }
        let Some(rtype) = be16(data, pos) else {
            return ips;
        };
        let Some(rclass) = be16(data, pos + 2) else {
            return ips;
        };
        let Some(rdlen) = be16(data, pos + 8).map(usize::from) else {
            return ips;
        };
        pos += 10;
        if pos + rdlen > data.len() {
            return ips;
        }
        if rclass == CLASS_IN {
            if rtype == TYPE_A && rdlen == 4 {
                ips.push(IpAddr::V4(Ipv4Addr::new(data[pos], data[pos + 1], data[pos + 2], data[pos + 3])));
            } else if rtype == TYPE_AAAA && rdlen == 16 {
                if let Ok(octets) = <[u8; 16]>::try_from(&data[pos..pos + 16]) {
                    ips.push(IpAddr::V6(Ipv6Addr::from(octets)));
                }
            }
        }
        pos += rdlen;
    }
    ips
}

fn is_hostname(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_check_blocks_injection() {
        assert!(is_hostname("discord.com"));
        assert!(!is_hostname("a.com&type=AAAA"));
        assert!(!is_hostname(""));
    }

    #[tokio::test]
    async fn literal_addresses_skip_lookup() {
        let resolver = Resolver::new();
        assert_eq!(resolver.lookup("127.0.0.1").await.unwrap(), vec!["127.0.0.1".parse::<IpAddr>().unwrap()]);
        assert_eq!(resolver.lookup("[::1]").await.unwrap(), vec!["::1".parse::<IpAddr>().unwrap()]);
    }

    #[test]
    fn encodes_and_parses_wire_dns() {
        let query = encode_query_for("discord.com", TYPE_A).unwrap();
        assert_eq!(&query[12..20], b"\x07discord");
        let mut reply = query.clone();
        reply[2] = 0x81;
        reply[3] = 0x80;
        reply[7] = 1;
        reply.extend_from_slice(&[
            0xc0, 0x0c,
            0x00, 0x01,
            0x00, 0x01,
            0x00, 0x00, 0x00, 0x3c,
            0x00, 0x04,
            162, 159, 135, 232,
        ]);
        assert_eq!(parse_records(&reply), vec![IpAddr::V4(Ipv4Addr::new(162, 159, 135, 232))]);
    }

    #[test]
    fn encodes_and_parses_aaaa_dns() {
        let query = encode_query_for("discord.com", TYPE_AAAA).unwrap();
        assert_eq!(&query[query.len() - 4..query.len() - 2], &TYPE_AAAA.to_be_bytes());
        let mut reply = query.clone();
        reply[2] = 0x81;
        reply[3] = 0x80;
        reply[7] = 1;
        let expected: Ipv6Addr = "2606:4700:4700::1111".parse().unwrap();
        reply.extend_from_slice(&[
            0xc0, 0x0c,
            0x00, 0x1c,
            0x00, 0x01,
            0x00, 0x00, 0x00, 0x3c,
            0x00, 0x10,
        ]);
        reply.extend_from_slice(&expected.octets());
        assert_eq!(parse_records(&reply), vec![IpAddr::V6(expected)]);
    }
}
