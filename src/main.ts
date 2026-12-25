import { createBackend } from "./api";
import { format, languages, resolveLanguage, strings } from "./i18n";
import type { Backend, DiagReport, Language, Preferences, Region, Safety, Settings, Snapshot, Status, Trial, TrialProgress, UpdateInfo, WindowsDns } from "./types";

const REGIONS: Region[] = ["auto", "turkey", "russia", "iran", "pakistan", "egypt", "vietnam", "other"];
const WINDOWS_DNS: WindowsDns[] = ["yandex", "cloudflare", "quad9", "adguard", "system"];
const THEMES = ["system", "light", "dark"] as const;
type Theme = (typeof THEMES)[number];
const THEME_KEY = "freedpi-theme";
const SAFETY_KEY = "freedpi-safety-hidden";
const STAR_KEY = "freedpi-star";
const STAR_AFTER = 3;
const STAR_LATER_DAYS = 7;
const CHECK_ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>';
const REMOVE_ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17" /></svg>';
const DOMAIN = /^(?!-)[a-z0-9-]{1,63}(?<!-)(\.(?!-)[a-z0-9-]{1,63}(?<!-))+$/;

const byId = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

const ui = {
  app: byId("app"),
  power: byId<HTMLButtonElement>("btn-power"),
  title: byId("status-title"),
  detail: byId("status-detail"),
  profile: byId("status-profile"),
  proxy: byId("status-proxy"),
  notes: byId("status-notes"),
  toast: byId("toast"),
  safety: byId("safety"),
  safetyTitle: byId("safety-title"),
  safetyText: byId("safety-text"),
  safetyHelp: byId<HTMLButtonElement>("btn-safety-help"),
  safetyCheck: byId<HTMLButtonElement>("btn-safety-check"),
  safetyHide: byId<HTMLButtonElement>("btn-safety-hide"),
  discord: byId<HTMLButtonElement>("btn-discord"),
  autostartLabel: byId("lbl-autostart"),
  autostart: byId<HTMLInputElement>("chk-autostart"),
  openSettings: byId<HTMLButtonElement>("btn-settings"),
  hide: byId<HTMLButtonElement>("btn-hide"),
  back: byId<HTMLButtonElement>("btn-back"),
  sheet: byId("sheet"),
  settingsTitle: byId("lbl-settings"),
  pending: byId("lbl-pending"),
  regionTitle: byId("lbl-region"),
  regionHint: byId("lbl-region-hint"),
  region: byId("region"),
  languageTitle: byId("lbl-language"),
  language: byId("language"),
  source: byId<HTMLButtonElement>("btn-source"),
  sitesTitle: byId("lbl-sites"),
  sitesHint: byId("lbl-sites-hint"),
  siteTiles: byId("site-tiles"),
  advancedTitle: byId("lbl-advanced"),
  valRegion: byId("val-region"),
  valLanguage: byId("val-language"),
  valAdvanced: byId("val-advanced"),
  languageHint: byId("lbl-language-hint"),
  selective: byId<HTMLInputElement>("chk-selective"),
  selectiveLabel: byId("lbl-selective"),
  selectiveHint: byId("lbl-selective-hint"),
  addForm: byId<HTMLFormElement>("add-form"),
  addInput: byId<HTMLInputElement>("add-input"),
  addButton: byId<HTMLButtonElement>("btn-add"),
  winDnsBox: byId("win-dns-box"),
  winDnsTitle: byId("lbl-win-dns"),
  winDnsHint: byId("lbl-win-dns-hint"),
  winDns: byId("win-dns"),
  dohBox: byId("doh-box"),
  dohTitle: byId("lbl-doh"),
  dohHint: byId("lbl-doh-hint"),
  dohForm: byId<HTMLFormElement>("doh-form"),
  dohInput: byId<HTMLInputElement>("doh-input"),
  dohButton: byId<HTMLButtonElement>("btn-doh"),
  version: byId("version"),
  quit: byId<HTMLButtonElement>("btn-quit"),
  update: byId("update"),
  updateText: byId("update-text"),
  updateButton: byId<HTMLButtonElement>("btn-update"),
  updateNotes: byId("update-notes"),
  helpTitle: byId("lbl-help"),
  helpHint: byId("lbl-help-hint"),
  limits: byId("lbl-limits"),
  star: byId("star"),
  starTitle: byId("star-title"),
  starText: byId("star-text"),
  starGo: byId<HTMLButtonElement>("btn-star"),
  starLater: byId<HTMLButtonElement>("btn-star-later"),
  starNever: byId<HTMLButtonElement>("btn-star-never"),
  diagnostics: byId<HTMLButtonElement>("btn-diagnostics"),
  report: byId<HTMLButtonElement>("btn-report"),
  themeTitle: byId("lbl-theme"),
  themeHint: byId("lbl-theme-hint"),
  theme: byId("theme"),
  valTheme: byId("val-theme"),
  notificationsTitle: byId("lbl-notifications"),
  notificationsValue: byId("val-notifications"),
  notificationsLabel: byId("lbl-notify-toggle"),
  notificationsHint: byId("lbl-notifications-hint"),
  notifications: byId<HTMLInputElement>("chk-notifications"),
  vpnTitle: byId("lbl-vpn"),
  vpnValue: byId("val-vpn"),
  vpnLabel: byId("lbl-vpn-toggle"),
  vpnHint: byId("lbl-vpn-hint"),
  vpn: byId<HTMLInputElement>("chk-vpn"),
  logview: byId("logview"),
  debugTitle: byId("lbl-debug"),
  debugValue: byId("val-debug"),
  debugLabel: byId("lbl-debug-toggle"),
  debugHint: byId("lbl-debug-hint"),
  debug: byId<HTMLInputElement>("chk-debug"),
  runDiag: byId<HTMLButtonElement>("btn-run-diag"),
  testAll: byId<HTMLButtonElement>("btn-test-all"),
  trials: byId("trials"),
  profileTitle: byId("lbl-profile"),
  profileHint: byId("lbl-profile-hint"),
  profileForm: byId<HTMLFormElement>("profile-form"),
  profileInput: byId<HTMLInputElement>("profile-input"),
  profileButton: byId<HTMLButtonElement>("btn-profile"),
  excludedBox: byId("excluded-box"),
  excludedTitle: byId("lbl-excluded"),
  excludedHint: byId("lbl-excluded-hint"),
  excludedTiles: byId("excluded-tiles"),
  excludedForm: byId<HTMLFormElement>("excluded-form"),
  excludedInput: byId<HTMLInputElement>("excluded-input"),
  excludedButton: byId<HTMLButtonElement>("btn-excluded"),
  copyReport: byId<HTMLButtonElement>("btn-copy-report"),
  saveReport: byId<HTMLButtonElement>("btn-save-report"),
  clearLogs: byId<HTMLButtonElement>("btn-clear-logs"),
  reportView: byId("report"),
};

const LOG_LIMIT = 200;
const PING_EVERY = 5000;
let pingMs: number | null = null;
let pinging = false;

async function measurePing() {
  if (status.phase !== "on") {
    pingMs = null;
    return;
  }
  if (pinging || document.hidden) return;
  pinging = true;
  try {
    pingMs = await backend.ping();
  } catch {
    pingMs = null;
  }
  pinging = false;
  renderProfile();
}
let logs: string[] = [];
let report: DiagReport | null = null;
let diagRunning = false;
let trials: Trial[] | null = null;
let trialProgress: TrialProgress | null = null;

function logClass(line: string): string {
  if (line.includes(" [E] ")) return "log-e";
  if (line.includes(" [W] ")) return "log-w";
  return "log-i";
}

function renderLogs() {
  const visible = settings.debug;
  ui.app.toggleAttribute("data-debug", visible);
  ui.logview.hidden = !visible;
  if (!visible) return;
  const stick = ui.logview.scrollTop + ui.logview.clientHeight >= ui.logview.scrollHeight - 8;
  ui.logview.replaceChildren(
    ...logs.slice(-80).map((line) => {
      const row = document.createElement("div");
      row.className = `log-line ${logClass(line)}`;
      row.textContent = line.replace(/^\d{4}-\d{2}-\d{2} /, "").replace(/Z \[[IWE]\] /, " ");
      return row;
    }),
  );
  if (stick) ui.logview.scrollTop = ui.logview.scrollHeight;
}

function renderTrials() {
  const s = text();
  ui.testAll.textContent = trialProgress
    ? trialProgress.total > 0
      ? format(s.testRunning, { ...trialProgress })
      : s.detail.preparing
    : s.testAll;
  ui.testAll.title = trialProgress ? s.testStop : "";
  ui.trials.hidden = trials === null;
  if (!trials) return;
  const fastest = trials.filter((t) => t.ok).sort((a, b) => (a.ms ?? 0) - (b.ms ?? 0))[0];
  const rows = trials.map((trial) => {
    const row = document.createElement("div");
    row.className = `diag ${trial.ok ? (trial === fastest ? "ok" : "info") : "fail"}`;
    const dot = document.createElement("span");
    dot.className = "diag-dot";
    const body = document.createElement("div");
    const main = document.createElement("div");
    main.className = "diag-text";
    const name = trial.custom ? s.testCustom : s.testSetting.replace("{n}", String(trial.number));
    main.textContent = `${name}: ${trial.ok ? `${trial.ms} ms` : s.testFailed}`;
    body.append(main);
    if (trial === fastest) {
      const note = document.createElement("div");
      note.className = "diag-hint";
      note.textContent = settings.customProfile && !trial.custom ? s.testBestAfterCustom : s.testBest;
      body.append(note);
    }
    row.append(dot, body);
    return row;
  });
  if (!fastest) {
    const none = document.createElement("div");
    none.className = "diag fail";
    none.textContent = s.testNone;
    rows.unshift(none);
  }
  ui.trials.replaceChildren(...rows);
}

function renderExcluded() {
  const s = text();
  ui.excludedTiles.replaceChildren(
    ...settings.excluded.map((domain) => {
      const button = option(domain, true, "remove", () => void save({ excluded: settings.excluded.filter((d) => d !== domain) }));
      button.title = `${s.remove} ${domain}`;
      return button;
    }),
  );
}

function renderReport() {
  const s = text();
  renderTrials();
  ui.runDiag.textContent = diagRunning ? s.diagRunning : s.runDiagnostics;
  ui.runDiag.disabled = diagRunning;
  ui.copyReport.textContent = ui.copyReport.classList.contains("done") ? s.copied : s.copyReport;
  ui.saveReport.textContent = s.saveReport;
  ui.clearLogs.textContent = s.clearLogs;
  ui.copyReport.disabled = report === null;
  ui.saveReport.disabled = report === null;
  ui.reportView.hidden = report === null;
  if (!report) return;
  ui.reportView.replaceChildren(
    ...report.sections.flatMap((section) => {
      const title = document.createElement("h4");
      title.textContent = s.diagSections[section.id] ?? section.id;
      const rows = section.items.map((entry) => {
        const row = document.createElement("div");
        row.className = `diag ${entry.level}`;
        const dot = document.createElement("span");
        dot.className = "diag-dot";
        const body = document.createElement("div");
        const main = document.createElement("div");
        main.className = "diag-text";
        main.textContent = entry.text;
        body.append(main);
        const hint = entry.hint ? s.hints[entry.hint] : "";
        if (hint) {
          const note = document.createElement("div");
          note.className = "diag-hint";
          note.textContent = hint;
          body.append(note);
        }
        row.append(dot, body);
        return row;
      });
      return [title, ...rows];
    }),
  );
}

function storedTheme(): Theme {
  try {
    const value = localStorage.getItem(THEME_KEY);
    return THEMES.includes(value as Theme) ? (value as Theme) : "system";
  } catch {
    return "system";
  }
}

function applyTheme(theme: Theme) {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

let theme: Theme = storedTheme();
applyTheme(theme);

let backend: Backend;
let snapshot: Snapshot;
let status: Status;
let settings: Settings;
let safety: Safety = { profile: null, udpCut: null };
let safetyChecking = false;
let safetyHidden = localStorage.getItem(SAFETY_KEY) !== null;
let update: UpdateInfo | null = null;
let updating = false;
let updateFailed = false;
let updateProgress: number | null = null;
let flashMessage = "";
let flashTimer: number | undefined;

const language = (): Language => resolveLanguage(settings.language || navigator.language);
const text = () => strings(language());

function detailText(): string {
  const s = text();
  if (flashMessage) return flashMessage;
  switch (status.phase) {
    case "off":
      return s.detail.off;
    case "connecting":
      return status.total > 0 ? format(s.detail.trying, { step: status.step, total: status.total }) : s.detail.preparing;
    case "on":
      return s.detail.on;
    case "stopping":
      return s.detail.stopping;
    case "error": {
      const message = s.errors[status.error ?? "engine"] ?? s.errors.engine;
      return status.error === "no_profile" && snapshot.platform === "windows" ? `${message} ${s.kaspersky}` : message;
    }
  }
}

function elapsed(since: number): string {
  const total = Math.max(0, Math.floor((Date.now() - since) / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const sec = total % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`;
}

function renderProfile() {
  const s = text();
  if (status.phase !== "on") {
    ui.profile.textContent = "";
    return;
  }
  const parts: string[] = [];
  if (status.since) parts.push(format(s.connectedFor, { time: elapsed(status.since) }));
  if (status.step > 0) parts.push(format(s.profile, { step: status.step }));
  if (pingMs !== null) parts.push(format(s.ping, { ms: pingMs }));
  ui.profile.textContent = parts.join(" · ");
}

function renderStatus() {
  const s = text();
  if (ui.app.dataset.phase !== status.phase) {
    for (const element of [ui.title, ui.detail]) {
      element.classList.remove("rise");
      void element.offsetWidth;
      element.classList.add("rise");
    }
  }
  ui.app.dataset.phase = status.phase;
  ui.title.textContent = s.phase[status.phase];
  ui.detail.textContent = detailText();
  renderProfile();

  const action =
    status.phase === "on" ? s.action.disconnect : status.phase === "connecting" ? s.action.cancel : s.action.connect;
  ui.power.title = action;
  ui.power.setAttribute("aria-label", action);
  ui.power.disabled = status.phase === "stopping";
  ui.pending.hidden = !(status.phase === "on" || status.phase === "connecting");

  const proxied = snapshot.platform === "macos" || snapshot.platform === "linux";
  ui.discord.hidden = !(proxied && status.phase === "on" && settings.targets.includes("discord"));
  const showManualProxy = status.phase === "on" && !!status.port && !!status.manualProxy;
  const showProxy = showManualProxy || (snapshot.platform === "linux" && status.phase === "on" && !!status.port);
  ui.proxy.hidden = !showProxy;
  ui.proxy.classList.toggle("manual", showManualProxy);
  ui.proxy.textContent = showProxy
    ? format(showManualProxy ? s.manualProxyHint : s.proxyHint, { address: `127.0.0.1:${status.port}` })
    : "";
  const notes: string[] = [];
  if (status.phase === "on" && status.skipped?.length) notes.push(format(s.skippedSites, { sites: status.skipped.join(", ") }));
  if (status.phase === "on" && status.dnsFallback) {
    notes.push(format(s.dnsFallback, { dns: s.windowsDnsOptions[status.dnsFallback as WindowsDns] ?? status.dnsFallback }));
  }
  ui.notes.hidden = notes.length === 0;
  ui.notes.textContent = notes.join(" ");
  ui.discord.textContent = s.openDiscord;
  ui.power.setAttribute("aria-busy", String(status.phase === "connecting" || status.phase === "stopping"));
}

function option(label: string, selected: boolean, mark: "radio" | "check" | "remove", onClick: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `opt ${mark}`;
  button.classList.toggle("selected", selected);
  button.setAttribute("aria-pressed", String(selected));
  const indicator = document.createElement("span");
  indicator.className = "indicator";
  if (mark === "check") indicator.innerHTML = CHECK_ICON;
  if (mark === "remove") indicator.innerHTML = REMOVE_ICON;
  const text = document.createElement("span");
  text.className = "opt-label";
  text.textContent = label;
  if (mark === "remove") button.append(text, indicator);
  else button.append(indicator, text);
  button.addEventListener("click", onClick);
  return button;
}

function choices<T extends string>(
  container: HTMLElement,
  items: { id: T; label: string }[],
  active: T,
  select: (id: T) => void,
  collapse = true,
) {
  container.replaceChildren(
    ...items.map((item) =>
      option(item.label, item.id === active, "radio", () => {
        if (collapse) closeAccordions();
        if (item.id !== active) select(item.id);
      }),
    ),
  );
}

function closeAccordions() {
  document.querySelectorAll<HTMLDetailsElement>("details.acc").forEach((d) => (d.open = false));
}

function renderSites() {
  const s = text();
  const presets = snapshot.targets.map((target) => {
    const active = settings.targets.includes(target.id);
    return option(target.name, active, "check", () => {
      const targets = active ? settings.targets.filter((id) => id !== target.id) : [...settings.targets, target.id];
      void save({ targets });
    });
  });
  const custom = settings.custom.map((domain) => {
    const button = option(domain, true, "remove", () => void save({ custom: settings.custom.filter((d) => d !== domain) }));
    button.title = `${s.remove} ${domain}`;
    return button;
  });
  ui.siteTiles.replaceChildren(...presets, ...custom);
}

function renderSettings() {
  const s = text();
  document.documentElement.lang = language();
  ui.autostartLabel.textContent = s.autostart;
  ui.autostart.checked = settings.autostart;
  ui.openSettings.title = s.settings;
  ui.openSettings.setAttribute("aria-label", s.settings);
  ui.hide.title = s.hide;
  ui.hide.setAttribute("aria-label", s.hide);
  ui.back.title = s.back;
  ui.back.setAttribute("aria-label", s.back);
  ui.settingsTitle.textContent = s.settings;
  ui.pending.textContent = s.pending;
  ui.regionTitle.textContent = s.region;
  ui.regionHint.textContent = s.regionHint;
  ui.valRegion.textContent = s.regions[settings.region];
  choices(ui.region, REGIONS.map((id) => ({ id, label: s.regions[id] })), settings.region, (region) => void save({ region }));
  ui.debugTitle.textContent = s.debugTitle;
  ui.debugValue.textContent = settings.debug ? s.on : s.off;
  ui.debugLabel.textContent = s.debugToggle;
  ui.debugHint.textContent = s.debugHint;
  ui.debug.checked = settings.debug;
  renderReport();
  renderLogs();
  ui.vpnTitle.textContent = s.afterVpn;
  ui.vpnValue.textContent = settings.afterVpn ? s.on : s.off;
  ui.vpnLabel.textContent = s.afterVpnToggle;
  ui.vpnHint.textContent = s.afterVpnHint;
  ui.vpn.checked = settings.afterVpn;
  ui.notificationsTitle.textContent = s.notifications;
  ui.notificationsValue.textContent = settings.notifications ? s.on : s.off;
  ui.notificationsLabel.textContent = s.notificationsToggle;
  ui.notificationsHint.textContent = s.notificationsHint;
  ui.notifications.checked = settings.notifications;
  ui.themeTitle.textContent = s.theme;
  ui.themeHint.textContent = s.themeHint;
  ui.valTheme.textContent = s.themes[theme];
  choices(ui.theme, THEMES.map((id) => ({ id, label: s.themes[id] })), theme, (next) => {
    theme = next;
    try {
      localStorage.setItem(THEME_KEY, next);
    } catch {}
    applyTheme(next);
    renderSettings();
  });
  ui.languageTitle.textContent = s.language;
  ui.languageHint.textContent = s.languageHint;
  ui.valLanguage.textContent = languages.find((l) => l.id === language())?.label ?? "";
  choices(ui.language, languages, language(), (next) => void changeLanguage(next));
  const selectedSites = [
    ...snapshot.targets.filter((t) => settings.targets.includes(t.id)).map((t) => t.name),
    ...settings.custom,
  ];
  ui.valAdvanced.textContent = selectedSites.length > 2 ? `${selectedSites.slice(0, 2).join(", ")} +${selectedSites.length - 2}` : selectedSites.join(", ");
  ui.advancedTitle.textContent = s.advanced;
  ui.selectiveLabel.textContent = s.selective;
  ui.selectiveHint.textContent = s.selectiveHint;
  ui.selective.checked = settings.selective;
  ui.sitesTitle.textContent = s.sites;
  ui.sitesHint.textContent = s.sitesHint;
  renderSites();
  ui.addInput.placeholder = s.addPlaceholder;
  ui.addButton.title = s.addSite;
  ui.addButton.setAttribute("aria-label", s.addSite);
  const isWindows = snapshot.platform === "windows";
  ui.winDnsBox.hidden = !isWindows;
  ui.dohBox.hidden = isWindows;
  ui.winDnsTitle.textContent = s.windowsDns;
  ui.winDnsHint.textContent = s.windowsDnsHint;
  choices(
    ui.winDns,
    WINDOWS_DNS.map((id) => ({ id, label: s.windowsDnsOptions[id] })),
    settings.windowsDns || "yandex",
    (windowsDns) => void save({ windowsDns }),
    false,
  );
  ui.dohTitle.textContent = s.customDoh;
  ui.dohHint.textContent = s.customDohHint;
  ui.dohInput.placeholder = s.customDohPlaceholder;
  if (document.activeElement !== ui.dohInput) ui.dohInput.value = settings.customDoh ?? "";
  ui.dohButton.title = s.customDohSave;
  ui.dohButton.setAttribute("aria-label", s.customDohSave);
  ui.profileTitle.textContent = s.customProfile;
  ui.profileHint.textContent = isWindows ? s.customProfileHintWindows : s.customProfileHint;
  ui.profileInput.placeholder = isWindows ? "-5 --set-ttl 5" : "tlsrec=sni+1 split=2";
  if (document.activeElement !== ui.profileInput) ui.profileInput.value = settings.customProfile ?? "";
  ui.profileButton.title = s.customProfileSave;
  ui.profileButton.setAttribute("aria-label", s.customProfileSave);
  ui.excludedBox.hidden = isWindows;
  ui.excludedTitle.textContent = s.excluded;
  ui.excludedHint.textContent = s.excludedHint;
  ui.excludedInput.placeholder = s.excludedPlaceholder;
  ui.excludedButton.title = s.addSite;
  ui.excludedButton.setAttribute("aria-label", s.addSite);
  renderExcluded();
  ui.version.textContent = `FreeDPI ${snapshot.version}`;
  ui.source.title = s.source;
  ui.quit.textContent = s.quit;
  ui.helpTitle.textContent = s.help;
  ui.helpHint.textContent = s.helpHint;
  ui.limits.textContent = s.limits;
  if (!ui.diagnostics.classList.contains("done")) ui.diagnostics.textContent = s.copyDiagnostics;
  ui.report.textContent = s.reportIssue;
}

function renderUpdate() {
  const s = text();
  ui.update.hidden = update === null;
  if (!update) return;
  ui.updateText.textContent = updating
    ? updateProgress !== null
      ? format(s.updatingPercent, { percent: updateProgress })
      : s.updating
    : format(s.update, { version: update.version });
  ui.updateButton.textContent = updateFailed ? s.updateRetry : s.updateAction;
  ui.updateButton.hidden = updating;
  const notes = update.notes?.trim() ?? "";
  ui.updateNotes.textContent = notes;
  ui.updateNotes.hidden = notes === "" || updating;
}

function renderSafety() {
  const s = text();
  const profile = safety.profile;
  const on = profile === "family" || profile === "games" || profile === "child";
  ui.safety.hidden = !on || safetyHidden;
  ui.app.toggleAttribute("data-safety", !ui.safety.hidden);
  if (!on) return;
  ui.safetyTitle.textContent = s.safetyTitle;
  ui.safetyText.textContent = safety.udpCut ? s.safetyCut : profile === "family" ? s.safetyFamily : profile === "games" ? s.safetyGames : s.safetyChild;
  ui.safetyHelp.textContent = s.safetyHelp;
  ui.safetyCheck.textContent = safetyChecking ? s.diagRunning : s.safetyCheck;
  ui.safetyCheck.disabled = safetyChecking;
  ui.safetyHide.textContent = s.safetyHide;
}

function setSafety(next: Safety) {
  safety = next;
  if (safety.profile === "off" && safetyHidden) {
    safetyHidden = false;
    localStorage.removeItem(SAFETY_KEY);
  }
  renderSafety();
}

function render() {
  renderSafety();
  renderSettings();
  renderStatus();
  renderUpdate();
}

function flash(message: string) {
  flashMessage = message;
  window.clearTimeout(flashTimer);
  ui.toast.textContent = message;
  ui.toast.hidden = !ui.sheet.classList.contains("open");
  flashTimer = window.setTimeout(() => {
    flashMessage = "";
    ui.toast.hidden = true;
    renderStatus();
  }, 4000);
  renderStatus();
}

async function save(change: Partial<Preferences>) {
  const preferences: Preferences = {
    region: settings.region,
    targets: settings.targets,
    custom: settings.custom,
    selective: settings.selective,
    customDoh: settings.customDoh ?? "",
    windowsDns: settings.windowsDns ?? "yandex",
    customProfile: settings.customProfile ?? "",
    excluded: settings.excluded ?? [],
    ...change,
  };
  settings = await backend.savePreferences(preferences);
  render();
}

async function changeLanguage(next: Language) {
  settings = await backend.setLanguage(next);
  render();
}

async function installUpdate() {
  updating = true;
  updateFailed = false;
  updateProgress = null;
  renderUpdate();
  try {
    await backend.installUpdate();
  } catch {
    updating = false;
    updateFailed = true;
    updateProgress = null;
    renderUpdate();
    flash(text().updateError);
  }
}

function normalizeDomain(input: string): string | null {
  const host = input
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\//, "")
    .split(/[/?#:]/)[0]
    .replace(/\.$/, "");
  return DOMAIN.test(host) && host.length <= 253 ? host : null;
}

function normalizeDohUrl(input: string): string | null {
  const trimmed = input.trim();
  if (trimmed === "") return "";
  if (trimmed.length > 256 || /\s/.test(trimmed)) return null;
  try {
    const url = new URL(trimmed);
    return url.protocol === "https:" && url.hostname ? trimmed : null;
  } catch {
    return null;
  }
}

interface StarState {
  connects: number;
  state: "ask" | "never" | "done";
  next: number;
}

function starState(): StarState {
  try {
    const saved = JSON.parse(localStorage.getItem(STAR_KEY) ?? "") as Partial<StarState>;
    return { connects: saved.connects ?? 0, state: saved.state ?? "ask", next: saved.next ?? 0 };
  } catch {
    return { connects: 0, state: "ask", next: 0 };
  }
}

function saveStar(change: Partial<StarState>) {
  localStorage.setItem(STAR_KEY, JSON.stringify({ ...starState(), ...change }));
}

function showStar(open: boolean) {
  const s = text();
  ui.starTitle.textContent = s.starTitle;
  ui.starText.textContent = s.starText;
  ui.starGo.textContent = s.starGo;
  ui.starLater.textContent = s.starLater;
  ui.starNever.textContent = s.starNever;
  ui.star.hidden = !open;
  if (open) ui.starGo.focus();
}

function countConnect() {
  const star = starState();
  const connects = star.connects + 1;
  saveStar({ connects });
  if (star.state !== "ask" || connects < STAR_AFTER || Date.now() < star.next) return;
  window.setTimeout(() => {
    if (status.phase === "on" && !ui.sheet.classList.contains("open")) showStar(true);
  }, 1500);
}

function closeStar(state: StarState["state"] | "later") {
  if (state === "later") saveStar({ next: Date.now() + STAR_LATER_DAYS * 86_400_000 });
  else saveStar({ state });
  showStar(false);
}

function openSheet(open: boolean) {
  ui.sheet.classList.toggle("open", open);
  ui.sheet.setAttribute("aria-hidden", String(!open));
  ui.sheet.inert = !open;
  if (!open) {
    ui.addInput.classList.remove("invalid");
    ui.dohInput.classList.remove("invalid");
    ui.profileInput.classList.remove("invalid");
    ui.excludedInput.classList.remove("invalid");
  }
}

function bind() {
  ui.power.addEventListener("click", () => {
    if (status.phase === "off" || status.phase === "error") void backend.connect();
    else if (status.phase === "connecting" || status.phase === "on") void backend.disconnect();
  });

  ui.discord.addEventListener("click", async () => {
    ui.discord.disabled = true;
    try {
      await backend.openDiscord();
    } catch {
      flash(text().discordError);
    }
    ui.discord.disabled = false;
  });

  ui.autostart.addEventListener("change", async () => {
    const wanted = ui.autostart.checked;
    try {
      settings = await backend.setAutostart(wanted);
    } catch {
      flash(text().autostartError);
    }
    render();
  });

  ui.safetyHelp.addEventListener("click", () => void backend.openSafetyHelp());
  ui.safetyCheck.addEventListener("click", async () => {
    safetyChecking = true;
    renderSafety();
    try {
      const found = await backend.checkSafety();
      if (found.profile === "off") flash(text().safetyOff);
      else if (found.profile === "unknown") flash(status.phase === "on" ? text().safetyDisconnect : text().safetyUnknown);
      else flash(text().safetyStill);
    } catch {
      flash(text().safetyUnknown);
    }
    safetyChecking = false;
    renderSafety();
  });
  ui.safetyHide.addEventListener("click", () => {
    safetyHidden = true;
    localStorage.setItem(SAFETY_KEY, "1");
    renderSafety();
  });
  ui.source.addEventListener("click", () => void backend.openRepository());
  ui.starGo.addEventListener("click", () => {
    void backend.openRepository();
    closeStar("done");
  });
  ui.starLater.addEventListener("click", () => closeStar("later"));
  ui.starNever.addEventListener("click", () => closeStar("never"));
  ui.report.addEventListener("click", () => void backend.reportIssue());
  ui.diagnostics.addEventListener("click", async () => {
    const s = text();
    try {
      await navigator.clipboard.writeText(await backend.diagnostics());
      ui.diagnostics.textContent = s.copied;
      ui.diagnostics.classList.add("done");
    } catch {
      ui.diagnostics.textContent = s.copyFailed;
    }
    window.setTimeout(() => {
      ui.diagnostics.classList.remove("done");
      ui.diagnostics.textContent = text().copyDiagnostics;
    }, 2500);
  });
  ui.selective.addEventListener("change", () => void save({ selective: ui.selective.checked }));
  ui.debug.addEventListener("change", async () => {
    settings = await backend.setDebug(ui.debug.checked);
    if (settings.debug) logs = (await backend.getLogs()).slice(-LOG_LIMIT);
    render();
  });
  ui.testAll.addEventListener("click", async () => {
    if (trialProgress !== null) {
      void backend.disconnect();
      return;
    }
    if (status.phase !== "off" && status.phase !== "error") {
      flash(text().testBusy);
      return;
    }
    trialProgress = { step: 0, total: 0 };
    trials = null;
    renderTrials();
    try {
      trials = await backend.testAll();
    } catch (error) {
      const s = text();
      const code = error instanceof Error ? error.message : String(error);
      if (code !== "cancelled") flash(code === "busy" ? s.testBusy : (s.errors[code] ?? s.errors.engine));
    }
    trialProgress = null;
    renderTrials();
  });
  backend.onTrial((progress) => {
    if (trialProgress === null) return;
    trialProgress = progress;
    renderTrials();
  });
  ui.profileForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const wanted = ui.profileInput.value.trim().replace(/\s+/g, " ");
    await save({ customProfile: wanted });
    const accepted = !wanted || settings.customProfile === wanted;
    ui.profileInput.classList.toggle("invalid", !accepted);
    ui.profileInput.title = accepted ? "" : text().customProfileInvalid;
    if (!accepted) ui.profileInput.value = wanted;
    else ui.profileInput.blur();
  });
  ui.profileInput.addEventListener("input", () => ui.profileInput.classList.remove("invalid"));
  ui.excludedForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const domain = normalizeDomain(ui.excludedInput.value);
    if (!domain) {
      ui.excludedInput.classList.add("invalid");
      ui.excludedInput.title = text().invalidSite;
      return;
    }
    ui.excludedInput.classList.remove("invalid");
    ui.excludedInput.value = "";
    if (!settings.excluded.includes(domain)) void save({ excluded: [...settings.excluded, domain] });
  });
  ui.excludedInput.addEventListener("input", () => ui.excludedInput.classList.remove("invalid"));
  ui.runDiag.addEventListener("click", async () => {
    diagRunning = true;
    renderReport();
    try {
      report = await backend.runDiagnostics();
    } catch {
      flash(text().diagError);
    }
    diagRunning = false;
    renderReport();
  });
  ui.copyReport.addEventListener("click", async () => {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report.text);
      ui.copyReport.classList.add("done");
      renderReport();
      window.setTimeout(() => {
        ui.copyReport.classList.remove("done");
        renderReport();
      }, 2000);
    } catch {
      flash(text().copyFailed);
    }
  });
  ui.saveReport.addEventListener("click", async () => {
    if (!report) return;
    try {
      const path = await backend.saveReport(report.text);
      flash(format(text().savedTo, { path }));
    } catch {
      flash(text().saveFailed);
    }
  });
  ui.clearLogs.addEventListener("click", async () => {
    await backend.clearLogs();
    logs = [];
    renderLogs();
  });
  ui.vpn.addEventListener("change", async () => {
    settings = await backend.setAfterVpn(ui.vpn.checked);
    render();
  });
  ui.notifications.addEventListener("change", async () => {
    settings = await backend.setNotifications(ui.notifications.checked);
    render();
  });

  ui.openSettings.addEventListener("click", () => openSheet(true));
  document.querySelectorAll<HTMLDetailsElement>("details.acc").forEach((details) =>
    details.addEventListener("toggle", () => {
      if (!details.open) return;
      document.querySelectorAll<HTMLDetailsElement>("details.acc").forEach((other) => {
        if (other !== details) other.open = false;
      });
    }),
  );
  ui.back.addEventListener("click", () => openSheet(false));
  ui.hide.addEventListener("click", () => void backend.hide());
  ui.quit.addEventListener("click", () => void backend.quit());
  ui.updateButton.addEventListener("click", () => void installUpdate());

  ui.addForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const domain = normalizeDomain(ui.addInput.value);
    if (!domain) {
      ui.addInput.classList.add("invalid");
      ui.addInput.title = text().invalidSite;
      return;
    }
    ui.addInput.classList.remove("invalid");
    ui.addInput.value = "";
    if (!settings.custom.includes(domain)) void save({ custom: [...settings.custom, domain] });
  });
  ui.addInput.addEventListener("input", () => ui.addInput.classList.remove("invalid"));
  ui.dohForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const url = normalizeDohUrl(ui.dohInput.value);
    if (url === null) {
      ui.dohInput.classList.add("invalid");
      ui.dohInput.title = text().customDohInvalid;
      return;
    }
    ui.dohInput.classList.remove("invalid");
    ui.dohInput.blur();
    void save({ customDoh: url });
  });
  ui.dohInput.addEventListener("input", () => ui.dohInput.classList.remove("invalid"));

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      if (!ui.star.hidden) closeStar("later");
      else openSheet(false);
    }
  });
  document.addEventListener("contextmenu", (event) => {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  });
}

async function boot() {
  backend = await createBackend();
  snapshot = await backend.init(navigator.language);
  status = snapshot.status;
  settings = snapshot.settings;
  update = snapshot.update;
  safety = snapshot.safety;
  document.documentElement.dataset.platform = snapshot.platform;

  backend.onStatus((next) => {
    if (next.phase !== "on") pingMs = null;
    else if (status.phase !== "on") {
      window.setTimeout(() => void measurePing(), 500);
      countConnect();
    }
    status = next;
    renderStatus();
  });
  backend.onSafety(setSafety);
  backend.onSettings((next) => {
    settings = next;
    render();
  });
  backend.onLog((line) => {
    logs.push(line);
    if (logs.length > LOG_LIMIT) logs = logs.slice(-LOG_LIMIT);
    if (settings.debug) renderLogs();
  });
  if (settings.debug) logs = (await backend.getLogs()).slice(-LOG_LIMIT);
  backend.onUpdate((next) => {
    update = next;
    updateFailed = false;
    updateProgress = null;
    renderUpdate();
  });
  backend.onUpdateProgress((percent) => {
    updateProgress = percent;
    if (updating) renderUpdate();
  });

  bind();
  window.setInterval(() => {
    if (status.phase === "on") renderProfile();
  }, 1000);
  window.setInterval(() => void measurePing(), PING_EVERY);
  void measurePing();
  const devParams = new URLSearchParams(location.search);
  openSheet(import.meta.env.DEV && devParams.has("settings"));
  if (import.meta.env.DEV && devParams.has("shot")) document.body.style.width = "380px";
  const devOpen = import.meta.env.DEV ? devParams.get("open") : null;
  if (devOpen) (document.getElementById(devOpen) as HTMLDetailsElement | null)?.setAttribute("open", "");
  render();
  document.body.classList.add("ready");
}

void boot();
