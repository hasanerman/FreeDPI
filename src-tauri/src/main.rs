#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod autostart;
mod browsers;
mod catalog;
mod commands;
mod controller;
mod diag;
mod engine;
mod i18n;
mod log;
mod network;
mod notify;
mod probe;
mod safenet;
mod settings;
mod system;
mod tray;
mod updater;

use std::sync::Arc;

use tauri::{Manager, RunEvent, WindowEvent};

use controller::Controller;

fn main() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    install_panic_cleanup();

    let args: Vec<String> = std::env::args().collect();
    let requested_site = catalog::site_argument(&args);
    let start_in_tray = requested_site.is_none() && args.iter().any(|arg| arg == autostart::TRAY_ARG);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            tray::show_window(app);
            if let (Some(site), Some(controller)) = (catalog::site_argument(&args), app.try_state::<Arc<Controller>>()) {
                let controller = controller.inner().clone();
                tauri::async_runtime::spawn(async move { controller.open_site(&site).await });
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .manage(updater::Pending::default())
        .setup(move |app| {
            if let Ok(dir) = app.path().app_log_dir() {
                log::init(dir, app.handle());
            }
            log::write(format!("FreeDPI {} started on {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS));
            updater::watch(app.handle().clone());
            let controller = Arc::new(Controller::new(app.handle())?);
            tray::create(app.handle(), &controller.settings())?;
            app.manage(controller.clone());
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            watch_signals(app.handle().clone(), controller.clone());
            network::watch(controller.clone());
            if let Some(site) = requested_site.clone() {
                tray::show_window(app.handle());
                tauri::async_runtime::spawn(async move { controller.open_site(&site).await });
            } else if start_in_tray {
                tauri::async_runtime::spawn(async move { controller.connect().await });
            } else {
                tray::show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::init,
            commands::connect,
            commands::disconnect,
            commands::save_preferences,
            commands::set_language,
            commands::set_autostart,
            commands::set_notifications,
            commands::set_after_vpn,
            commands::set_debug,
            commands::ping,
            commands::run_diagnostics,
            commands::get_logs,
            commands::clear_logs,
            commands::save_report,
            commands::quit,
            commands::install_update,
            commands::open_discord,
            commands::open_repository,
            commands::report_issue,
            commands::diagnostics,
            commands::test_all,
            commands::check_safety,
            commands::open_safety_help,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start FreeDPI");

    app.run(|app, event| match event {
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(controller) = app.try_state::<Arc<Controller>>() {
                tauri::async_runtime::block_on(controller.disconnect());
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => tray::show_window(app),
        _ => {}
    });
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn install_panic_cleanup() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        engine::Engine::cleanup_on_exit();
        previous(info);
    }));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
async fn next_signal(sig: &mut Option<tokio::signal::unix::Signal>) {
    match sig {
        Some(s) => {
            s.recv().await;
        }
        None => std::future::pending::<()>().await,
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn watch_signals(app: tauri::AppHandle, controller: Arc<Controller>) {
    tauri::async_runtime::spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate()).ok();
        let mut sigint = signal(SignalKind::interrupt()).ok();
        let mut sighup = signal(SignalKind::hangup()).ok();
        tokio::select! {
            _ = next_signal(&mut sigterm) => {}
            _ = next_signal(&mut sigint) => {}
            _ = next_signal(&mut sighup) => {}
        }
        controller.disconnect().await;
        let _ = tokio::task::spawn_blocking(engine::Engine::cleanup_on_exit).await;
        app.exit(0);
    });
}
