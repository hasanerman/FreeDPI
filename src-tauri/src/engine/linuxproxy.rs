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

pub fn enable(port: u16) -> Result<bool, EngineError> {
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
    let _ = gsettings(&["set", "org.gnome.system.proxy", "mode", "none"]);
    let _ = kde(&[("ProxyType", "0")]);
    Ok(())
}
