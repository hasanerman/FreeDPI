use std::io;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use super::tls;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pos {
    Fixed(usize),
    Sni(isize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Method {
    pub records: Vec<Pos>,
    pub split: Option<Pos>,
    pub chunk: Option<usize>,
    pub delay: Duration,
    pub disorder: bool,
}

const DEFAULT_TTL: u32 = 64;
const MAX_CHUNKS: usize = 32;

impl Pos {
    fn parse(value: &str) -> Option<Self> {
        match value.strip_prefix("sni") {
            Some("") => Some(Pos::Sni(0)),
            Some(delta) => delta.parse().ok().map(Pos::Sni),
            None => value.parse().ok().map(Pos::Fixed),
        }
    }

    fn resolve(self, sni: Option<usize>) -> Option<usize> {
        match self {
            Pos::Fixed(at) => Some(at),
            Pos::Sni(delta) => sni?.checked_add_signed(delta),
        }
    }
}

impl Method {
    pub fn parse(spec: &str) -> Option<Self> {
        let mut method = Method::default();
        for token in spec.split_whitespace() {
            let (key, value) = token.split_once('=')?;
            match key {
                "tlsrec" => {
                    for part in value.split(',') {
                        method.records.push(Pos::parse(part)?);
                    }
                }
                "split" => method.split = Some(Pos::parse(value)?),
                "chunk" => {
                    let size: usize = value.parse().ok()?;
                    if size == 0 {
                        return None;
                    }
                    method.chunk = Some(size);
                }
                "delay" => method.delay = Duration::from_millis(value.parse().ok()?),
                "disorder" => method.disorder = value == "1",
                _ => return None,
            }
        }
        Some(method)
    }

    pub fn apply(&self, data: &[u8]) -> (Vec<u8>, Option<usize>) {
        let sni = tls::sni_offset(data);
        let host = if sni.is_none() { http_host_offset(data) } else { None };
        let mut out = data.to_vec();
        let mut record_cuts: Vec<usize> = Vec::new();

        if !self.records.is_empty() {
            let mut points: Vec<usize> = self.records.iter().filter_map(|p| p.resolve(sni)).collect();
            points.sort_unstable();
            points.dedup();
            if let Some(split) = tls::split_record_at(data, &points) {
                if let Some(end) = tls::record_len(data) {
                    record_cuts = points.into_iter().filter(|&p| p > 5 && p < end).collect();
                }
                out = split;
            }
        }

        let target = sni.or(host);
        let split_at = self
            .split
            .and_then(|p| p.resolve(target))
            .or_else(|| host.map(|h| h + 1))
            .map(|at| at + record_cuts.iter().filter(|&&r| at >= r).count() * 5)
            .filter(|&at| at > 0 && at < out.len());

        (out, split_at)
    }

    fn plan_segments(&self, data: &[u8]) -> (Vec<u8>, Vec<usize>) {
        let (payload, split) = self.apply(data);
        let Some(size) = self.chunk else {
            return match split {
                Some(at) => (payload, vec![at]),
                None => (payload, Vec::new()),
            };
        };
        let anchor = tls::sni_offset(&payload)
            .or_else(|| http_host_offset(&payload))
            .unwrap_or(0);
        let mut cuts = Vec::new();
        let mut pos = if anchor > 64 {
            let lead = anchor.saturating_sub(size);
            if lead > 0 {
                cuts.push(lead);
            }
            lead
        } else {
            0
        };
        let window_end = (anchor + 48).min(payload.len());
        while cuts.len() < MAX_CHUNKS && pos + size < payload.len() && pos < window_end {
            pos += size;
            cuts.push(pos);
        }
        (payload, cuts)
    }

    pub async fn send(&self, stream: &mut TcpStream, data: &[u8]) -> io::Result<()> {
        let (payload, cuts) = self.plan_segments(data);
        if cuts.is_empty() {
            return stream.write_all(&payload).await;
        }
        let disorder = self.disorder && stream.peer_addr().is_ok_and(|peer| peer.is_ipv4());
        let ttl = stream.ttl().unwrap_or(DEFAULT_TTL);
        let mut start = 0;
        for (idx, end) in cuts.into_iter().chain(std::iter::once(payload.len())).enumerate() {
            if idx == 0 && disorder {
                stream.set_ttl(1)?;
            }
            stream.write_all(&payload[start..end]).await?;
            stream.flush().await?;
            if idx == 0 && disorder {
                tokio::time::sleep(Duration::from_millis(5)).await;
                stream.set_ttl(ttl)?;
            }
            if end < payload.len() && !self.delay.is_zero() {
                tokio::time::sleep(self.delay).await;
            }
            start = end;
        }
        Ok(())
    }
}

fn http_host_offset(data: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(data).ok()?;
    let lower = text.to_ascii_lowercase();
    let idx = lower.find("\r\nhost:")?;
    let mut pos = idx + 7;
    let bytes = data;
    while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
        pos += 1;
    }
    (pos < bytes.len() && bytes[pos] != b'\r' && bytes[pos] != b'\n').then_some(pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn parses_all_bundled_profiles() {
        for region in [
            catalog::Region::Auto,
            catalog::Region::Turkey,
            catalog::Region::Russia,
            catalog::Region::Iran,
            catalog::Region::Pakistan,
            catalog::Region::Egypt,
            catalog::Region::Vietnam,
            catalog::Region::Other,
        ] {
            for profile in catalog::proxy_profiles(region) {
                assert!(Method::parse(profile).is_some(), "{region:?}: {profile}");
            }
        }
        assert!(Method::parse("nope=1").is_none());
        assert!(Method::parse("split").is_none());
        assert!(Method::parse("chunk=0").is_none());
    }

    #[test]
    fn parses_positions() {
        let m = Method::parse("tlsrec=sni+1,sni+4 split=sni-2 delay=50").unwrap();
        assert_eq!(m.records, vec![Pos::Sni(1), Pos::Sni(4)]);
        assert_eq!(m.split, Some(Pos::Sni(-2)));
        assert_eq!(m.delay, Duration::from_millis(50));
        assert_eq!(Method::parse("split=1").unwrap().split, Some(Pos::Fixed(1)));
        assert_eq!(Method::parse("chunk=4").unwrap().chunk, Some(4));
    }

    #[test]
    fn split_inside_server_name() {
        let hello = tls::client_hello("discord.com");
        let sni = tls::sni_offset(&hello).unwrap();
        let (out, at) = Method::parse("split=sni+1").unwrap().apply(&hello);
        assert_eq!(out, hello);
        assert_eq!(at, Some(sni + 1));
    }

    #[test]
    fn split_after_record_split_is_shifted() {
        let hello = tls::client_hello("discord.com");
        let sni = tls::sni_offset(&hello).unwrap();
        let (out, at) = Method::parse("tlsrec=sni+1 split=sni+3").unwrap().apply(&hello);
        assert_eq!(out.len(), hello.len() + 5);
        assert_eq!(at, Some(sni + 3 + 5));
        assert_eq!(&out[sni + 5 + 1..sni + 5 + 11], b"iscord.com");
    }

    #[test]
    fn multi_record_and_chunk_segments() {
        let hello = tls::client_hello("discord.com");
        let (out, cuts) = Method::parse("tlsrec=sni+1,sni+4 chunk=4").unwrap().plan_segments(&hello);
        assert_eq!(out.len(), hello.len() + 10);
        assert!(cuts.len() >= 4);
        assert!(cuts.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn non_tls_is_passed_through() {
        let data = b"\x00\x01\x02";
        let (out, at) = Method::parse("tlsrec=sni+1 split=sni+1").unwrap().apply(data);
        assert_eq!(out, data);
        assert_eq!(at, None);
    }

    #[test]
    fn splits_plain_http_host() {
        let req = b"GET / HTTP/1.1\r\nHost: discord.com\r\nConnection: close\r\n\r\n";
        let (out, at) = Method::parse("tlsrec=sni+1 split=sni+3").unwrap().apply(req);
        assert_eq!(out, req);
        let at = at.unwrap();
        assert_eq!(&out[at..at + 8], b"cord.com");
    }
}
