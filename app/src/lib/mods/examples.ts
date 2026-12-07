// Mods that come with the app: a gallery to install in one click, and a starting point to learn from.

import type { ModBundle, ModManifest } from "../api";

const base = (m: Partial<ModManifest> & Pick<ModManifest, "id" | "name" | "description">): ModManifest => ({
  version: "1.0.0",
  author: "VoiceLab",
  permissions: [],
  style: null,
  script: null,
  themes: [],
  scenes: [],
  ...m,
});

export interface Example {
  bundle: ModBundle;
  /** What kind of thing it is, for the card. */
  kind: string;
}

export const EXAMPLES: Example[] = [
  {
    kind: "Tema",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "tema-atardecer",
        name: "Atardecer",
        description: "Un tema cálido de morados y naranjas. Aparece en Ajustes → Apariencia.",
        themes: [
          {
            id: "atardecer",
            name: "Atardecer",
            hint: "Morado profundo y coral",
            base: "estudio",
            dark: true,
            vars: {
              "--bg": "#17101f",
              "--surface": "#201629",
              "--surface-2": "color-mix(in srgb, var(--surface) 90%, white)",
              "--surface-3": "color-mix(in srgb, var(--surface) 80%, white)",
              "--line": "color-mix(in srgb, var(--surface) 82%, white)",
              "--line-strong": "color-mix(in srgb, var(--surface) 62%, white)",
              "--text": "#f6e9ef",
              "--text-2": "#bda3b5",
              "--text-3": "#86708a",
              "--signal": "#ff7a59",
              "--signal-ink": "#2a0c05",
              "--signal-soft": "color-mix(in srgb, var(--signal) 14%, transparent)",
              "--signal-line": "color-mix(in srgb, var(--signal) 55%, transparent)",
              "--glow": "0 0 22px color-mix(in srgb, var(--signal) 38%, transparent)",
            },
          },
        ],
      }),
      files: {},
    },
  },
  {
    kind: "Estilo",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "esquinas-cuadradas",
        name: "Esquinas cuadradas",
        description: "Quita el redondeo de botones, tarjetas y campos para un aspecto más técnico.",
        style: "style.css",
      }),
      files: {
        "style.css": "/* Cambia los radios que usa toda la interfaz. */\n:root {\n  --r-sm: 2px;\n  --r: 2px;\n  --r-lg: 3px;\n}\n",
      },
    },
  },
  {
    kind: "Escenas",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "escenas-basicas",
        name: "Escenas básicas",
        description: "Cuatro combinaciones listas en la columna izquierda: un clic cambia efecto y tono. Edítalas en la pestaña Crear.",
        scenes: [
          { id: "limpia", name: "Voz limpia", voice: null, pitch: 0, effect: "none", denoise: true, hotkey: null },
          { id: "radio", name: "Radio vieja", voice: null, pitch: 0, effect: "radio", denoise: null, hotkey: null },
          { id: "monstruo", name: "Monstruo", voice: null, pitch: -4, effect: "demon", denoise: null, hotkey: null },
          { id: "cueva", name: "Eco de cueva", voice: null, pitch: 0, effect: "cave", denoise: null, hotkey: null },
        ],
      }),
      files: {},
    },
  },
  {
    kind: "Script",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "voz-aleatoria",
        name: "Voz aleatoria",
        description: "Pulsa Ctrl+Alt+R en cualquier app y suenas como una voz al azar.",
        permissions: ["voices", "hotkeys"],
        script: "main.js",
      }),
      files: {
        "main.js": `// Voz aleatoria: Ctrl+Alt+R cambia a una voz distinta, desde cualquier app.
const ATAJO = "CommandOrControl+Alt+R";

const quitar = await VoiceLab.hotkeys.register(ATAJO, async () => {
  const voces = await VoiceLab.voices.list();
  const actual = await VoiceLab.voices.current();
  const otras = voces.filter((v) => v.id !== actual?.id);
  const elegida = otras[Math.floor(Math.random() * otras.length)];
  await VoiceLab.voices.select(elegida.id);
  VoiceLab.notify("Ahora suenas como " + elegida.name);
});

VoiceLab.log("Listo: pulsa", ATAJO);
`,
      },
    },
  },
  {
    kind: "Panel",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "medidor-en-vivo",
        name: "Medidor en vivo",
        description: "Un panel con los niveles de entrada y salida, la CPU y la latencia, en grande.",
        permissions: ["status", "ui"],
        script: "main.js",
      }),
      files: {
        "main.js": `// Medidor en vivo: dibuja un panel (pestaña Mods) con lo que pasa en el motor.
const { ui } = VoiceLab;

// -60 dB (silencio) .. 0 dB (máximo) -> 0 .. 1
const nivel = (db) => Math.max(0, Math.min(1, (db + 60) / 60));
const tono = (db) => (db > -3 ? "bad" : db > -12 ? "warn" : "ok");

VoiceLab.on("status", (s) => {
  ui.panel(
    ui.card("Motor", [
      ui.text(s.running ? "En vivo" : "Apagado", s.running ? "ok" : "muted"),
      ui.meter(nivel(s.input_db), { label: "Entrada · " + s.input_db + " dB", tone: tono(s.input_db) }),
      ui.meter(nivel(s.output_db), { label: "Salida · " + s.output_db + " dB", tone: tono(s.output_db) }),
      ui.row([
        ui.text("CPU " + s.cpu + " %", s.cpu > 85 ? "bad" : s.cpu > 65 ? "warn" : "mono"),
        ui.text("Latencia " + s.latency_ms + " ms", "mono"),
        ui.text(s.muted ? "Silenciado" : s.gate_open ? "Hablando" : "Puerta cerrada", "muted"),
      ]),
    ]),
  );
});
`,
      },
    },
  },
  {
    kind: "Panel",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "cronometro-directo",
        name: "Cronómetro de directo",
        description: "Cuenta cuánto llevas en vivo y guarda el total de la sesión. Se ve en la columna izquierda.",
        permissions: ["status", "ui"],
        script: "main.js",
      }),
      files: {
        "main.js": `// Cronómetro de directo: usa temporizadores, eventos y el guardado propio del mod.
const { ui } = VoiceLab;
let desde = null;                                  // cuándo empezó este directo
let total = (await VoiceLab.storage.get("total")) ?? 0; // segundos acumulados de todos los directos

const hms = (s) => [s / 3600, (s / 60) % 60, s % 60].map((n) => String(Math.floor(n)).padStart(2, "0")).join(":");

function pintar() {
  const ahora = desde ? Math.floor((Date.now() - desde) / 1000) : 0;
  ui.deck(
    ui.card("Directo", [
      ui.text(desde ? hms(ahora) : "—", "mono"),
      ui.text("Total acumulado: " + hms(total + ahora), "muted"),
      ui.button("Poner el total a cero", async () => {
        total = 0;
        await VoiceLab.storage.set("total", 0);
        pintar();
      }),
    ]),
  );
}

VoiceLab.on("power", async ({ running }) => {
  if (running && !desde) desde = Date.now();
  if (!running && desde) {
    total += Math.floor((Date.now() - desde) / 1000);
    desde = null;
    await VoiceLab.storage.set("total", total);
  }
  pintar();
});

setInterval(pintar, 1000);
pintar();
`,
      },
    },
  },
  {
    kind: "Panel",
    bundle: {
      vlmod: 1,
      manifest: base({
        id: "boton-panico",
        name: "Botón de pánico",
        description: "Un botón grande en la columna izquierda que te silencia al instante, y otro para volver.",
        permissions: ["engine", "ui", "status"],
        script: "main.js",
      }),
      files: {
        "main.js": `// Botón de pánico: un interruptor de silencio siempre a mano.
const { ui } = VoiceLab;
let silenciado = false;

const pintar = () =>
  ui.deck(
    ui.card("Pánico", [
      ui.button(silenciado ? "Quitar el silencio" : "Silenciarme ya", () => VoiceLab.engine.setMuted(!silenciado), { primary: !silenciado }),
    ]),
  );

VoiceLab.on("status", (s) => {
  if (s.muted !== silenciado) {
    silenciado = s.muted;
    pintar();
  }
});
pintar();
`,
      },
    },
  },
];
