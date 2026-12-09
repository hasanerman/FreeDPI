use std::net::IpAddr;

pub const CLOUDFLARE_HOSTS: &[&str] = &["cloudflare.com", "www.cloudflare.com", "workers.dev", "pages.dev"];

const CLOUDFLARE_V4: &[(u32, u8)] = &[
    (0xADF5_3000, 20),
    (0x6715_F400, 22),
    (0x6716_C800, 22),
    (0x671F_0400, 22),
    (0x8D65_4000, 18),
    (0x6CA2_C000, 18),
    (0xBE5D_F000, 20),
    (0xBC72_6000, 20),
    (0xC5EA_F000, 22),
    (0xC629_8000, 17),
    (0xA29E_0000, 15),
    (0x6810_0000, 13),
    (0x6818_0000, 14),
    (0xAC40_0000, 13),
    (0x8300_4800, 22),
];

const CLOUDFLARE_V6: &[(u128, u8)] = &[
    (0x2400_cb00 << 96, 32),
    (0x2606_4700 << 96, 32),
    (0x2803_f800 << 96, 32),
    (0x2405_b500 << 96, 32),
    (0x2405_8100 << 96, 32),
    (0x2a06_98c0 << 96, 29),
    (0x2c0f_f248 << 96, 32),
];

pub fn cloudflare(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let value = u32::from(*v4);
            CLOUDFLARE_V4.iter().any(|(net, bits)| value >> (32 - bits) == net >> (32 - bits))
        }
        IpAddr::V6(v6) => {
            let value = u128::from(*v6);
            CLOUDFLARE_V6.iter().any(|(net, bits)| value >> (128 - bits) == net >> (128 - bits))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cloudflare_addresses() {
        assert!(cloudflare(&"162.159.135.232".parse().unwrap()));
        assert!(cloudflare(&"104.16.132.229".parse().unwrap()));
        assert!(cloudflare(&"172.67.1.1".parse().unwrap()));
        assert!(cloudflare(&"2606:4700::6810:84e5".parse().unwrap()));
        assert!(!cloudflare(&"8.8.8.8".parse().unwrap()));
        assert!(!cloudflare(&"142.250.184.14".parse().unwrap()));
    }
}
