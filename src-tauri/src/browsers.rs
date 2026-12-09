use std::path::{Path, PathBuf};

pub struct SecureDns {
    pub browser: &'static str,
    pub provider: Option<String>,
}

const CHROMIUM: &[(&str, &str, &str)] = &[
    ("Chrome", "Google\\Chrome\\User Data", "Google\\Chrome"),
    ("Edge", "Microsoft\\Edge\\User Data", "Microsoft\\Edge"),
    ("Brave", "BraveSoftware\\Brave-Browser\\User Data", "BraveSoftware\\Brave"),
    ("Opera", "", "Opera Software"),
    ("Yandex", "Yandex\\YandexBrowser\\User Data", "YandexBrowser"),
];

fn provider(templates: &str) -> Option<String> {
    let first = templates.split_whitespace().next()?;
    let host = first.split("://").nth(1)?.split(['/', '{', ':']).next()?;
    (!host.is_empty()).then(|| host.to_string())
}

fn chromium_mode(local_state: &Path) -> Option<(String, Option<String>)> {
    let text = std::fs::read_to_string(local_state).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let doh = json.get("dns_over_https")?;
    let mode = doh.get("mode")?.as_str()?.to_string();
    let templates = doh.get("templates").and_then(|t| t.as_str()).and_then(provider);
    Some((mode, templates))
}

#[cfg(windows)]
fn policy_mode(key: &str) -> Option<String> {
    for hive in ["HKLM", "HKCU"] {
        let path = format!("{hive}\\SOFTWARE\\Policies\\{key}");
        let mut command = std::process::Command::new("reg");
        command.args(["query", &path, "/v", "DnsOverHttpsMode"]);
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let Ok(output) = command.output() else { continue };
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(mode) = text
            .lines()
            .find(|l| l.contains("DnsOverHttpsMode"))
            .and_then(|l| l.split_whitespace().last())
        {
            return Some(mode.to_string());
        }
    }
    None
}

fn firefox_mode(profiles: &Path) -> Option<Option<String>> {
    for entry in std::fs::read_dir(profiles).ok()?.flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path().join("prefs.js")) else { continue };
        let value = |key: &str| {
            text.lines()
                .find(|l| l.contains(&format!("\"{key}\"")))
                .and_then(|l| l.rsplit(',').next())
                .map(|v| v.trim().trim_end_matches(");").trim().trim_matches('"').to_string())
        };
        if matches!(value("network.trr.mode").as_deref(), Some("2") | Some("3")) {
            return Some(value("network.trr.uri").as_deref().and_then(provider));
        }
    }
    None
}

#[cfg(windows)]
pub fn secure_dns() -> Vec<SecureDns> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let mut found = Vec::new();
    for (name, dir, policy) in CHROMIUM {
        if let Some(mode) = policy_mode(policy) {
            if mode == "secure" {
                found.push(SecureDns { browser: name, provider: None });
            }
            continue;
        }
        let state = if dir.is_empty() {
            roaming.as_ref().map(|r| r.join("Opera Software\\Opera Stable\\Local State"))
        } else {
            local.as_ref().map(|l| l.join(dir).join("Local State"))
        };
        if let Some((mode, provider)) = state.as_deref().and_then(chromium_mode) {
            if mode == "secure" {
                found.push(SecureDns { browser: name, provider });
            }
        }
    }
    if let Some(provider) = roaming.map(|r| r.join("Mozilla\\Firefox\\Profiles")).as_deref().and_then(firefox_mode) {
        found.push(SecureDns { browser: "Firefox", provider });
    }
    found
}

#[cfg(not(windows))]
pub fn secure_dns() -> Vec<SecureDns> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_provider_host() {
        assert_eq!(provider("https://chrome.cloudflare-dns.com/dns-query").as_deref(), Some("chrome.cloudflare-dns.com"));
        assert_eq!(provider("https://dns.google/dns-query{?dns}").as_deref(), Some("dns.google"));
        assert_eq!(provider(""), None);
    }

    #[test]
    fn reads_chromium_local_state() {
        let dir = std::env::temp_dir().join(format!("freedpi-browsers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Local State");
        std::fs::write(&file, r#"{"dns_over_https":{"mode":"secure","templates":"https://dns.quad9.net/dns-query"}}"#).unwrap();
        let (mode, provider) = chromium_mode(&file).unwrap();
        assert_eq!(mode, "secure");
        assert_eq!(provider.as_deref(), Some("dns.quad9.net"));
        let profile = dir.join("abc.default");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("prefs.js"), "user_pref(\"network.trr.mode\", 3);\nuser_pref(\"network.trr.uri\", \"https://mozilla.cloudflare-dns.com/dns-query\");\n").unwrap();
        assert_eq!(firefox_mode(&dir), Some(Some("mozilla.cloudflare-dns.com".into())));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
