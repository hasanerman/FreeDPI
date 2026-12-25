use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::catalog;
use crate::controller::{Controller, Safety, Status};
use crate::settings::{Preferences, Settings};
use crate::updater;

type Ctl<'a> = State<'a, Arc<Controller>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    status: Status,
    settings: Settings,
    safety: Safety,
    targets: Vec<TargetInfo>,
    platform: &'static str,
    version: &'static str,
    update: Option<updater::Available>,
}

#[tauri::command]
pub fn open_repository() -> Result<(), String> {
    crate::apps::open_repository()
}

#[tauri::command]
pub fn report_issue() -> Result<(), String> {
    crate::apps::open_url(&format!("{}/issues/new", crate::apps::REPOSITORY))
}

#[tauri::command]
pub fn diagnostics(controller: Ctl<'_>) -> String {
    controller.diagnostics()
}

#[tauri::command]
pub async fn open_discord(controller: Ctl<'_>) -> Result<(), String> {
    let port = controller.proxy_port().ok_or("not_connected")?;
    tokio::task::spawn_blocking(move || crate::apps::relaunch_discord(port))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(app).await
}

#[tauri::command]
pub fn init(language: String, app: AppHandle, controller: Ctl<'_>) -> Snapshot {
    controller.detect_language(&language);
    Snapshot {
        status: controller.status(),
        settings: controller.settings(),
        safety: controller.safety(),
        targets: catalog::TARGETS.iter().map(|t| TargetInfo { id: t.id, name: t.name }).collect(),
        platform: std::env::consts::OS,
        version: env!("CARGO_PKG_VERSION"),
        update: updater::available(&app),
    }
}

#[tauri::command]
pub fn connect(controller: Ctl<'_>) {
    let controller = controller.inner().clone();
    tauri::async_runtime::spawn(async move { controller.connect().await });
}

#[tauri::command]
pub fn disconnect(controller: Ctl<'_>) {
    let controller = controller.inner().clone();
    tauri::async_runtime::spawn(async move { controller.disconnect_by_user().await });
}

#[tauri::command]
pub async fn ping(controller: Ctl<'_>) -> Result<Option<u32>, String> {
    Ok(controller.ping().await)
}

#[tauri::command]
pub fn set_debug(enabled: bool, controller: Ctl<'_>) -> Settings {
    controller.set_debug(enabled)
}

#[tauri::command]
pub async fn run_diagnostics(controller: Ctl<'_>) -> Result<crate::diag::Report, String> {
    Ok(controller.run_diagnostics().await)
}

#[tauri::command]
pub fn get_logs() -> Vec<String> {
    crate::log::recent()
}

#[tauri::command]
pub fn clear_logs() {
    crate::log::clear();
}

#[tauri::command]
pub fn save_report(text: String, app: AppHandle) -> Result<String, String> {
    use tauri::Manager;
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().desktop_dir())
        .or_else(|_| app.path().home_dir())
        .map_err(|e| e.to_string())?;
    let stamp: String = crate::log::timestamp().chars().filter(|c| c.is_ascii_digit()).collect();
    let path = dir.join(format!("FreeDPI-report-{stamp}.txt"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn set_after_vpn(enabled: bool, controller: Ctl<'_>) -> Settings {
    controller.set_after_vpn(enabled)
}

#[tauri::command]
pub fn set_notifications(enabled: bool, controller: Ctl<'_>) -> Settings {
    controller.set_notifications(enabled)
}

#[tauri::command]
pub fn save_preferences(preferences: Preferences, controller: Ctl<'_>) -> Settings {
    controller.save_preferences(preferences)
}

#[tauri::command]
pub fn set_language(language: String, controller: Ctl<'_>) -> Settings {
    controller.set_language(&language)
}

#[tauri::command]
pub async fn set_autostart(enabled: bool, controller: Ctl<'_>) -> Result<Settings, String> {
    controller.set_autostart(enabled).await
}

#[tauri::command]
pub async fn quit(app: AppHandle, controller: Ctl<'_>) -> Result<(), String> {
    controller.disconnect().await;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn test_all(controller: Ctl<'_>) -> Result<Vec<crate::controller::Trial>, String> {
    controller.test_all().await
}

#[tauri::command]
pub async fn check_safety(controller: Ctl<'_>) -> Result<Safety, String> {
    Ok(controller.check_safety().await)
}

#[tauri::command]
pub fn open_safety_help() -> Result<(), String> {
    crate::apps::open_url("https://www.guvenlinet.org.tr/basvuru")
}
