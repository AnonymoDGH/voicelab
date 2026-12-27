// Bridge to the Rust backend. Outside Tauri (plain browser) a mock backend is used so the UI
// can be previewed and tested without audio hardware or models.

export type Variant = "120ms" | "40ms" | "ultra";

export type Effect = "none" | "robot" | "radio" | "demon" | "chipmunk" | "echo" | "cave";

export interface Settings {
  input: string | null;
  output: string | null;
  monitor: string | null;
  monitor_enabled: boolean;
  variant: Variant;
  threads: number;
  voice: string | null;
  gate_db: number;
  input_gain: number;
  output_gain: number;
  hotkey: string;
  theme: string;
  /** Noise suppression on the microphone. */
  denoise: boolean;
  effect: Effect;
  /** Pitch shift in semitones. */
  pitch: number;
  /** Ctrl+Alt+1..9 pick a voice from any app. */
  voice_hotkeys: boolean;
  /** The automatic setup ran (or was skipped). */
  setup_done: boolean;
  /** Turn the engine on as soon as VoiceLab opens. */
  auto_start: boolean;
  /** Look for a newer VoiceLab when it opens. */
  check_updates: boolean;
  /** Ask before deleting a voice. */
  confirm_delete: boolean;
  /** Say it on screen when the voice changes. */
  voice_notices: boolean;
  /** Accent colour `#rrggbb`; empty keeps the theme's own. */
  accent: string;
  /** Interface zoom in percent (80 to 130). */
  ui_scale: number;
  reduce_motion: boolean;
  /** Pictures on the voice tiles. */
  show_portraits: boolean;
  tile_size: "small" | "medium" | "large";
  /** Global shortcuts ("" = none). */
  hotkey_mute: string;
  hotkey_monitor: string;
  /** Mods that are on, with the permissions granted to each. */
  mods_enabled: Record<string, string[]>;
}

// ---- Mods ----

export type Permission = "voices" | "effects" | "engine" | "status" | "hotkeys" | "ui" | "appearance";

export interface ModTheme {
  id: string;
  name: string;
  hint: string;
  /** Built-in theme that fills in what `vars` leaves out. */
  base: string;
  dark: boolean;
  vars: Record<string, string>;
}

/** A one-click voice + tone + effect, optionally with a global shortcut. */
export interface ModScene {
  id: string;
  name: string;
  voice: string | null;
  pitch: number | null;
  effect: Effect | null;
  denoise: boolean | null;
  hotkey: string | null;
}

export interface ModManifest {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  permissions: Permission[];
  style: string | null;
  script: string | null;
  themes: ModTheme[];
  scenes: ModScene[];
}

/** A mod folder: valid ones carry their manifest, broken ones the reason. */
export interface ModEntry {
  id: string;
  manifest: ModManifest | null;
  error: string | null;
}

/** The `.vlmod` file: one JSON document with the manifest and its text files. */
export interface ModBundle {
  vlmod: 1;
  manifest: ModManifest;
  files: Record<string, string>;
}

export interface HotkeyError {
  accel: string;
  error: string;
}

export interface Device {
  id: string;
  name: string;
  is_default: boolean;
  is_virtual_cable: boolean;
}

export interface VoiceInfo {
  id: string;
  name: string;
  description: string;
  source: string;
  license: string;
  builtin: boolean;
  /** 32 values in [0, 1] summarizing the speaker embedding (the voice's "fingerprint"). */
  print: number[];
  /** The voice's picture as a data: URL: the user's own, or the illustration of a built-in voice. */
  portrait: string | null;
  /** The picture is the user's own, so it can be removed. */
  custom_portrait: boolean;
}

export interface LiveInfo {
  input: string;
  output: string;
  monitor: string | null;
  output_is_virtual_cable: boolean;
  input_rate: number;
  output_rate: number;
  block_ms: number;
  latency_ms: number;
}

/** A newer release of VoiceLab. */
export interface UpdateInfo {
  version: string;
  /** The release page, with the changelog. */
  page_url: string;
  size: number;
}

export interface Overview {
  /** This VoiceLab's version. */
  version: string;
  models_ready: boolean;
  models_dir: string;
  model_source: string;
  voices: VoiceInfo[];
  inputs: Device[];
  outputs: Device[];
  virtual_cable: Device | null;
  vb_cable_url: string;
  settings: Settings;
  running: boolean;
  info: LiveInfo | null;
}

export interface Stats {
  input_peak: number;
  output_peak: number;
  process_ms: number;
  process_ms_peak: number;
  late_blocks: number;
  sleeping: boolean;
  extra_latency_ms: number;
  block_ms: number;
  load: number;
  output_buffer_ms: number;
  gate_open: boolean;
  /** Input has been exact digital silence for 3 s: wrong/muted mic or Windows privacy block. */
  input_silent: boolean;
  blocks: number;
  overruns: number;
  underruns: number;
  /** Glitches reported by Windows audio (not fatal). */
  xruns: number;
  errors: number;
}

export interface LiveStatus {
  running: boolean;
  enabled: boolean;
  muted: boolean;
  stats: Stats | null;
  error: string | null;
}

export interface DownloadProgress {
  done: number;
  total: number;
  file: string;
}

// ---- Automatic setup ----

export interface Hardware {
  cpu: string;
  physical_cores: number;
  logical_cores: number;
  ram_gb: number;
}

/** What the setup would use: the microphone, the virtual cable (if installed) and where you hear yourself. */
export interface DevicePlan {
  input: Device | null;
  virtual_cable: Device | null;
  monitor: Device | null;
}

export type Verdict = "comfortable" | "tight" | "too_slow";

/** One speed test of a mode on this CPU. `load` = slowest steps / time each step covers. */
export interface BenchStat {
  variant: Variant;
  threads: number;
  block_ms: number;
  p50_ms: number;
  p99_ms: number;
  max_ms: number;
  late_blocks: number;
  rtf: number;
  load: number;
  verdict: Verdict;
  latency_ms: number;
}

export interface BenchOutcome {
  results: BenchStat[];
  /** The best test of each mode that was run. */
  best: BenchStat[];
  /** The recommended mode when you want the most natural voice / the shortest delay. */
  realism: BenchStat | null;
  speed: BenchStat | null;
}

export interface SetupProgress {
  label: string;
  fraction: number;
}

/** Levels in dBFS over a few seconds of microphone. */
export interface MicLevel {
  floor_db: number;
  level_db: number;
  peak_db: number;
}

export type MicState = "silent" | "too_quiet" | "good" | "too_loud";

export interface MicSuggestion {
  state: MicState;
  noise_db: number;
  speech_db: number;
  peak_db: number;
  input_gain_db: number;
  gate_db: number;
  denoise: boolean;
}

export interface SetupReport {
  hardware: Hardware;
  results: BenchStat[];
  chosen: { variant: Variant; threads: number } | null;
  mic: MicSuggestion | null;
}

export interface Tip {
  level: "warn" | "info" | "ok";
  title: string;
  body: string;
}

export interface SetupProbe {
  hardware: Hardware;
  devices: DevicePlan;
  models_ready: boolean;
  report: SetupReport | null;
  tips: Tip[];
}

export interface Api {
  overview(): Promise<Overview>;
  liveStatus(): Promise<LiveStatus>;
  start(): Promise<LiveInfo>;
  stop(): Promise<void>;
  setVoice(id: string): Promise<void>;
  setFlags(flags: { enabled?: boolean; muted?: boolean; monitor?: boolean }): Promise<void>;
  updateSettings(settings: Settings): Promise<void>;
  cloneFromFile(path: string, name: string, description: string): Promise<VoiceInfo>;
  recordAndClone(seconds: number, name: string, description: string): Promise<VoiceInfo>;
  deleteVoice(id: string): Promise<void>;
  /** dataUrl: a small square image (see portrait.ts), saved as the voice's own picture. */
  setVoicePortrait(id: string, dataUrl: string): Promise<void>;
  clearVoicePortrait(id: string): Promise<void>;
  downloadModels(onProgress: (p: DownloadProgress) => void): Promise<void>;
  pickAudioFile(): Promise<string | null>;
  openUrl(url: string): Promise<void>;
  /** Hardware, the devices the setup would pick and the tips so far. */
  setupProbe(): Promise<SetupProbe>;
  /** Times each mode on this CPU (stops the engine). */
  setupBenchmark(onProgress: (p: SetupProgress) => void): Promise<BenchOutcome>;
  setupMeasureMic(input: string | null, seconds: number): Promise<MicLevel>;
  setupCalibrate(noise: MicLevel, speech: MicLevel): Promise<MicSuggestion>;
  /** Saves the settings the setup chose and what it found; returns the tips for them. */
  setupFinish(settings: Settings, report: SetupReport): Promise<Tip[]>;
  /** A newer release, or null (up to date, offline). */
  checkUpdate(): Promise<UpdateInfo | null>;
  /** Downloads the installer and hands over to it; VoiceLab closes and starts again updated. */
  installUpdate(onProgress: (p: DownloadProgress) => void): Promise<void>;
  // ---- Mods and extra settings ----
  modsList(): Promise<ModEntry[]>;
  modRead(id: string, file: string): Promise<string>;
  /** Installs (or replaces) a mod from its `.vlmod` JSON text. */
  modInstall(bundle: string): Promise<ModEntry>;
  /** A mod with all its files, as the editor opens it. */
  modBundle(id: string): Promise<ModBundle>;
  modImportFile(path: string): Promise<ModEntry>;
  modExportFile(id: string, path: string): Promise<void>;
  modDelete(id: string): Promise<void>;
  /** A mod's own saved data, as JSON text. */
  modStorageLoad(id: string): Promise<string>;
  modStorageSave(id: string, json: string): Promise<void>;
  /** All the global shortcuts mods want; returns the ones that could not be registered. */
  modSetHotkeys(shortcuts: string[]): Promise<HotkeyError[]>;
  pickFile(kind: "mod" | "settings"): Promise<string | null>;
  pickSavePath(kind: "mod" | "settings", name: string): Promise<string | null>;
  openFolder(kind: "data" | "voices" | "mods" | "models"): Promise<void>;
  settingsExport(path: string): Promise<void>;
  settingsImport(path: string): Promise<Settings>;
  settingsReset(): Promise<Settings>;
  /** Interface zoom in percent. */
  setZoom(percent: number): Promise<void>;
  onModHotkey(cb: (accel: string) => void): Promise<() => void>;
  /** A global shortcut changed mute or "Escucharme". */
  onFlagsChanged(cb: () => void): Promise<() => void>;
  onEnabledChanged(cb: (enabled: boolean) => void): Promise<() => void>;
  /** A global voice hotkey switched the voice. */
  onVoiceChanged(cb: (id: string) => void): Promise<() => void>;
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function tauriApi(): Promise<Api> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const dialog = await import("@tauri-apps/plugin-dialog");
  const opener = await import("@tauri-apps/plugin-opener");
  return {
    overview: () => invoke("overview"),
    liveStatus: () => invoke("live_status"),
    start: () => invoke("start_engine"),
    stop: () => invoke("stop_engine"),
    setVoice: (id) => invoke("set_voice", { id }),
    setFlags: (f) => invoke("set_flags", { enabled: f.enabled ?? null, muted: f.muted ?? null, monitor: f.monitor ?? null }),
    updateSettings: (settings) => invoke("update_settings", { settings }),
    cloneFromFile: (path, name, description) => invoke("clone_voice_file", { path, name, description }),
    recordAndClone: (seconds, name, description) => invoke("record_and_clone", { seconds, name, description }),
    deleteVoice: (id) => invoke("delete_voice", { id }),
    setVoicePortrait: (id, dataUrl) => invoke("set_voice_portrait", { id, dataUrl }),
    clearVoicePortrait: (id) => invoke("clear_voice_portrait", { id }),
    async downloadModels(onProgress) {
      const unlisten = await listen<DownloadProgress>("download-progress", (e) => onProgress(e.payload));
      try {
        await invoke("download_models");
      } finally {
        unlisten();
      }
    },
    async pickAudioFile() {
      const file = await dialog.open({
        multiple: false,
        filters: [{ name: "Audio", extensions: ["wav", "mp3", "flac", "ogg"] }],
      });
      return typeof file === "string" ? file : null;
    },
    openUrl: (url) => opener.openUrl(url),
    setupProbe: () => invoke("setup_probe"),
    async setupBenchmark(onProgress) {
      const unlisten = await listen<SetupProgress>("setup-progress", (e) => onProgress(e.payload));
      try {
        return await invoke("setup_benchmark");
      } finally {
        unlisten();
      }
    },
    setupMeasureMic: (input, seconds) => invoke("setup_measure_mic", { input, seconds }),
    setupCalibrate: (noise, speech) => invoke("setup_calibrate", { noise, speech }),
    setupFinish: (settings, report) => invoke("setup_finish", { settings, report }),
    checkUpdate: () => invoke("check_update"),
    async installUpdate(onProgress) {
      const unlisten = await listen<{ done: number; total: number }>("update-progress", (e) =>
        onProgress({ ...e.payload, file: "" }),
      );
      try {
        await invoke("install_update");
      } finally {
        unlisten();
      }
    },
    modsList: () => invoke("mods_list"),
    modRead: (id, file) => invoke("mod_read", { id, file }),
    modInstall: (bundle) => invoke("mod_install", { bundle }),
    modBundle: (id) => invoke("mod_bundle", { id }),
    modImportFile: (path) => invoke("mod_import_file", { path }),
    modExportFile: (id, path) => invoke("mod_export_file", { id, path }),
    modDelete: (id) => invoke("mod_delete", { id }),
    modStorageLoad: (id) => invoke("mod_storage_load", { id }),
    modStorageSave: (id, json) => invoke("mod_storage_save", { id, json }),
    modSetHotkeys: (shortcuts) => invoke("mod_set_hotkeys", { shortcuts }),
    async pickFile(kind) {
      const file = await dialog.open({
        multiple: false,
        filters: kind === "mod" ? [{ name: "Mod de VoiceLab", extensions: ["vlmod", "json"] }] : [{ name: "Ajustes", extensions: ["json"] }],
      });
      return typeof file === "string" ? file : null;
    },
    pickSavePath: (kind, name) =>
      dialog.save({
        defaultPath: name,
        filters: kind === "mod" ? [{ name: "Mod de VoiceLab", extensions: ["vlmod"] }] : [{ name: "Ajustes", extensions: ["json"] }],
      }),
    openFolder: (kind) => invoke("open_folder", { kind }),
    settingsExport: (path) => invoke("settings_export", { path }),
    settingsImport: (path) => invoke("settings_import", { path }),
    settingsReset: () => invoke("settings_reset"),
    async setZoom(percent) {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      await getCurrentWebview().setZoom(percent / 100);
    },
    onModHotkey: (cb) => listen<string>("mod-hotkey", (e) => cb(e.payload)),
    onFlagsChanged: (cb) => listen("flags-changed", () => cb()),
    onEnabledChanged: (cb) => listen<boolean>("enabled-changed", (e) => cb(e.payload)),
    onVoiceChanged: (cb) => listen<string>("voice-changed", (e) => cb(e.payload)),
  };
}

export const api: Promise<Api> = inTauri ? tauriApi() : import("./mock").then((m) => m.mockApi());
