use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog::{self, Region};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub region: Region,
    pub targets: Vec<String>,
    pub custom: Vec<String>,
    pub selective: bool,
    pub custom_doh: String,
    pub windows_dns: String,
    pub custom_profile: String,
    pub excluded: Vec<String>,
    pub autostart: bool,
    pub language: String,
    pub profile: Option<String>,
    pub engine_active: bool,
    pub notifications: bool,
    pub after_vpn: bool,
    pub debug: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub region: Region,
    pub targets: Vec<String>,
    pub custom: Vec<String>,
    #[serde(default)]
    pub selective: bool,
    #[serde(default)]
    pub custom_doh: String,
    #[serde(default)]
    pub windows_dns: String,
    #[serde(default)]
    pub custom_profile: String,
    #[serde(default)]
    pub excluded: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            region: Region::Auto,
            targets: vec!["discord".into()],
            custom: Vec::new(),
            selective: false,
            custom_doh: String::new(),
            windows_dns: "yandex".into(),
            custom_profile: String::new(),
            excluded: Vec::new(),
            autostart: false,
            language: String::new(),
            profile: None,
            engine_active: false,
            notifications: true,
            after_vpn: true,
            debug: false,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }

    pub fn apply(&mut self, prefs: Preferences) {
        if self.region != prefs.region {
            self.profile = None;
        }
        self.region = prefs.region;
        self.selective = prefs.selective;
        self.custom_doh = normalize_doh_url(&prefs.custom_doh);
        self.windows_dns = normalize_windows_dns(&prefs.windows_dns);
        self.custom_profile = normalize_profile(&prefs.custom_profile);
        self.excluded = domains(&prefs.excluded);
        self.targets = prefs
            .targets
            .into_iter()
            .filter(|id| catalog::TARGETS.iter().any(|t| t.id == id))
            .collect();
        self.custom = domains(&prefs.custom);
    }

    pub fn add_site(&mut self, domain: &str) -> bool {
        if let Some(id) = catalog::target_for(domain) {
            if self.targets.iter().any(|t| t == id) {
                return false;
            }
            self.targets.push(id.to_string());
            return true;
        }
        if self.custom.iter().any(|d| d == domain) {
            return false;
        }
        self.custom.push(domain.to_string());
        true
    }

    pub fn in_turkey(&self) -> bool {
        self.region == Region::Turkey || (self.region == Region::Auto && self.language == "tr")
    }

    pub fn set_language(&mut self, lang: &str) {
        let lang = lang.to_ascii_lowercase();
        self.language = if lang.starts_with("tr") {
            "tr"
        } else if lang.starts_with("ru") {
            "ru"
        } else {
            "en"
        }
        .into();
    }
}

fn domains(input: &[String]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for domain in input.iter().filter_map(|d| catalog::normalize_domain(d)) {
        if !list.contains(&domain) {
            list.push(domain);
        }
    }
    list
}

const MANAGED_FLAGS: &[&str] = &["--blacklist", "--dns-addr", "--dns-port", "--dnsv6-addr", "--dnsv6-port", "--fake-from-hex-file"];

pub fn normalize_profile(input: &str) -> String {
    let text = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.len() > 300 {
        return String::new();
    }
    let safe = text
        .split(' ')
        .all(|token| token.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.,:=+/".contains(&b)) && !MANAGED_FLAGS.contains(&token));
    if !safe {
        return String::new();
    }
    if cfg!(windows) {
        if text.starts_with('-') { text } else { String::new() }
    } else if crate::engine::proxy::Method::parse(&text).is_some() {
        text
    } else {
        String::new()
    }
}

pub fn normalize_doh_url(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 256 || trimmed.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return String::new();
    }
    match reqwest::Url::parse(trimmed) {
        Ok(url) if url.scheme() == "https" && url.host_str().is_some() => trimmed.to_string(),
        _ => String::new(),
    }
}

pub fn normalize_windows_dns(input: &str) -> String {
    match input.trim().to_ascii_lowercase().as_str() {
        "cloudflare" => "cloudflare".into(),
        "quad9" => "quad9".into(),
        "adguard" => "adguard".into(),
        "system" => "system".into(),
        _ => "yandex".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_safe_internet_only_in_turkey() {
        let mut settings = Settings::default();
        assert!(!settings.in_turkey());
        settings.set_language("tr");
        assert!(settings.in_turkey());
        settings.region = Region::Russia;
        assert!(!settings.in_turkey());
        settings.set_language("en");
        settings.region = Region::Turkey;
        assert!(settings.in_turkey());
    }

    #[test]
    fn adds_sites_once() {
        let mut settings = Settings::default();
        settings.targets.clear();
        assert!(settings.add_site("discord.com"));
        assert_eq!(settings.targets, vec!["discord"]);
        assert!(!settings.add_site("discord.com"));
        assert!(settings.add_site("example.org"));
        assert!(!settings.add_site("example.org"));
        assert_eq!(settings.custom, vec!["example.org"]);
    }

    #[test]
    fn preferences_are_sanitized() {
        let mut settings = Settings { profile: Some("-9".into()), ..Default::default() };
        settings.apply(Preferences {
            region: Region::Turkey,
            targets: vec!["discord".into(), "unknown".into()],
            custom: vec!["Example.com".into(), "example.com/path".into(), "not a domain".into()],
            selective: true,
            custom_doh: " https://dns.quad9.net/dns-query ".into(),
            windows_dns: "cloudflare".into(),
            custom_profile: if cfg!(windows) { "-5  --set-ttl 3".into() } else { "split=2".into() },
            excluded: vec!["Bank.com".into(), "bank.com".into(), "bad domain".into()],
        });
        assert_eq!(settings.excluded, vec!["bank.com"]);
        assert!(!settings.custom_profile.is_empty());
        assert_eq!(normalize_profile("-5 & calc.exe"), "");
        assert_eq!(normalize_profile("-5 --blacklist C:/x.txt"), "");
        assert!(settings.selective);
        assert_eq!(settings.targets, vec!["discord"]);
        assert_eq!(settings.custom, vec!["example.com"]);
        assert_eq!(settings.custom_doh, "https://dns.quad9.net/dns-query");
        assert_eq!(settings.windows_dns, "cloudflare");
        assert_eq!(settings.profile, None);
        assert_eq!(normalize_doh_url("http://1.1.1.1/dns-query"), "");
        assert_eq!(normalize_windows_dns("invalid"), "yandex");
    }

    #[test]
    fn language_is_normalized() {
        let mut settings = Settings::default();
        settings.set_language("tr-TR");
        assert_eq!(settings.language, "tr");
        settings.set_language("ru-RU");
        assert_eq!(settings.language, "ru");
        settings.set_language("de-DE");
        assert_eq!(settings.language, "en");
    }
}
