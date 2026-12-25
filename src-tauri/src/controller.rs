use std::future::Future;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{watch, Mutex as AsyncMutex};

use crate::autostart;
use crate::diag;
use crate::catalog;
use crate::engine::{Engine, EngineError, Running};
use crate::log;
use crate::network;
use crate::notify;
use crate::i18n;
use crate::probe;
use crate::safenet::{self, Profile};
use crate::settings::{Preferences, Settings};
use crate::tray;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Off,
    Connecting,
    On,
    Stopping,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub phase: Phase,
    pub step: usize,
    pub total: usize,
    pub profile: Option<String>,
    pub error: Option<String>,
    pub since: Option<u64>,
    pub port: Option<u16>,
    pub manual_proxy: bool,
    pub skipped: Vec<String>,
    pub dns_fallback: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Safety {
    pub profile: Option<Profile>,
    pub udp_cut: Option<bool>,
}

struct Found {
    running: Running,
    profile: String,
    working: Vec<String>,
    skipped: Vec<String>,
    dns_fallback: Option<String>,
}

impl Status {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            step: 0,
            total: 0,
            profile: None,
            error: None,
            since: None,
            port: None,
            manual_proxy: false,
            skipped: Vec::new(),
            dns_fallback: None,
        }
    }

    fn connecting(step: usize, total: usize) -> Self {
        Self { step, total, ..Self::new(Phase::Connecting) }
    }

    fn on(profile: String, step: usize, total: usize, port: Option<u16>, manual_proxy: bool) -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Self { profile: Some(profile), step, total, since: Some(since), port, manual_proxy, ..Self::new(Phase::On) }
    }

    fn failed(error: &EngineError) -> Self {
        Self { error: Some(error.code().into()), ..Self::new(Phase::Error) }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub number: usize,
    pub custom: bool,
    pub ok: bool,
    pub ms: Option<u64>,
}

#[derive(Clone, Serialize)]
struct TrialProgress {
    step: usize,
    total: usize,
}

enum Stop {
    Cancelled,
    Failed(EngineError),
}

pub struct Controller {
    app: AppHandle,
    path: PathBuf,
    engine: Engine,
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    session: AsyncMutex<Option<Running>>,
    cancel: Mutex<Option<watch::Sender<bool>>>,
    failures: Mutex<u32>,
    partial_failures: Mutex<u32>,
    demoted: Mutex<Option<String>>,
    recovering: Mutex<bool>,
    wanted: Mutex<bool>,
    testing: Mutex<bool>,
    working: Mutex<Vec<String>>,
    safety: Mutex<Safety>,
    safety_notified: Mutex<bool>,
    safety_read: Mutex<Instant>,
}

const MAX_FAILURES: u32 = 2;
const MAX_PARTIAL_FAILURES: u32 = 6;
const SAFETY_RECHECK: Duration = Duration::from_secs(10 * 60);
const SAFETY_LIMIT: Duration = Duration::from_secs(5);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn allowed_failures(partial: bool, limit: u32) -> u32 {
    if partial {
        MAX_PARTIAL_FAILURES
    } else {
        limit
    }
}

async fn cancellable<F: Future>(cancel: &mut watch::Receiver<bool>, future: F) -> Option<F::Output> {
    tokio::select! {
        output = future => Some(output),
        _ = cancel.wait_for(|stop| *stop) => None,
    }
}

impl Controller {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        let path = app.path().app_config_dir()?.join("settings.json");
        let mut settings = Settings::load(&path);
        if settings.engine_active {
            Engine::recover();
            settings.engine_active = false;
        }
        settings.autostart = autostart::enabled();
        let _ = settings.save(&path);

        Ok(Self {
            app: app.clone(),
            path,
            engine: Engine::new(app.path().resource_dir()?),
            settings: Mutex::new(settings),
            status: Mutex::new(Status::new(Phase::Off)),
            session: AsyncMutex::new(None),
            cancel: Mutex::new(None),
            failures: Mutex::new(0),
            partial_failures: Mutex::new(0),
            demoted: Mutex::new(None),
            recovering: Mutex::new(false),
            wanted: Mutex::new(false),
            testing: Mutex::new(false),
            working: Mutex::new(Vec::new()),
            safety: Mutex::new(Safety::default()),
            safety_notified: Mutex::new(false),
            safety_read: Mutex::new(Instant::now()),
        })
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    pub fn safety(&self) -> Safety {
        *lock(&self.safety)
    }

    fn set_safety(&self, next: Safety) {
        let previous = std::mem::replace(&mut *lock(&self.safety), next);
        if previous == next {
            return;
        }
        log::write(format!("safe internet {:?}, udp cut {:?}", next.profile, next.udp_cut));
        let _ = self.app.emit("safety", next);
        let on = next.profile.is_some_and(Profile::on);
        if on && !std::mem::replace(&mut *lock(&self.safety_notified), true) {
            self.notify(i18n::labels(&self.settings().language).safe_internet);
        }
    }

    fn engine_out_of_the_way(&self) -> bool {
        !cfg!(windows) || (matches!(self.status().phase, Phase::Off | Phase::Error) && !*lock(&self.testing))
    }

    async fn read_safety(&self, direct: bool) -> Safety {
        let started_direct = direct || self.engine_out_of_the_way();
        let found = safenet::profile().await;
        *lock(&self.safety_read) = Instant::now();
        let trusted = started_direct && (direct || self.engine_out_of_the_way());
        let previous = self.safety();
        let profile = match found {
            Profile::Off if !trusted => Profile::Unknown,
            other => other,
        };
        if profile == Profile::Unknown && previous.profile.is_some_and(Profile::on) {
            return Safety { profile: Some(Profile::Unknown), udp_cut: None };
        }
        let next = Safety { profile: Some(profile), udp_cut: previous.udp_cut.filter(|_| profile.on()) };
        self.set_safety(next);
        next
    }

    pub async fn check_safety(&self) -> Safety {
        self.read_safety(false).await
    }

    pub async fn watch_safety(&self) {
        if !self.settings().in_turkey() {
            self.set_safety(Safety::default());
            return;
        }
        if !network::online() || matches!(self.status().phase, Phase::Connecting | Phase::Stopping) {
            return;
        }
        let safety = self.safety();
        if safety.profile.is_none() {
            self.read_safety(false).await;
            return;
        }
        if !safety.profile.is_some_and(Profile::on) {
            return;
        }
        if self.engine_out_of_the_way() && lock(&self.safety_read).elapsed() > SAFETY_RECHECK {
            self.read_safety(false).await;
        } else if safety.udp_cut.is_none() {
            let cut = safenet::udp().await.cut();
            if self.safety() == safety {
                self.set_safety(Safety { udp_cut: Some(cut), ..safety });
            }
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    fn update<F: FnOnce(&mut Settings)>(&self, change: F) -> Settings {
        let mut settings = lock(&self.settings);
        change(&mut settings);
        let _ = settings.save(&self.path);
        settings.clone()
    }

    fn publish(&self) {
        let status = self.status();
        let settings = self.settings();
        let _ = self.app.emit("status", &status);
        let _ = self.app.emit("settings", &settings);
        tray::update(&self.app, &status, &settings);
    }

    fn set_status(&self, status: Status) {
        if status.phase != Phase::Connecting {
            log::write(format!(
                "status {:?}{}{}",
                status.phase,
                status.profile.as_deref().map(|p| format!(" profile={p}")).unwrap_or_default(),
                status.error.as_deref().map(|e| format!(" error={e}")).unwrap_or_default()
            ));
        }
        *lock(&self.status) = status;
        self.publish();
    }

    pub fn detect_language(&self, language: &str) {
        if self.settings().language.is_empty() {
            self.set_language(language);
        }
    }

    pub fn set_language(&self, language: &str) -> Settings {
        let settings = self.update(|s| s.set_language(language));
        self.publish();
        settings
    }

    pub async fn open_site(&self, input: &str) {
        let Some(domain) = catalog::normalize_domain(input) else {
            log::warn("ignored an invalid site from another app");
            return;
        };
        let mut changed = false;
        self.update(|s| changed = s.add_site(&domain));
        self.publish();
        log::write(format!("site {domain} requested by another app{}", if changed { ", added" } else { "" }));
        *lock(&self.wanted) = true;
        match self.status().phase {
            Phase::Off | Phase::Error => self.connect().await,
            Phase::On if changed => {
                self.reconnect().await;
            }
            _ => {}
        }
    }

    pub fn save_preferences(&self, preferences: Preferences) -> Settings {
        let settings = self.update(|s| s.apply(preferences));
        self.publish();
        settings
    }

    pub async fn set_autostart(&self, enabled: bool) -> Result<Settings, String> {
        let result = tokio::task::spawn_blocking(move || autostart::set(enabled))
            .await
            .map_err(|e| e.to_string())?;
        let actual = tokio::task::spawn_blocking(autostart::enabled).await.unwrap_or(false);
        let settings = self.update(|s| s.autostart = actual);
        self.publish();
        result.map(|_| settings)
    }

    fn notify(&self, body: &str) {
        if self.settings().notifications {
            notify::show(&self.app, body);
        }
    }

    pub async fn ping(&self) -> Option<u32> {
        let settings = self.settings();
        let urls = catalog::target_urls(&settings.targets, &settings.custom);
        let host = urls
            .iter()
            .find_map(|u| reqwest::Url::parse(u).ok().and_then(|u| u.host_str().map(String::from)))?;
        network::tcp_ping(&host).await
    }

    pub fn set_debug(&self, enabled: bool) -> Settings {
        let settings = self.update(|s| s.debug = enabled);
        log::write(if enabled { "debug mode on" } else { "debug mode off" });
        self.publish();
        settings
    }

    pub async fn run_diagnostics(&self) -> diag::Report {
        let settings = self.settings();
        let status = self.status();
        log::write("diagnostics started");
        let urls = catalog::target_urls(&settings.targets, &settings.custom);
        let mut history = log::recent();
        let skip = history.len().saturating_sub(60);
        history.drain(..skip);
        let ctx = diag::Context {
            urls: urls.clone(),
            proxy_port: self.proxy_port(),
            connected: status.phase == Phase::On,
            custom_doh: settings.custom_doh.clone(),
            windows_dns: status.dns_fallback.clone().unwrap_or_else(|| settings.windows_dns.clone()),
            turkey: settings.in_turkey(),
            summary: vec![
                format!("status: {:?}, setting {}/{}", status.phase, status.step, status.total),
                format!("region: {:?}, only test sites: {}", settings.region, settings.selective),
                format!("test sites: {}", urls.join(", ")),
            ],
            history,
        };
        let report = diag::run(ctx).await;
        log::write("diagnostics finished");
        report
    }

    pub fn set_after_vpn(&self, enabled: bool) -> Settings {
        let settings = self.update(|s| s.after_vpn = enabled);
        self.publish();
        settings
    }

    pub fn set_notifications(&self, enabled: bool) -> Settings {
        let settings = self.update(|s| s.notifications = enabled);
        self.publish();
        settings
    }

    pub async fn disconnect_by_user(&self) {
        *lock(&self.wanted) = false;
        let was = self.status().phase;
        self.disconnect().await;
        if was == Phase::On {
            self.notify(i18n::labels(&self.settings().language).disconnected);
        }
    }

    pub async fn toggle(&self) {
        match self.status().phase {
            Phase::Off | Phase::Error => self.connect().await,
            Phase::Connecting | Phase::On => self.disconnect_by_user().await,
            Phase::Stopping => {}
        }
    }

    pub async fn connect(&self) {
        let (sender, mut cancel) = watch::channel(false);
        let testing = *lock(&self.testing);
        if testing {
            self.cancel_current();
        }
        {
            let mut status = lock(&self.status);
            if matches!(status.phase, Phase::Connecting | Phase::On | Phase::Stopping) {
                return;
            }
            *lock(&self.cancel) = Some(sender);
            *lock(&self.wanted) = true;
            *status = Status::connecting(0, 0);
        }
        self.publish();

        let mut session = self.session.lock().await;
        let result = match self.search(&mut cancel).await {
            Ok(found) if *cancel.borrow() => {
                found.running.stop().await;
                self.update(|s| s.engine_active = false);
                Err(Stop::Cancelled)
            }
            other => other,
        };
        *lock(&self.cancel) = None;

        let recovering = std::mem::take(&mut *lock(&self.recovering));
        let labels = i18n::labels(&self.settings().language);
        match (&result, recovering) {
            (Ok(_), true) => self.notify(labels.restored),
            (Ok(_), false) => self.notify(labels.connected),
            (Err(Stop::Failed(_)), true) => self.notify(labels.failed),
            (Err(Stop::Failed(_)), false) => self.notify(labels.not_connected),
            (Err(Stop::Cancelled), _) => {}
        }

        match result {
            Ok(found) => {
                let Found { running, profile, working, skipped, dns_fallback } = found;
                *lock(&self.working) = working;
                let port = running.probe_proxy();
                let manual_proxy = running.manual_proxy();
                *session = Some(running);
                self.update(|s| s.profile = Some(profile.clone()));
                let number = self.profile_number(&profile);
                self.set_status(Status {
                    skipped,
                    dns_fallback,
                    ..Status::on(profile, number.0, number.1, port, manual_proxy)
                });
            }
            Err(Stop::Cancelled) => self.set_status(Status::new(Phase::Off)),
            Err(Stop::Failed(error)) => self.set_status(Status::failed(&error)),
        }
    }

    fn cancel_current(&self) {
        if let Some(sender) = lock(&self.cancel).as_ref() {
            let _ = sender.send(true);
        }
    }

    async fn reconnect(&self) {
        self.disconnect().await;
        if *lock(&self.wanted) {
            self.connect().await;
        } else {
            *lock(&self.recovering) = false;
        }
    }

    pub fn waiting_for_internet(&self) -> bool {
        let status = self.status();
        status.phase == Phase::Error && status.error.as_deref() == Some(EngineError::Offline.code()) && *lock(&self.wanted)
    }

    pub async fn retry_offline(&self) {
        if network::internet().await && self.waiting_for_internet() {
            log::write("the internet is back, reconnecting");
            self.connect().await;
        }
    }

    pub async fn disconnect(&self) {
        self.cancel_current();
        let mut session = self.session.lock().await;
        if let Some(running) = session.take() {
            self.set_status(Status::new(Phase::Stopping));
            running.stop().await;
        }
        self.update(|s| s.engine_active = false);
        self.set_status(Status::new(Phase::Off));
    }

    pub async fn health_check(&self) {
        self.check(MAX_FAILURES).await;
    }

    pub async fn network_changed(&self) {
        *lock(&self.safety_notified) = false;
        self.set_safety(Safety::default());
        if self.waiting_for_internet() {
            self.retry_offline().await;
            return;
        }
        let phase = self.status().phase;
        if phase == Phase::Error && *lock(&self.wanted) && self.settings().after_vpn {
            log::write("network changed after a failure, reconnecting");
            *lock(&self.recovering) = true;
            self.connect().await;
            return;
        }
        if phase != Phase::On {
            return;
        }
        if let Some(running) = self.session.lock().await.as_mut() {
            if let Err(error) = running.refresh().await {
                log::write(format!("refresh failed: {}", error.code()));
            }
        }
        self.check(1).await;
    }

    pub fn diagnostics(&self) -> String {
        let settings = self.settings();
        let status = self.status();
        let mut out = vec![
            format!("FreeDPI {}", env!("CARGO_PKG_VERSION")),
            format!("os: {} {}", std::env::consts::OS, std::env::consts::ARCH),
            format!("region: {:?}", settings.region),
            format!("targets: {}", settings.targets.join(", ")),
            format!("custom sites: {}", settings.custom.len()),
            format!("only test sites: {}", settings.selective),
            format!("autostart: {}", settings.autostart),
            format!("status: {:?} profile={:?} error={:?}", status.phase, status.profile, status.error),
            format!("online: {}", network::online()),
            String::new(),
        ];
        out.extend(log::recent());
        out.join("\n")
    }

    async fn check(&self, limit: u32) {
        if self.status().phase != Phase::On {
            *lock(&self.failures) = 0;
            *lock(&self.partial_failures) = 0;
            return;
        }
        if !network::online() {
            return;
        }
        let settings = self.settings();
        let urls = lock(&self.working).clone();
        let results = probe::sites(&urls, self.proxy_port()).await;
        let mut ok = results.iter().all(|r| *r);
        if !ok {
            if !network::internet().await {
                log::warn("the internet is down, keeping the current setting");
                *lock(&self.failures) = 0;
                *lock(&self.partial_failures) = 0;
                return;
            }
            if results.contains(&true) {
                ok = true;
                for (url, _) in urls.iter().zip(&results).filter(|(_, r)| !**r) {
                    ok &= probe::unreachable(url).await;
                }
            }
        }
        if self.status().phase != Phase::On {
            return;
        }
        let partial = results.contains(&true);
        if ok || partial {
            *lock(&self.failures) = 0;
        }
        if ok {
            *lock(&self.partial_failures) = 0;
            if settings.debug {
                log::write("health check ok");
            }
            return;
        }
        let allowed = allowed_failures(partial, limit);
        {
            let mut failures = lock(if partial { &self.partial_failures } else { &self.failures });
            *failures += 1;
            log::warn(format!("health check failed ({}/{allowed})", *failures));
            if *failures < allowed {
                return;
            }
            *failures = 0;
        }
        log::write("searching for a new setting");
        *lock(&self.recovering) = true;
        self.notify(i18n::labels(&self.settings().language).lost);
        if limit > 1 {
            *lock(&self.demoted) = self.status().profile;
            self.update(|s| s.profile = None);
        }
        self.reconnect().await;
    }

    fn profile_number(&self, profile: &str) -> (usize, usize) {
        let all = Engine::profiles(self.settings().region);
        let index = all.iter().position(|p| *p == profile).map_or(0, |i| i + 1);
        (index, all.len())
    }

    pub fn proxy_port(&self) -> Option<u16> {
        self.status().port
    }

    fn candidates(settings: &Settings) -> Vec<String> {
        let mut profiles = catalog::ordered(Engine::profiles(settings.region), settings.profile.as_deref());
        if !settings.custom_profile.is_empty() {
            profiles.retain(|p| *p != settings.custom_profile);
            profiles.insert(0, settings.custom_profile.clone());
        }
        profiles
    }

    pub async fn test_all(&self) -> Result<Vec<Trial>, String> {
        {
            let mut testing = lock(&self.testing);
            if *testing || !matches!(self.status().phase, Phase::Off | Phase::Error) {
                return Err("busy".into());
            }
            *testing = true;
        }
        let _ = self.app.emit("trial", TrialProgress { step: 0, total: 0 });
        let result = self.run_trials().await;
        *lock(&self.testing) = false;
        result
    }

    async fn run_trials(&self) -> Result<Vec<Trial>, String> {
        let session = self.session.lock().await;
        if session.is_some() {
            return Err("busy".into());
        }
        let (sender, mut cancel) = watch::channel(false);
        *lock(&self.cancel) = Some(sender);
        let cancelled = || "cancelled".to_string();
        let settings = self.settings();
        let mut urls = catalog::target_urls(&settings.targets, &settings.custom);
        let only = settings
            .selective
            .then(|| catalog::target_domains(&settings.targets, &settings.custom));
        let profiles = Self::candidates(&settings);
        self.engine.prepare().await.map_err(|e| e.code().to_string())?;
        let dns = cancellable(&mut cancel, probe::choose_dns(&settings.windows_dns)).await.ok_or_else(cancelled)?;
        log::write(format!("testing all {} settings", profiles.len()));
        let total = profiles.len();
        let mut trials = Vec::new();
        for (index, profile) in profiles.iter().enumerate() {
            if *cancel.borrow() || !matches!(self.status().phase, Phase::Off | Phase::Error) {
                return Err(cancelled());
            }
            let _ = self.app.emit("trial", TrialProgress { step: index + 1, total });
            let custom = *profile == settings.custom_profile;
            let number = self.profile_number(profile).0;
            let started = std::time::Instant::now();
            let mut skipped = Vec::new();
            let (ok, ms) = match self
                .engine
                .start(profile, only.as_deref(), &settings.excluded, &dns, &settings.custom_doh)
                .await
            {
                Ok(mut running) => {
                    let results = if running.alive() {
                        cancellable(&mut cancel, async {
                            let results = probe::after_start(&urls, running.probe_proxy()).await;
                            let ms = started.elapsed().as_millis() as u64;
                            skipped = Self::dead_sites(&urls, &results).await;
                            (results, ms)
                        })
                        .await
                    } else {
                        Some((vec![false; urls.len()], 0))
                    };
                    running.stop().await;
                    let (results, ms) = results.ok_or_else(cancelled)?;
                    (urls.iter().zip(&results).all(|(url, ok)| *ok || skipped.contains(url)), ms)
                }
                Err(error) if error.fatal() => return Err(error.code().to_string()),
                Err(_) => (false, 0),
            };
            urls.retain(|url| !skipped.contains(url));
            let ms = ok.then_some(ms);
            log::write(format!(
                "test {}: setting {} {}",
                index + 1,
                if custom { "custom".to_string() } else { number.to_string() },
                ms.map_or("failed".to_string(), |m| format!("works ({m} ms)"))
            ));
            trials.push(Trial { number, custom, ok, ms });
        }
        let best = trials
            .iter()
            .zip(&profiles)
            .filter(|(t, _)| t.ok)
            .min_by_key(|(t, _)| t.ms)
            .map(|(_, p)| p.clone());
        if let Some(best) = best {
            self.update(|s| s.profile = Some(best));
            self.publish();
        }
        Ok(trials)
    }

    async fn dead_sites(urls: &[String], results: &[bool]) -> Vec<String> {
        let mut dead = Vec::new();
        if !results.contains(&true) {
            return dead;
        }
        for (url, _) in urls.iter().zip(results).filter(|(_, ok)| !**ok) {
            if probe::unreachable(url).await {
                log::warn(format!("{} does not answer at all, leaving it out of the check", probe::host(url)));
                dead.push(url.clone());
            }
        }
        dead
    }

    async fn search(&self, cancel: &mut watch::Receiver<bool>) -> Result<Found, Stop> {
        let settings = self.settings();
        let mut urls = catalog::target_urls(&settings.targets, &settings.custom);
        let only = settings
            .selective
            .then(|| catalog::target_domains(&settings.targets, &settings.custom));
        let mut profiles = Self::candidates(&settings);
        if let Some(demoted) = lock(&self.demoted).take() {
            if let Some(index) = profiles.iter().position(|p| *p == demoted) {
                let item = profiles.remove(index);
                profiles.push(item);
            }
        }
        log::write(format!(
            "search region={:?} targets={} selective={}",
            settings.region,
            settings.targets.join(","),
            settings.selective
        ));
        self.engine.prepare().await.map_err(Stop::Failed)?;

        let check_safety = !*lock(&self.recovering) && settings.in_turkey() && self.safety().profile.is_none();
        let before = cancellable(cancel, async {
            tokio::join!(probe::choose_dns(&settings.windows_dns), async {
                if check_safety {
                    let _ = tokio::time::timeout(SAFETY_LIMIT, self.read_safety(true)).await;
                }
            })
            .0
        });
        let dns = before.await.ok_or(Stop::Cancelled)?;
        let dns_fallback = (dns != settings.windows_dns).then(|| dns.clone());
        if dns_fallback.is_some() {
            log::warn(format!("DNS server {} does not answer, using {dns}", settings.windows_dns));
        }

        let total = profiles.len();
        let mut skipped: Vec<String> = Vec::new();
        let mut best: Option<(String, Vec<bool>)> = None;
        for (index, profile) in profiles.into_iter().enumerate() {
            if *cancel.borrow() {
                return Err(Stop::Cancelled);
            }
            self.set_status(Status::connecting(index + 1, total));
            let number = self.profile_number(&profile).0;
            log::write(format!("try {}/{total}: setting {number}", index + 1));
            let started = std::time::Instant::now();

            let mut running = match self
                .engine
                .start(&profile, only.as_deref(), &settings.excluded, &dns, &settings.custom_doh)
                .await
            {
                Ok(running) => running,
                Err(error) if error.fatal() => return Err(Stop::Failed(error)),
                Err(error) => {
                    log::error(format!("setting {number} failed to start: {error:?}"));
                    continue;
                }
            };

            let checked = if running.alive() {
                cancellable(cancel, async {
                    let results = probe::after_start(&urls, running.probe_proxy()).await;
                    let dead = Self::dead_sites(&urls, &results).await;
                    (results, dead)
                })
                .await
            } else {
                Some((vec![false; urls.len()], Vec::new()))
            };
            let Some((mut results, dead)) = checked else {
                running.stop().await;
                return Err(Stop::Cancelled);
            };
            if !dead.is_empty() {
                let keep: Vec<bool> = urls.iter().map(|url| !dead.contains(url)).collect();
                let filter = |list: &[bool]| list.iter().zip(&keep).filter(|(_, k)| **k).map(|(r, _)| *r).collect::<Vec<bool>>();
                results = filter(&results);
                best = best.map(|(p, r)| (p, filter(&r)));
                urls.retain(|url| !dead.contains(url));
                skipped.extend(dead);
            }

            if results.iter().all(|r| *r) {
                log::write(format!("setting {number} works ({} ms)", started.elapsed().as_millis()));
                return self.keep(running, profile, urls, skipped, dns_fallback).await;
            }

            log::warn(format!("setting {number} did not work ({} ms)", started.elapsed().as_millis()));
            running.stop().await;
            let count = |r: &[bool]| r.iter().filter(|ok| **ok).count();
            if count(&results) > best.as_ref().map_or(0, |(_, r)| count(r)) {
                best = Some((profile, results));
            } else if index == 0 && !cancellable(cancel, network::internet()).await.ok_or(Stop::Cancelled)? {
                return Err(Stop::Failed(EngineError::Offline));
            }
        }

        let Some((profile, results)) = best else {
            return Err(Stop::Failed(EngineError::NoProfile));
        };
        let (mut working, mut failed) = (Vec::new(), Vec::new());
        for (url, ok) in urls.into_iter().zip(results) {
            if ok {
                working.push(url);
            } else {
                failed.push(url);
            }
        }
        failed.extend(skipped);
        log::warn(format!("no setting opened every site, using setting {}", self.profile_number(&profile).0));
        let running = self
            .engine
            .start(&profile, only.as_deref(), &settings.excluded, &dns, &settings.custom_doh)
            .await
            .map_err(Stop::Failed)?;
        self.keep(running, profile, working, failed, dns_fallback).await
    }

    async fn keep(
        &self,
        mut running: Running,
        profile: String,
        working: Vec<String>,
        skipped: Vec<String>,
        dns_fallback: Option<String>,
    ) -> Result<Found, Stop> {
        self.update(|s| s.engine_active = true);
        if let Err(error) = running.activate().await {
            running.stop().await;
            self.update(|s| s.engine_active = false);
            return Err(Stop::Failed(error));
        }
        let skipped = skipped.iter().map(|url| probe::host(url)).collect();
        Ok(Found { running, profile, working, skipped, dns_fallback })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_flaky_site_gets_more_patience() {
        assert_eq!(allowed_failures(false, MAX_FAILURES), 2);
        assert_eq!(allowed_failures(false, 1), 1);
        assert_eq!(allowed_failures(true, 1), 6);
    }

    #[tokio::test]
    async fn disconnect_while_connecting_ends_off() {
        let phase = std::sync::Arc::new(Mutex::new(Phase::Off));
        let cancel: std::sync::Arc<Mutex<Option<watch::Sender<bool>>>> = std::sync::Arc::new(Mutex::new(None));
        let session: std::sync::Arc<AsyncMutex<Option<()>>> = std::sync::Arc::new(AsyncMutex::new(None));

        let (p1, c1, s1) = (phase.clone(), cancel.clone(), session.clone());
        let connect_task = tokio::spawn(async move {
            let (tx, rx) = watch::channel(false);
            {
                let mut st = lock(&p1);
                *lock(&c1) = Some(tx);
                *st = Phase::Connecting;
            }
            let mut guard = s1.lock().await;
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            let outcome = if *rx.borrow() { None } else { Some(()) };
            *lock(&c1) = None;
            match outcome {
                Some(v) => {
                    *guard = Some(v);
                    *lock(&p1) = Phase::On;
                }
                None => *lock(&p1) = Phase::Off,
            }
        });

        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        if let Some(tx) = lock(&cancel).as_ref() {
            let _ = tx.send(true);
        }
        {
            let mut guard = session.lock().await;
            guard.take();
            *lock(&phase) = Phase::Off;
        }
        connect_task.await.unwrap();

        assert_eq!(*lock(&phase), Phase::Off);
        assert!(session.lock().await.is_none());
    }
}
