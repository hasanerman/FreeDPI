use std::time::Duration;

use crate::engine::proxy::Resolver;

const ROUNDS: usize = 2;

#[cfg(windows)]
#[link(name = "dnsapi")]
extern "system" {
    fn DnsFlushResolverCache() -> i32;
}

fn flush_dns() {
    #[cfg(windows)]
    unsafe {
        DnsFlushResolverCache();
    }
}

pub async fn after_start(urls: &[String], proxy_port: Option<u16>) -> Vec<bool> {
    flush_dns();
    let mut results = sites(urls, proxy_port).await;
    if results.contains(&true) && results.contains(&false) {
        let failed: Vec<usize> = (0..urls.len()).filter(|i| !results[*i]).collect();
        let again: Vec<String> = failed.iter().map(|i| urls[*i].clone()).collect();
        for (index, ok) in failed.into_iter().zip(sites(&again, proxy_port).await) {
            results[index] = ok;
        }
    }
    results
}

pub async fn sites(urls: &[String], proxy_port: Option<u16>) -> Vec<bool> {
    let builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(7))
        .redirect(reqwest::redirect::Policy::none())
        .pool_max_idle_per_host(0)
        .user_agent(concat!("FreeDPI/", env!("CARGO_PKG_VERSION")));

    let builder = match proxy_port {
        Some(port) => match reqwest::Proxy::all(format!("http://127.0.0.1:{port}")) {
            Ok(proxy) => builder.proxy(proxy),
            Err(_) => return vec![false; urls.len()],
        },
        None => builder.no_proxy(),
    };

    let Ok(client) = builder.build() else {
        return vec![false; urls.len()];
    };

    let checks: Vec<_> = urls
        .iter()
        .map(|url| tokio::spawn(site(client.clone(), url.clone())))
        .collect();
    let mut results = Vec::new();
    for check in checks {
        results.push(matches!(check.await, Ok(true)));
    }
    results
}

async fn site(client: reqwest::Client, url: String) -> bool {
    for _ in 0..ROUNDS {
        if let Err(error) = client.get(&url).send().await {
            let (code, detail) = crate::diag::classify(&error);
            let short: String = detail.chars().take(160).collect();
            crate::log::warn(format!("probe {url} failed ({code}): {short}"));
            return false;
        }
    }
    true
}

pub fn host(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_else(|| url.to_string())
}

pub async fn unreachable(url: &str) -> bool {
    let host = host(url);
    let secure = tokio::time::timeout(Duration::from_secs(4), Resolver::new().lookup_secure(&host)).await;
    match secure.ok().flatten() {
        Some(ips) => !crate::diag::reachable_any(&ips).await,
        None => cfg!(windows) && crate::network::tcp_ping(&host).await.is_none(),
    }
}

#[cfg(windows)]
pub async fn choose_dns(wanted: &str) -> String {
    let mut order = vec![wanted];
    order.extend(["yandex", "cloudflare", "quad9", "adguard"].into_iter().filter(|d| *d != wanted));
    if wanted == "system" {
        return wanted.into();
    }
    let checks: Vec<_> = order
        .iter()
        .filter_map(|name| crate::diag::windows_dns_target(name))
        .map(|target| {
            tokio::spawn(async move {
                crate::diag::redirect_resolver_ok(target).await.is_some() || crate::diag::redirect_resolver_ok(target).await.is_some()
            })
        })
        .collect();
    for (name, check) in order.iter().zip(checks) {
        if matches!(check.await, Ok(true)) {
            return name.to_string();
        }
    }
    "system".into()
}

#[cfg(not(windows))]
pub async fn choose_dns(wanted: &str) -> String {
    wanted.into()
}
