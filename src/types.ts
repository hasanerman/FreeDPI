export type Phase = "off" | "connecting" | "on" | "stopping" | "error";

export type Region = "auto" | "turkey" | "russia" | "iran" | "pakistan" | "egypt" | "vietnam" | "other";

export type WindowsDns = "yandex" | "cloudflare" | "quad9" | "adguard" | "system";

export type Language = "en" | "tr" | "ru";

export interface Status {
  phase: Phase;
  step: number;
  total: number;
  profile: string | null;
  error: string | null;
  since?: number | null;
  port?: number | null;
  manualProxy?: boolean;
  skipped?: string[];
  dnsFallback?: string | null;
}

export type SafetyProfile = "off" | "family" | "games" | "child" | "unknown";

export interface Safety {
  profile: SafetyProfile | null;
  udpCut: boolean | null;
}

export interface Settings {
  region: Region;
  targets: string[];
  custom: string[];
  selective: boolean;
  customDoh: string;
  windowsDns: WindowsDns;
  customProfile: string;
  excluded: string[];
  autostart: boolean;
  language: string;
  profile: string | null;
  engineActive: boolean;
  notifications: boolean;
  afterVpn: boolean;
  debug: boolean;
}

export type DiagLevel = "ok" | "info" | "warn" | "fail";

export interface DiagItem {
  level: DiagLevel;
  text: string;
  hint: string | null;
}

export interface DiagSection {
  id: string;
  items: DiagItem[];
}

export interface DiagReport {
  sections: DiagSection[];
  text: string;
}

export interface Preferences {
  region: Region;
  targets: string[];
  custom: string[];
  selective: boolean;
  customDoh: string;
  windowsDns: WindowsDns;
  customProfile: string;
  excluded: string[];
}

export interface Trial {
  number: number;
  custom: boolean;
  ok: boolean;
  ms: number | null;
}

export interface TrialProgress {
  step: number;
  total: number;
}

export interface TargetInfo {
  id: string;
  name: string;
}

export interface Snapshot {
  status: Status;
  settings: Settings;
  safety: Safety;
  targets: TargetInfo[];
  platform: string;
  version: string;
  update: UpdateInfo | null;
}

export interface UpdateInfo {
  version: string;
  notes?: string | null;
}

export interface Backend {
  init(language: string): Promise<Snapshot>;
  connect(): Promise<void>;
  disconnect(): Promise<void>;
  savePreferences(preferences: Preferences): Promise<Settings>;
  setLanguage(language: Language): Promise<Settings>;
  setAutostart(enabled: boolean): Promise<Settings>;
  setNotifications(enabled: boolean): Promise<Settings>;
  setAfterVpn(enabled: boolean): Promise<Settings>;
  setDebug(enabled: boolean): Promise<Settings>;
  ping(): Promise<number | null>;
  runDiagnostics(): Promise<DiagReport>;
  testAll(): Promise<Trial[]>;
  checkSafety(): Promise<Safety>;
  openSafetyHelp(): Promise<void>;
  onSafety(handler: (safety: Safety) => void): void;
  onTrial(handler: (progress: TrialProgress) => void): void;
  getLogs(): Promise<string[]>;
  clearLogs(): Promise<void>;
  saveReport(text: string): Promise<string>;
  onLog(handler: (line: string) => void): void;
  quit(): Promise<void>;
  hide(): Promise<void>;
  onStatus(handler: (status: Status) => void): void;
  onSettings(handler: (settings: Settings) => void): void;
  installUpdate(): Promise<void>;
  openDiscord(): Promise<void>;
  openRepository(): Promise<void>;
  reportIssue(): Promise<void>;
  diagnostics(): Promise<string>;
  onUpdate(handler: (update: UpdateInfo) => void): void;
  onUpdateProgress(handler: (percent: number) => void): void;
}
