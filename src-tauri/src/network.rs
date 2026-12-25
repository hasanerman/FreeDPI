use std::net::{IpAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::controller::Controller;
use crate::log;

const TICK: Duration = Duration::from_secs(5);
const HEALTH: Duration = Duration::from_secs(45);
const SLEEP_GAP: Duration = Duration::from_secs(20);
const SETTLE: Duration = Duration::from_secs(4);

pub fn local_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:53").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

pub async fn tcp_ping(host: &str) -> Option<u32> {
    let start = Instant::now();
    let connect = tokio::net::TcpStream::connect((host, 443));
    match tokio::time::timeout(Duration::from_secs(3), connect).await {
        Ok(Ok(_)) => Some(start.elapsed().as_millis() as u32),
        _ => None,
    }
}

pub async fn internet() -> bool {
    let mut set = tokio::task::JoinSet::new();
    for target in ["1.1.1.1:443", "8.8.8.8:443", "9.9.9.9:443", "connectivitycheck.gstatic.com:80", "www.msftconnecttest.com:80"] {
        set.spawn(tokio::time::timeout(Duration::from_secs(4), tokio::net::TcpStream::connect(target)));
    }
    while let Some(result) = set.join_next().await {
        if matches!(result, Ok(Ok(Ok(_)))) {
            return true;
        }
    }
    false
}

pub fn online() -> bool {
    local_address().is_some()
}

fn slept(gap: Duration) -> bool {
    gap > TICK + SLEEP_GAP
}

pub fn watch(controller: Arc<Controller>) {
    let safety = controller.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(TICK).await;
            safety.watch_safety().await;
        }
    });
    tauri::async_runtime::spawn(async move {
        let mut address = local_address();
        let mut last_health = Instant::now();
        loop {
            let before = SystemTime::now();
            tokio::time::sleep(TICK).await;
            let woke = slept(before.elapsed().unwrap_or_default());

            let current = local_address();
            let changed = current != address;
            address = current;

            if woke {
                log::write("system woke from sleep");
            }
            if changed {
                log::write(match current {
                    Some(_) => "network changed",
                    None => "network lost",
                });
            }
            if (woke || changed) && current.is_some() {
                tokio::time::sleep(SETTLE).await;
                controller.network_changed().await;
                last_health = Instant::now();
            } else if controller.waiting_for_internet() {
                controller.retry_offline().await;
                last_health = Instant::now();
            } else if last_health.elapsed() >= HEALTH {
                controller.health_check().await;
                last_health = Instant::now();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_sleep_from_the_wall_clock() {
        assert!(!slept(TICK));
        assert!(!slept(TICK + Duration::from_secs(5)));
        assert!(slept(Duration::from_secs(120)));
    }
}
