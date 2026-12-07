// Theme selection: "auto" follows the OS (Papel when light, Estudio when dark). Mods can add
// themes: each one sets CSS variables over a built-in base theme.

export interface ThemeInfo {
  id: string;
  name: string;
  hint: string;
  /** Set for themes that come from a mod. */
  mod?: { base: string; dark: boolean; vars: Record<string, string> };
}

export const THEMES: ThemeInfo[] = [
  { id: "auto", name: "Automático", hint: "Sigue el modo claro u oscuro de Windows" },
  { id: "estudio", name: "Estudio", hint: "Grafito cálido y ámbar, como un equipo de radio" },
  { id: "papel", name: "Papel", hint: "Claro, tinta y bermellón" },
  { id: "medianoche", name: "Medianoche", hint: "Azul pizarra y cian" },
  { id: "neon", name: "Neón", hint: "Negro, rosa eléctrico; para streaming" },
  { id: "contraste", name: "Alto contraste", hint: "Máxima legibilidad" },
];

const KEY = "voicelab.theme";
const light = window.matchMedia("(prefers-color-scheme: light)");
let current = "auto";
let modThemes: ThemeInfo[] = [];

/** The CSS id of a mod's theme: `m-<mod>-<theme>`. */
export const modThemeId = (modId: string, themeId: string) => `m-${modId}-${themeId}`;

function paint() {
  const root = document.documentElement;
  const mod = modThemes.find((t) => t.id === current);
  if (mod?.mod) {
    root.dataset.theme = mod.mod.base;
    root.dataset.modTheme = mod.id;
  } else {
    delete root.dataset.modTheme;
    root.dataset.theme = THEMES.some((t) => t.id === current) && current !== "auto" ? current : light.matches ? "papel" : "estudio";
  }
}

/** Registers the themes the running mods bring (replacing the previous set) and repaints. */
export function setModThemes(themes: ThemeInfo[]) {
  modThemes = themes.filter((t) => t.mod);
  let style = document.getElementById("vl-mod-themes") as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement("style");
    style.id = "vl-mod-themes";
    document.head.append(style);
  }
  // `html[...]` outranks the built-in `[data-theme]` rules; values were validated by the backend.
  style.textContent = modThemes
    .map((t) => {
      const vars = Object.entries(t.mod!.vars)
        .map(([k, v]) => `${k}:${v};`)
        .join("");
      return `html[data-mod-theme="${t.id}"]{${vars}color-scheme:${t.mod!.dark ? "dark" : "light"};}`;
    })
    .join("\n");
  paint();
}

/** `id` may be a built-in theme, a mod's, or one whose mod is off (shown as "auto" meanwhile). */
export function applyTheme(id: string) {
  current = id;
  try {
    localStorage.setItem(KEY, current);
  } catch {
    // storage unavailable: the backend setting still persists the choice
  }
  paint();
}

export function initialTheme(): string {
  try {
    return localStorage.getItem(KEY) ?? "auto";
  } catch {
    return "auto";
  }
}

export function currentThemeId(): string {
  return current;
}

// ---- Accent, motion ----

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export const isHexColor = (c: string) => /^#[0-9a-fA-F]{6}$/.test(c);

/** Colour of the text on top of `hex`: dark ink on light colours, white on dark ones. */
export const inkFor = (hex: string) => (luminance(hex) > 0.4 ? "#1a1208" : "#ffffff");

/** The user's accent colour (over the theme's own) and the reduced-motion switch. */
export function applyLook(look: { accent: string; reduce_motion: boolean }) {
  const root = document.documentElement;
  const vars = ["--signal", "--signal-ink", "--signal-soft", "--signal-line", "--glow"];
  if (isHexColor(look.accent)) {
    root.style.setProperty("--signal", look.accent);
    root.style.setProperty("--signal-ink", inkFor(look.accent));
    root.style.setProperty("--signal-soft", `color-mix(in srgb, ${look.accent} 12%, transparent)`);
    root.style.setProperty("--signal-line", `color-mix(in srgb, ${look.accent} 55%, transparent)`);
    root.style.setProperty("--glow", `0 0 22px color-mix(in srgb, ${look.accent} 35%, transparent)`);
  } else {
    for (const v of vars) root.style.removeProperty(v);
  }
  root.classList.toggle("reduce-motion", look.reduce_motion);
}

light.addEventListener("change", paint);
