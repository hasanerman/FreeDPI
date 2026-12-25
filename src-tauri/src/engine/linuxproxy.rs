use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::EngineError;

const HOST: &str = "127.0.0.1";

fn run(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn gsettings(args: &[&str]) -> bool {
    run("gsettings", args)
}

fn kde(group_key: &[(&str, &str)]) -> bool {
    for tool in ["kwriteconfig6", "kwriteconfig5"] {
        let mut ok = true;
        for (key, value) in group_key {
            ok &= run(tool, &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
        }
        if ok {
            return true;
        }
    }
    false
}

const GNOME: &[(&str, &str)] = &[
    ("org.gnome.system.proxy.http", "host"),
    ("org.gnome.system.proxy.http", "port"),
    ("org.gnome.system.proxy.https", "host"),
    ("org.gnome.system.proxy.https", "port"),
    ("org.gnome.system.proxy", "mode"),
];
const KDE: &[&str] = &["httpProxy", "httpsProxy", "ProxyType"];

fn store() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("freedpi-previous-proxy.txt"))
}

fn read(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string())
}

fn active(gnome_mode: &str, gnome_host: &str, kde_type: &str, kde_proxy: &str) -> bool {
    let gnome = gnome_mode == "auto" || (gnome_mode == "manual" && gnome_host != HOST);
    let kde = !matches!(kde_type, "" | "0") && !(kde_type == "1" && kde_proxy.contains(HOST));
    gnome || kde
}

fn save_previous() {
    let Some(path) = store().filter(|p| !p.exists()) else {
        return;
    };
    let mut lines = Vec::new();
    let mut gnome = Vec::new();
    for (schema, key) in GNOME {
        let value = read("gsettings", &["get", schema, key]).unwrap_or_default();
        lines.push(format!("gnome\t{schema}\t{key}\t{value}"));
        gnome.push(value);
    }
    let mut kde_values = Vec::new();
    for key in KDE {
        let args = ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", *key];
        let value = read("kreadconfig6", &args).or_else(|| read("kreadconfig5", &args)).unwrap_or_default();
        lines.push(format!("kde\t-\t{key}\t{value}"));
        kde_values.push(value);
    }
    if active(&gnome[4], &gnome[2], &kde_values[2], &kde_values[1]) {
        let _ = std::fs::write(path, lines.join("\n"));
    }
}

fn restore(saved: &str) {
    for line in saved.lines() {
        let parts: Vec<&str> = line.splitn(4, '\t').collect();
        match parts[..] {
            ["gnome", schema, key, value] if !value.is_empty() || key == "host" => {
                let _ = gsettings(&["set", schema, key, value]);
            }
            ["kde", _, key, value] => {
                let value = if key == "ProxyType" && value.is_empty() { "0" } else { value };
                let _ = kde(&[(key, value)]);
            }
            _ => {}
        }
    }
}

pub fn enable(port: u16) -> Result<bool, EngineError> {
    save_previous();
    let port = port.to_string();
    let mut gnome = true;
    for scheme in ["http", "https"] {
        let schema = format!("org.gnome.system.proxy.{scheme}");
        gnome &= gsettings(&["set", &schema, "host", HOST]);
        gnome &= gsettings(&["set", &schema, "port", &port]);
    }
    gnome &= gsettings(&["set", "org.gnome.system.proxy", "mode", "manual"]);
    let url = format!("http://{HOST} {port}");
    let kde_ok = kde(&[("ProxyType", "1"), ("httpProxy", &url), ("httpsProxy", &url)]);
    Ok(gnome || kde_ok)
}

pub fn disable() -> Result<(), EngineError> {
    if let Some(path) = store() {
        if let Ok(saved) = std::fs::read_to_string(&path) {
            restore(&saved);
            let _ = std::fs::remove_file(path);
            return Ok(());
        }
    }
    let _ = gsettings(&["set", "org.gnome.system.proxy", "mode", "none"]);
    let _ = kde(&[("ProxyType", "0")]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_only_a_foreign_proxy() {
        assert!(active("manual", "proxy.work", "", ""));
        assert!(active("auto", "", "", ""));
        assert!(active("none", "", "2", ""));
        assert!(!active("none", "", "0", ""));
        assert!(!active("manual", HOST, "1", "http://127.0.0.1 18080"));
    }
}
