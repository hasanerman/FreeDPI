import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type { Backend, Safety, Settings, Status, TrialProgress, UpdateInfo } from "./types";

function tauriBackend(): Backend {
  return {
    init: (language) => invoke("init", { language }),
    connect: () => invoke("connect"),
    disconnect: () => invoke("disconnect"),
    savePreferences: (preferences) => invoke("save_preferences", { preferences }),
    setLanguage: (language) => invoke("set_language", { language }),
    setAutostart: (enabled) => invoke("set_autostart", { enabled }),
    setNotifications: (enabled) => invoke("set_notifications", { enabled }),
    setAfterVpn: (enabled) => invoke("set_after_vpn", { enabled }),
    setDebug: (enabled) => invoke("set_debug", { enabled }),
    ping: () => invoke("ping"),
    runDiagnostics: () => invoke("run_diagnostics"),
    testAll: () => invoke("test_all"),
    checkSafety: () => invoke("check_safety"),
    openSafetyHelp: () => invoke("open_safety_help"),
    onSafety: (handler) => {
      void listen<Safety>("safety", (event) => handler(event.payload));
    },
    onTrial: (handler) => {
      void listen<TrialProgress>("trial", (event) => handler(event.payload));
    },
    getLogs: () => invoke("get_logs"),
    clearLogs: () => invoke("clear_logs"),
    saveReport: (text) => invoke("save_report", { text }),
    onLog: (handler) => {
      void listen<string>("log", (event) => handler(event.payload));
    },
    quit: () => invoke("quit"),
    hide: () => getCurrentWindow().hide(),
    onStatus: (handler) => {
      void listen<Status>("status", (event) => handler(event.payload));
    },
    onSettings: (handler) => {
      void listen<Settings>("settings", (event) => handler(event.payload));
    },
    installUpdate: () => invoke("install_update"),
    openDiscord: () => invoke("open_discord"),
    openRepository: () => invoke("open_repository"),
    reportIssue: () => invoke("report_issue"),
    diagnostics: () => invoke("diagnostics"),
    onUpdate: (handler) => {
      void listen<UpdateInfo>("update", (event) => handler(event.payload));
    },
    onUpdateProgress: (handler) => {
      void listen<number>("update-progress", (event) => handler(event.payload));
    },
  };
}

export async function createBackend(): Promise<Backend> {
  if ("__TAURI_INTERNALS__" in window) {
    return tauriBackend();
  }
  if (import.meta.env.DEV || import.meta.env.MODE === "demo") {
    const { mockBackend } = await import("./dev/mock");
    return mockBackend();
  }
  throw new Error("FreeDPI must run inside the desktop app.");
}
