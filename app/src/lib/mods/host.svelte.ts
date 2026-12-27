// Runs mods. A mod's script lives in a Web Worker made from a blob: no DOM, no network (the CSP
// allows none), no Tauri IPC. It talks to this host by messages, and every call is checked here
// against the permissions the user granted. A worker that stops answering is terminated.

import type { Api, Effect, LiveInfo, LiveStatus, ModBundle, ModEntry, ModManifest, ModScene, Permission, Settings, VoiceInfo } from "../api";
import { THEMES, type ThemeInfo, currentThemeId, modThemeId, setModThemes } from "../../theme";
import { EFFECTS } from "./meta";
import prelude from "./prelude.js?raw";
import { type Widget, sanitize } from "./widgets";

/** What the host needs from the app. */
export interface Bridge {
  api: Api;
  version(): string;
  settings(): Settings;
  voices(): VoiceInfo[];
  live(): LiveStatus | null;
  info(): LiveInfo | null;
  saveSettings(s: Settings): Promise<void>;
  selectVoice(id: string): Promise<void>;
  setFx(patch: Partial<Settings>): void;
  start(): Promise<void>;
  stop(): Promise<void>;
  setFlag(flags: { enabled?: boolean; muted?: boolean; monitor?: boolean }): Promise<void>;
  notify(text: string, bad?: boolean): void;
  setTheme(id: string): void;
}

export interface LogLine {
  at: number;
  level: "log" | "warn" | "error";
  text: string;
}

export interface Runtime {
  status: "running" | "error" | "stopped";
  error: string | null;
  logs: LogLine[];
  panel: Widget | null;
  deck: Widget | null;
}

export interface SceneItem {
  key: string;
  modId: string;
  modName: string;
  scene: ModScene;
}

type Switch = "on" | "off" | "needs";

interface Slot {
  worker: Worker;
  url: string;
  offset: number;
  subs: Set<string>;
  pingTimer: ReturnType<typeof setInterval>;
  awaiting: boolean;
  sentAt: number;
  storage: Record<string, unknown>;
  dirty: ReturnType<typeof setTimeout> | null;
  windowStart: number;
  calls: number;
  vars: Set<string>;
}

const EVENTS: Record<string, Permission> = { voice: "voices", status: "status", power: "status" };
const MAX_LOG = 200;
const MAX_CALLS_PER_SECOND = 300;
const ANSWER_WITHIN_MS = 6000;
const HOTKEY = /^[A-Za-z0-9+]{1,60}$/;
const VAR_NAME = /^--[A-Za-z0-9-]{1,38}$/;
const safeCss = (v: string) => v.length >= 1 && v.length <= 120 && !/[;{}<>\\"'@]/.test(v) && !/url\(|image\(|image-set\(|expression|import|src\(/i.test(v);
const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));
const dbOf = (peak: number) => (peak > 0 ? Math.max(-100, Math.round(20 * Math.log10(peak) * 10) / 10) : -100);

export class ModHost {
  entries = $state<ModEntry[]>([]);
  runtime = $state<Record<string, Runtime>>({});
  /** Themes of the mods that are running. */
  themes = $state<ThemeInfo[]>([]);
  scenes = $state<SceneItem[]>([]);
  loaded = $state(false);

  readonly #bridge: Bridge;
  readonly #slots = new Map<string, Slot>();
  readonly #active = new Map<string, { style: HTMLStyleElement | null }>();
  readonly #owners = new Map<string, { modId: string; scene: string | null }>();
  #queue: Promise<unknown> = Promise.resolve();
  #hotkeyQueue: Promise<unknown> = Promise.resolve();
  #lastVoice: string | null = null;
  #lastRunning = false;
  #lastStatus = 0;

  constructor(bridge: Bridge) {
    this.#bridge = bridge;
    this.#lastVoice = bridge.settings().voice;
  }

  // ---- What the UI asks ----

  manifest(id: string): ModManifest | null {
    return this.entries.find((e) => e.id === id)?.manifest ?? null;
  }

  /** "on": running with every permission it asks for; "needs": on, but it asks for more than it was granted. */
  state(id: string): Switch {
    const granted = this.#bridge.settings().mods_enabled[id];
    const m = this.manifest(id);
    if (!granted || !m) return "off";
    return m.permissions.every((p) => granted.includes(p)) ? "on" : "needs";
  }

  async load() {
    this.entries = await this.#bridge.api.modsList();
    await this.sync();
    this.loaded = true;
  }

  sync(): Promise<void> {
    const run = this.#queue.then(() => this.#sync());
    this.#queue = run.catch(() => {});
    return run;
  }

  async enable(id: string, granted: Permission[]) {
    const s = this.#bridge.settings();
    await this.#bridge.saveSettings({ ...s, mods_enabled: { ...s.mods_enabled, [id]: [...granted] } });
    await this.sync();
  }

  async disable(id: string) {
    const { [id]: _off, ...rest } = this.#bridge.settings().mods_enabled;
    await this.#bridge.saveSettings({ ...this.#bridge.settings(), mods_enabled: rest });
    await this.sync();
  }

  /** Installs or replaces a mod from `.vlmod` text. A running mod restarts with its new files. */
  async install(bundleText: string): Promise<ModEntry> {
    const entry = await this.#bridge.api.modInstall(bundleText);
    this.entries = await this.#bridge.api.modsList();
    this.#stopAndForget(entry.id);
    await this.sync();
    return entry;
  }

  async importFile(path: string): Promise<ModEntry> {
    const entry = await this.#bridge.api.modImportFile(path);
    this.entries = await this.#bridge.api.modsList();
    this.#stopAndForget(entry.id);
    await this.sync();
    return entry;
  }

  async remove(id: string) {
    this.#stopAndForget(id);
    await this.#bridge.api.modDelete(id);
    const { [id]: _gone, ...rest } = this.#bridge.settings().mods_enabled;
    await this.#bridge.saveSettings({ ...this.#bridge.settings(), mods_enabled: rest });
    this.entries = await this.#bridge.api.modsList();
    await this.sync();
  }

  async restart(id: string) {
    this.#stopAndForget(id);
    await this.sync();
  }

  /** The mod as one document, with all its files (for the editor and for export). */
  async bundle(id: string): Promise<ModBundle> {
    return this.#bridge.api.modBundle(id);
  }

  async exportTo(id: string, path: string) {
    await this.#bridge.api.modExportFile(id, path);
  }

  /** The user used a widget of a mod. */
  fire(id: string, fn: number | null, value?: unknown) {
    if (fn === null) return;
    this.#slots.get(id)?.worker.postMessage({ t: "fn", id: fn, value });
  }

  async runScene(item: SceneItem) {
    const s = item.scene;
    if (s.voice && this.#bridge.voices().some((v) => v.id === s.voice)) await this.#bridge.selectVoice(s.voice);
    const patch: Partial<Settings> = {};
    if (s.pitch !== null) patch.pitch = s.pitch;
    if (s.effect !== null) patch.effect = s.effect;
    if (s.denoise !== null) patch.denoise = s.denoise;
    if (Object.keys(patch).length) this.#bridge.setFx(patch);
    this.#bridge.notify(`Escena «${s.name}»`);
  }

  /** A global shortcut a mod registered was pressed. */
  hotkeyPressed(accel: string) {
    const owner = this.#owners.get(accel);
    if (!owner) return;
    if (owner.scene === null) {
      this.#slots.get(owner.modId)?.worker.postMessage({ t: "hotkey", accel });
    } else {
      const item = this.scenes.find((s) => s.modId === owner.modId && s.scene.id === owner.scene);
      if (item) void this.runScene(item).catch((e) => this.#bridge.notify(errText(e), true));
    }
  }

  /** Called on every status poll: lets mods that listen know about voice, power and levels. */
  tick() {
    if (this.#slots.size === 0) return;
    const settings = this.#bridge.settings();
    const live = this.#bridge.live();
    if (settings.voice !== this.#lastVoice) {
      this.#lastVoice = settings.voice;
      this.#emit("voice", this.#voiceDto(settings.voice));
    }
    const running = live?.running ?? false;
    if (running !== this.#lastRunning) {
      this.#lastRunning = running;
      this.#emit("power", { running });
    }
    const now = performance.now();
    if (now - this.#lastStatus >= 250) {
      this.#lastStatus = now;
      this.#emit("status", () => this.#status());
    }
  }

  // ---- Starting and stopping ----

  async #sync() {
    const want = new Set(this.entries.filter((e) => e.manifest && this.state(e.id) === "on").map((e) => e.id));
    for (const id of [...this.#active.keys()]) if (!want.has(id)) this.#stop(id);
    for (const e of this.entries) {
      if (e.manifest && want.has(e.id) && !this.#active.has(e.id)) await this.#start(e.manifest);
    }
    this.#publish();
  }

  async #start(m: ModManifest) {
    const rt: Runtime = { status: "running", error: null, logs: [], panel: null, deck: null };
    this.runtime[m.id] = rt;
    const active = { style: null as HTMLStyleElement | null };
    this.#active.set(m.id, active);
    try {
      if (m.style) {
        const style = document.createElement("style");
        style.dataset.mod = m.id;
        style.textContent = await this.#bridge.api.modRead(m.id, m.style);
        document.head.append(style);
        active.style = style;
      }
      for (const scene of m.scenes) {
        if (!scene.hotkey) continue;
        await this.#claim(m.id, scene.hotkey, scene.id).catch((e) => this.#log(m.id, "warn", errText(e)));
      }
      if (m.script) await this.#spawn(m, await this.#bridge.api.modRead(m.id, m.script));
    } catch (e) {
      this.#fail(m.id, errText(e));
    }
  }

  async #spawn(m: ModManifest, script: string) {
    let storage: Record<string, unknown> = {};
    try {
      const parsed = JSON.parse(await this.#bridge.api.modStorageLoad(m.id));
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) storage = parsed;
    } catch {
      // no saved data yet
    }
    const marker = "/*__MOD__*/";
    const at = prelude.indexOf(marker);
    const source = prelude.replace(marker, () => script);
    const offset = (prelude.slice(0, at).match(/\n/g) ?? []).length;
    const url = URL.createObjectURL(new Blob([source], { type: "text/javascript" }));
    const worker = new Worker(url);
    const slot: Slot = {
      worker,
      url,
      offset,
      subs: new Set(),
      awaiting: false,
      sentAt: 0,
      storage,
      dirty: null,
      windowStart: performance.now(),
      calls: 0,
      vars: new Set(),
      pingTimer: setInterval(() => {
        if (slot.awaiting) {
          if (performance.now() - slot.sentAt > ANSWER_WITHIN_MS) this.#fail(m.id, "El mod dejó de responder (¿un bucle sin fin?) y se detuvo.");
        } else {
          slot.awaiting = true;
          slot.sentAt = performance.now();
          worker.postMessage({ t: "ping" });
        }
      }, 2000),
    };
    worker.onmessage = (e) => this.#onMessage(m.id, e.data);
    worker.onerror = (e) => {
      e.preventDefault();
      const line = e.lineno ? ` (línea ${Math.max(1, e.lineno - offset)})` : "";
      this.#fail(m.id, `${e.message || "error en el script"}${line}`);
    };
    this.#slots.set(m.id, slot);
  }

  #stop(id: string) {
    const slot = this.#slots.get(id);
    if (slot) {
      clearInterval(slot.pingTimer);
      if (slot.dirty) {
        clearTimeout(slot.dirty);
        void this.#saveStorage(id, slot);
      }
      for (const v of slot.vars) document.documentElement.style.removeProperty(v);
      slot.worker.terminate();
      URL.revokeObjectURL(slot.url);
      this.#slots.delete(id);
    }
    this.#active.get(id)?.style?.remove();
    this.#active.delete(id);
    this.#release(id);
    if (this.runtime[id]) {
      this.runtime[id].status = "stopped";
      this.runtime[id].panel = null;
      this.runtime[id].deck = null;
    }
  }

  #stopAndForget(id: string) {
    this.#stop(id);
    delete this.runtime[id];
    this.#publish();
  }

  #fail(id: string, message: string) {
    const slot = this.#slots.get(id);
    if (slot) {
      clearInterval(slot.pingTimer);
      slot.worker.terminate();
      URL.revokeObjectURL(slot.url);
      this.#slots.delete(id);
    }
    this.#log(id, "error", message);
    const rt = this.runtime[id];
    if (rt) {
      rt.status = "error";
      rt.error = message;
    }
  }

  #publish() {
    const themes: ThemeInfo[] = [];
    const scenes: SceneItem[] = [];
    for (const e of this.entries) {
      const m = e.manifest;
      if (!m || !this.#active.has(m.id)) continue;
      for (const t of m.themes) {
        themes.push({ id: modThemeId(m.id, t.id), name: t.name, hint: t.hint || `Tema del mod «${m.name}»`, mod: { base: t.base, dark: t.dark, vars: t.vars } });
      }
      for (const scene of m.scenes) scenes.push({ key: `${m.id}:${scene.id}`, modId: m.id, modName: m.name, scene });
    }
    this.themes = themes;
    this.scenes = scenes;
    setModThemes(themes);
  }

  #log(id: string, level: LogLine["level"], text: string) {
    const rt = this.runtime[id];
    if (!rt) return;
    rt.logs.push({ at: Date.now(), level, text });
    if (rt.logs.length > MAX_LOG) rt.logs.splice(0, rt.logs.length - MAX_LOG);
  }

  // ---- Messages from the worker ----

  #onMessage(id: string, m: unknown) {
    const slot = this.#slots.get(id);
    if (!slot || !m || typeof m !== "object") return;
    const msg = m as { t?: unknown; level?: unknown; text?: unknown; message?: unknown; id?: unknown; method?: unknown; args?: unknown };
    switch (msg.t) {
      case "pong":
        slot.awaiting = false;
        break;
      case "log":
        this.#log(id, msg.level === "warn" || msg.level === "error" ? msg.level : "log", String(msg.text ?? "").slice(0, 800));
        break;
      case "error":
        this.#log(id, "error", String(msg.message ?? "").slice(0, 400));
        break;
      case "call":
        if (typeof msg.id === "number" && typeof msg.method === "string" && Array.isArray(msg.args)) void this.#call(id, slot, msg.id, msg.method, msg.args);
        break;
    }
  }

  async #call(id: string, slot: Slot, callId: number, method: string, args: unknown[]) {
    const reply = (ok: boolean, value: unknown) => {
      if (this.#slots.get(id) === slot) slot.worker.postMessage({ t: "result", id: callId, ok, value: ok ? (value ?? null) : undefined, error: ok ? undefined : value });
    };
    const now = performance.now();
    if (now - slot.windowStart > 1000) {
      slot.windowStart = now;
      slot.calls = 0;
    }
    if (++slot.calls > MAX_CALLS_PER_SECOND) return reply(false, "Demasiadas llamadas por segundo");
    try {
      reply(true, await this.#dispatch(id, slot, method, args));
    } catch (e) {
      reply(false, errText(e));
    }
  }

  async #dispatch(id: string, slot: Slot, method: string, args: unknown[]): Promise<unknown> {
    const m = this.manifest(id);
    if (!m) throw new Error("El mod ya no existe");
    const granted = this.#bridge.settings().mods_enabled[id] ?? [];
    const need = (p: Permission) => {
      if (!granted.includes(p) || !m.permissions.includes(p)) throw new Error(`Este mod no tiene el permiso «${p}»: añádelo en su mod.json`);
    };
    const b = this.#bridge;
    const [a0, a1] = args;
    switch (method) {
      case "notify":
        b.notify(`${m.name}: ${String(a0).slice(0, 200)}`, a1 === true);
        return null;
      case "app.info":
        return { version: b.version(), theme: currentThemeId(), mod: m.id };
      case "subscribe": {
        const name = String(a0);
        if (!(name in EVENTS)) throw new Error(`Evento desconocido: «${name}»`);
        need(EVENTS[name]);
        slot.subs.add(name);
        // The first state arrives right away, so a mod can draw before anything changes.
        setTimeout(() => {
          if (!slot.subs.has(name)) return;
          const data = name === "voice" ? this.#voiceDto(b.settings().voice) : name === "power" ? { running: b.live()?.running ?? false } : this.#status();
          slot.worker.postMessage({ t: "event", name, data });
        }, 0);
        return null;
      }
      case "unsubscribe":
        slot.subs.delete(String(a0));
        return null;
      case "storage.get":
        return slot.storage[String(a0)] ?? null;
      case "storage.set": {
        const next = { ...slot.storage, [String(a0).slice(0, 100)]: a1 ?? null };
        if (JSON.stringify(next).length > 200_000) throw new Error("El mod guarda demasiado (máx. ~200 KB)");
        slot.storage = next;
        this.#scheduleSave(id, slot);
        return null;
      }
      case "storage.remove": {
        const { [String(a0)]: _gone, ...rest } = slot.storage;
        slot.storage = rest;
        this.#scheduleSave(id, slot);
        return null;
      }
      case "voices.list":
        need("voices");
        return b.voices().map((v) => this.#voiceDto(v.id));
      case "voices.current":
        need("voices");
        return this.#voiceDto(b.settings().voice);
      case "voices.select": {
        need("voices");
        const target = String(a0);
        if (!b.voices().some((v) => v.id === target)) throw new Error(`No existe la voz «${target}»`);
        await b.selectVoice(target);
        return null;
      }
      case "fx.get": {
        need("effects");
        const s = b.settings();
        return { pitch: s.pitch, effect: s.effect, denoise: s.denoise };
      }
      case "fx.set": {
        need("effects");
        const p = (a0 ?? {}) as { pitch?: unknown; effect?: unknown; denoise?: unknown };
        const patch: Partial<Settings> = {};
        if (p.pitch !== undefined) {
          if (typeof p.pitch !== "number" || !Number.isFinite(p.pitch)) throw new Error("pitch debe ser un número");
          patch.pitch = Math.max(-12, Math.min(12, Math.round(p.pitch)));
        }
        if (p.effect !== undefined) {
          if (!EFFECTS.some((e) => e.id === p.effect)) throw new Error(`Efecto desconocido (usa ${EFFECTS.map((e) => e.id).join(", ")})`);
          patch.effect = p.effect as Effect;
        }
        if (p.denoise !== undefined) patch.denoise = p.denoise === true;
        b.setFx(patch);
        return null;
      }
      case "engine.status":
        need("status");
        return this.#status();
      case "engine.start":
        need("engine");
        await b.start();
        return null;
      case "engine.stop":
        need("engine");
        await b.stop();
        return null;
      case "engine.flag": {
        need("engine");
        const name = String(a0);
        if (name !== "enabled" && name !== "muted" && name !== "monitor") throw new Error("Interruptor desconocido");
        await b.setFlag({ [name]: a1 === true });
        return null;
      }
      case "hotkeys.register": {
        need("hotkeys");
        const accel = String(a0);
        if (!HOTKEY.test(accel)) throw new Error("Atajo no válido: usa algo como CommandOrControl+Alt+R");
        await this.#claim(id, accel, null);
        return null;
      }
      case "hotkeys.unregister": {
        need("hotkeys");
        const owner = this.#owners.get(String(a0));
        if (owner?.modId === id && owner.scene === null) {
          this.#owners.delete(String(a0));
          await this.#pushHotkeys();
        }
        return null;
      }
      case "theme.list":
        need("appearance");
        return [...THEMES, ...this.themes].map((t) => ({ id: t.id, name: t.name }));
      case "theme.set": {
        need("appearance");
        const target = String(a0);
        if (![...THEMES, ...this.themes].some((t) => t.id === target)) throw new Error(`No existe el tema «${target}»`);
        b.setTheme(target);
        return null;
      }
      case "theme.vars": {
        need("appearance");
        const root = document.documentElement.style;
        for (const v of slot.vars) root.removeProperty(v);
        slot.vars.clear();
        if (a0 && typeof a0 === "object") {
          const entries = Object.entries(a0 as Record<string, unknown>);
          if (entries.length > 40) throw new Error("Máximo 40 variables");
          for (const [k, v] of entries) {
            if (!VAR_NAME.test(k) || typeof v !== "string" || !safeCss(v)) throw new Error(`Variable no válida: «${k}»`);
            root.setProperty(k, v);
            slot.vars.add(k);
          }
        }
        return null;
      }
      case "ui.panel":
      case "ui.deck": {
        need("ui");
        const rt = this.runtime[id];
        const tree = a0 === null || a0 === undefined ? null : sanitize(a0);
        if (a0 && !tree) throw new Error("El panel no es un widget válido (usa VoiceLab.ui.card(...), VoiceLab.ui.column(...), …)");
        if (rt) rt[method === "ui.panel" ? "panel" : "deck"] = tree;
        return null;
      }
      default:
        throw new Error(`Función desconocida: ${method}`);
    }
  }

  // ---- Helpers ----

  #voiceDto(id: string | null) {
    const v = this.#bridge.voices().find((x) => x.id === id);
    return v ? { id: v.id, name: v.name, description: v.description, builtin: v.builtin } : null;
  }

  #status() {
    const live = this.#bridge.live();
    const st = live?.stats ?? null;
    return {
      running: live?.running ?? false,
      enabled: live?.enabled ?? true,
      muted: live?.muted ?? false,
      input_db: st ? dbOf(st.input_peak) : -100,
      output_db: st ? dbOf(st.output_peak) : -100,
      cpu: st ? Math.round(st.load * 100) : 0,
      latency_ms: Math.round((this.#bridge.info()?.latency_ms ?? 0) + (st?.extra_latency_ms ?? 0)),
      gate_open: st?.gate_open ?? false,
    };
  }

  /** Sends an event to the mods that listen. `data` may be a function, called only if someone listens. */
  #emit(name: string, data: unknown | (() => unknown)) {
    let value: unknown;
    let computed = false;
    for (const slot of this.#slots.values()) {
      if (!slot.subs.has(name)) continue;
      if (!computed) {
        value = typeof data === "function" ? (data as () => unknown)() : data;
        computed = true;
      }
      slot.worker.postMessage({ t: "event", name, data: value });
    }
  }

  #scheduleSave(id: string, slot: Slot) {
    if (slot.dirty) clearTimeout(slot.dirty);
    slot.dirty = setTimeout(() => {
      slot.dirty = null;
      void this.#saveStorage(id, slot);
    }, 400);
  }

  async #saveStorage(id: string, slot: Slot) {
    try {
      await this.#bridge.api.modStorageSave(id, JSON.stringify(slot.storage));
    } catch (e) {
      this.#log(id, "warn", `No se pudieron guardar los datos: ${errText(e)}`);
    }
  }

  // ---- Global shortcuts (shared by all mods) ----

  async #claim(modId: string, accel: string, scene: string | null) {
    const owner = this.#owners.get(accel);
    if (owner && (owner.modId !== modId || owner.scene !== scene)) {
      throw new Error(`«${accel}» ya lo usa el mod «${this.manifest(owner.modId)?.name ?? owner.modId}»`);
    }
    this.#owners.set(accel, { modId, scene });
    const errors = await this.#pushHotkeys();
    const bad = errors.find((e) => e.accel === accel);
    if (bad) {
      this.#owners.delete(accel);
      await this.#pushHotkeys();
      throw new Error(`No se pudo registrar «${accel}»: ${bad.error}`);
    }
  }

  #release(modId: string) {
    let any = false;
    for (const [accel, owner] of this.#owners) {
      if (owner.modId === modId) {
        this.#owners.delete(accel);
        any = true;
      }
    }
    if (any) void this.#pushHotkeys();
  }

  #pushHotkeys() {
    const run = this.#hotkeyQueue.then(() => this.#bridge.api.modSetHotkeys([...this.#owners.keys()]));
    this.#hotkeyQueue = run.catch(() => {});
    return run;
  }
}
