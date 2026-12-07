import type { Effect, ModManifest, Permission } from "../api";

export const PERMISSIONS: { id: Permission; label: string; desc: string }[] = [
  { id: "voices", label: "Voces", desc: "Ver tus voces, saber cuál usas y cambiar de voz." },
  { id: "effects", label: "Efectos", desc: "Cambiar el tono, el efecto y la reducción de ruido." },
  { id: "engine", label: "Motor", desc: "Encender y apagar VoiceLab, silenciarte y activar «Escucharme»." },
  { id: "status", label: "Estado", desc: "Leer en vivo los niveles de audio, la CPU y la latencia." },
  { id: "hotkeys", label: "Atajos", desc: "Registrar atajos de teclado que funcionan en cualquier app." },
  { id: "ui", label: "Interfaz", desc: "Mostrar su propio panel y controles dentro de VoiceLab." },
  { id: "appearance", label: "Apariencia", desc: "Cambiar el tema y los colores mientras funciona." },
];

export const permissionLabel = (id: string) => PERMISSIONS.find((p) => p.id === id)?.label ?? id;

export const EFFECTS: { id: Effect; label: string }[] = [
  { id: "none", label: "Limpio" },
  { id: "robot", label: "Robot" },
  { id: "radio", label: "Radio" },
  { id: "demon", label: "Demonio" },
  { id: "chipmunk", label: "Ardilla" },
  { id: "echo", label: "Eco" },
  { id: "cave", label: "Cueva" },
];

/** What a mod does, in words, for the consent dialog and the mod cards. */
export function contents(m: ModManifest): string[] {
  const out: string[] = [];
  if (m.style) out.push("Cambia el aspecto de toda la aplicación (hoja de estilo).");
  if (m.themes.length) out.push(`Añade ${m.themes.length === 1 ? "un tema" : `${m.themes.length} temas`} de color: ${m.themes.map((t) => t.name).join(", ")}.`);
  if (m.scenes.length) {
    const keys = m.scenes.filter((s) => s.hotkey).length;
    out.push(`Añade ${m.scenes.length === 1 ? "una escena" : `${m.scenes.length} escenas`} (voz, tono y efecto en un clic)${keys ? `, ${keys} con atajo global` : ""}.`);
  }
  if (m.script) out.push("Ejecuta un programa propio dentro de VoiceLab, en un entorno aislado.");
  return out;
}

export const slug = (name: string) =>
  name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
