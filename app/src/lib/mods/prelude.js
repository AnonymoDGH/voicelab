// Runs inside a mod's Web Worker, before the mod's own script (which replaces the marker below).
// A worker has no DOM, no access to VoiceLab's window and no network (the app's CSP allows none),
// so a mod can only reach VoiceLab through `VoiceLab`, and the app checks every call against the
// permissions the user granted. Keep this file free of imports: it is inlined as text.
(() => {
  "use strict";
  const g = self;
  const send = g.postMessage.bind(g);

  // Take away what a worker would otherwise offer to talk to the outside (defence in depth).
  const blocked = ["fetch", "XMLHttpRequest", "WebSocket", "EventSource", "importScripts", "indexedDB", "caches", "BroadcastChannel", "SharedWorker", "Worker"];
  for (let o = g; o && o !== Object.prototype; o = Object.getPrototypeOf(o)) {
    for (const k of blocked) {
      if (Object.prototype.hasOwnProperty.call(o, k)) {
        try {
          Object.defineProperty(o, k, { value: undefined, configurable: false, writable: false });
        } catch {
          // already locked
        }
      }
    }
  }

  const text = (v) => {
    if (typeof v === "string") return v;
    if (v instanceof Error) return v.message;
    try {
      return JSON.stringify(v) ?? String(v);
    } catch {
      return String(v);
    }
  };
  const log = (level) => (...args) => send({ t: "log", level, text: args.map(text).join(" ").slice(0, 800) });
  g.console = Object.freeze({ log: log("log"), info: log("log"), debug: log("log"), warn: log("warn"), error: log("error") });

  const report = (e) => send({ t: "error", message: text(e && e.message ? e.message : e).slice(0, 400) });
  const safe = (fn, arg) => {
    try {
      const r = fn(arg);
      if (r && typeof r.catch === "function") r.catch(report);
    } catch (e) {
      report(e);
    }
  };
  g.addEventListener("unhandledrejection", (e) => {
    e.preventDefault();
    report(e.reason);
  });

  let seq = 0;
  const pending = new Map();
  const call = (method, ...args) =>
    new Promise((resolve, reject) => {
      const id = ++seq;
      pending.set(id, { resolve, reject });
      send({ t: "call", id, method, args });
    });

  const listeners = new Map(); // event name -> Set of callbacks
  const hotkeys = new Map(); // accelerator -> callback
  // Callbacks that were put into a UI tree, per slot: a new tree replaces the old callbacks.
  const slots = { panel: new Map(), deck: new Map() };
  let fnSeq = 0;

  const wire = (node, bag) => {
    if (Array.isArray(node)) return node.map((n) => wire(n, bag));
    if (node && typeof node === "object") {
      const out = {};
      for (const [k, v] of Object.entries(node)) {
        if (typeof v === "function") {
          const id = ++fnSeq;
          bag.set(id, v);
          out[k] = { __fn: id };
        } else {
          out[k] = wire(v, bag);
        }
      }
      return out;
    }
    return node;
  };
  const show = (slot) => (tree) => {
    const bag = new Map();
    const wired = wire(tree, bag);
    slots[slot] = bag;
    return call("ui." + slot, wired);
  };

  g.onmessage = (e) => {
    const m = e.data || {};
    switch (m.t) {
      case "result": {
        const p = pending.get(m.id);
        if (!p) return;
        pending.delete(m.id);
        if (m.ok) p.resolve(m.value);
        else p.reject(new Error(m.error));
        break;
      }
      case "event":
        for (const cb of [...(listeners.get(m.name) ?? [])]) safe(cb, m.data);
        break;
      case "fn": {
        const f = slots.panel.get(m.id) ?? slots.deck.get(m.id);
        if (f) safe(f, m.value);
        break;
      }
      case "hotkey": {
        const f = hotkeys.get(m.accel);
        if (f) safe(f);
        break;
      }
      case "ping":
        send({ t: "pong" });
        break;
    }
  };

  const node = (type, props) => ({ type, ...props });
  const ui = {
    panel: show("panel"),
    deck: show("deck"),
    text: (text, tone) => node("text", { text, tone }),
    heading: (text) => node("heading", { text }),
    button: (label, onClick, opts) => node("button", { label, onClick, ...opts }),
    toggle: (label, value, onChange) => node("toggle", { label, value, onChange }),
    slider: (label, value, onChange, opts) => node("slider", { label, value, onChange, ...opts }),
    select: (label, value, options, onChange) => node("select", { label, value, options, onChange }),
    input: (label, value, onChange, opts) => node("input", { label, value, onChange, ...opts }),
    meter: (value, opts) => node("meter", { value, ...opts }),
    row: (children) => node("row", { children }),
    column: (children) => node("column", { children }),
    card: (title, children) => node("card", { title, children }),
    divider: () => node("divider", {}),
  };

  const VoiceLab = {
    version: 1,
    log: (...a) => g.console.log(...a),
    notify: (message, opts) => call("notify", text(message), !!(opts && opts.bad)),
    app: { info: () => call("app.info") },
    /** Events: "voice" (voices), "status" and "power" (status). Returns a function that stops listening. */
    on(name, cb) {
      name = String(name);
      let set = listeners.get(name);
      if (!set) listeners.set(name, (set = new Set()));
      if (set.size === 0) call("subscribe", name).catch(report);
      set.add(cb);
      return () => {
        set.delete(cb);
        if (set.size === 0) call("unsubscribe", name).catch(() => {});
      };
    },
    storage: {
      get: (key) => call("storage.get", String(key)),
      set: (key, value) => call("storage.set", String(key), value),
      remove: (key) => call("storage.remove", String(key)),
    },
    voices: {
      list: () => call("voices.list"),
      current: () => call("voices.current"),
      select: (id) => call("voices.select", String(id)),
    },
    fx: {
      get: () => call("fx.get"),
      set: (patch) => call("fx.set", patch),
    },
    engine: {
      status: () => call("engine.status"),
      start: () => call("engine.start"),
      stop: () => call("engine.stop"),
      setEnabled: (v) => call("engine.flag", "enabled", !!v),
      setMuted: (v) => call("engine.flag", "muted", !!v),
      setMonitor: (v) => call("engine.flag", "monitor", !!v),
    },
    hotkeys: {
      /** Registers a global shortcut such as "CommandOrControl+Alt+R". Returns a function that removes it. */
      async register(accel, cb) {
        accel = String(accel);
        await call("hotkeys.register", accel);
        hotkeys.set(accel, cb);
        return () => {
          hotkeys.delete(accel);
          call("hotkeys.unregister", accel).catch(() => {});
        };
      },
    },
    theme: {
      list: () => call("theme.list"),
      set: (id) => call("theme.set", String(id)),
      /** Sets CSS variables such as {"--signal": "#ff4fa3"} until the mod stops. */
      vars: (vars) => call("theme.vars", vars),
      reset: () => call("theme.vars", null),
    },
    ui,
  };
  Object.freeze(VoiceLab.app);
  for (const k of ["storage", "voices", "fx", "engine", "hotkeys", "theme", "ui"]) Object.freeze(VoiceLab[k]);
  Object.defineProperty(g, "VoiceLab", { value: Object.freeze(VoiceLab), writable: false, configurable: false });

  (async () => {
    try {
      /*__MOD__*/
    } catch (e) {
      report(e);
    }
  })();
})();
