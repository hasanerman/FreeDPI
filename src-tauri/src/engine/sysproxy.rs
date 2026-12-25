use std::path::PathBuf;
use std::process::Command;

use super::EngineError;

const NETWORKSETUP: &str = "/usr/sbin/networksetup";

const PROXY_VARS: &[&str] = &["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy"];

fn set_session_proxy(value: Option<&str>) {
    for name in PROXY_VARS {
        let mut command = Command::new("/bin/launchctl");
        match value {
            Some(url) => command.args(["setenv", name, url]),
            None => command.args(["unsetenv", name]),
        };
        let _ = command.status();
    }
}

fn store() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/FreeDPI-previous-proxy.txt"))
}

fn parse(text: &str) -> Option<(String, String)> {
    let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)).map(|v| v.trim().to_string());
    let server = value("Server:")?;
    let port = value("Port:")?;
    let ours = server == "127.0.0.1" || server.is_empty();
    (value("Enabled:")? == "Yes" && !ours).then_some((server, port))
}

fn save_previous() {
    let Some(path) = store().filter(|p| !p.exists()) else {
        return;
    };
    let mut lines = Vec::new();
    for service in services() {
        for (get, set) in [("-getwebproxy", "-setwebproxy"), ("-getsecurewebproxy", "-setsecurewebproxy")] {
            let Ok(out) = Command::new(NETWORKSETUP).args([get, &service]).output() else {
                continue;
            };
            if let Some((server, port)) = parse(&String::from_utf8_lossy(&out.stdout)) {
                lines.push(format!("{set}\t{service}\t{server}\t{port}"));
            }
        }
    }
    if !lines.is_empty() {
        let _ = std::fs::write(path, lines.join("\n"));
    }
}

fn restore_commands(saved: &str) -> Vec<Vec<String>> {
    saved
        .lines()
        .map(|line| line.split('\t').map(String::from).collect::<Vec<_>>())
        .filter(|parts| parts.len() == 4)
        .collect()
}

pub fn enable(port: u16) -> Result<bool, EngineError> {
    save_previous();
    let address = format!("http://127.0.0.1:{port}");
    let port = port.to_string();
    let commands: Vec<Vec<String>> = services()
        .into_iter()
        .flat_map(|service| {
            [
                vec!["-setwebproxy".into(), service.clone(), "127.0.0.1".into(), port.clone()],
                vec!["-setsecurewebproxy".into(), service, "127.0.0.1".into(), port.clone()],
            ]
        })
        .collect();
    if let Err(error) = apply(&commands) {
        let commands = off_commands();
        if direct(&commands) {
            if let Some(path) = store() {
                let _ = std::fs::remove_file(path);
            }
        }
        return Err(error);
    }
    set_session_proxy(Some(&address));
    Ok(true)
}

pub fn disable() -> Result<(), EngineError> {
    set_session_proxy(None);
    let result = apply(&off_commands());
    if result.is_ok() {
        if let Some(path) = store() {
            let _ = std::fs::remove_file(path);
        }
    }
    result
}

fn off_commands() -> Vec<Vec<String>> {
    let saved = store().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    let services = services();
    let restore: Vec<Vec<String>> = restore_commands(&saved).into_iter().filter(|c| services.contains(&c[1])).collect();
    let mut commands = Vec::new();
    for service in services {
        for (set, state) in [("-setwebproxy", "-setwebproxystate"), ("-setsecurewebproxy", "-setsecurewebproxystate")] {
            if !restore.iter().any(|c| c[0] == set && c[1] == service) {
                commands.push(vec![state.to_string(), service.clone(), "off".to_string()]);
            }
        }
    }
    commands.extend(restore);
    commands
}

fn services() -> Vec<String> {
    let Ok(output) = Command::new(NETWORKSETUP).arg("-listallnetworkservices").output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('*'))
        .map(String::from)
        .collect()
}

fn apply(commands: &[Vec<String>]) -> Result<(), EngineError> {
    if commands.is_empty() {
        return Err(EngineError::SystemProxy);
    }
    if direct(commands) {
        return Ok(());
    }

    let script = commands
        .iter()
        .map(|args| {
            std::iter::once(NETWORKSETUP.to_string())
                .chain(args.iter().map(|a| shell_quote(a)))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("; ");
    let apple = format!(
        "do shell script \"{}\" with administrator privileges",
        script.replace('\\', "\\\\").replace('"', "\\\"")
    );
    match Command::new("/usr/bin/osascript").arg("-e").arg(apple).status() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(EngineError::SystemProxy),
    }
}

fn direct(commands: &[Vec<String>]) -> bool {
    commands.iter().all(|args| {
        Command::new(NETWORKSETUP).args(args).output().is_ok_and(|out| {
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            out.status.success() && !text.contains("Error")
        })
    })
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_a_foreign_enabled_proxy() {
        let text = |on: &str, server: &str| format!("Enabled: {on}\nServer: {server}\nPort: 3128\nAuthenticated Proxy Enabled: 0\n");
        assert_eq!(parse(&text("Yes", "proxy.work")), Some(("proxy.work".into(), "3128".into())));
        assert_eq!(parse(&text("No", "proxy.work")), None);
        assert_eq!(parse(&text("Yes", "127.0.0.1")), None);
    }

    #[test]
    fn reads_saved_lines() {
        assert_eq!(restore_commands("-setwebproxy\tWi-Fi\tproxy.work\t3128\nbroken").len(), 1);
    }
}
