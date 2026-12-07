// The widgets a mod can put on screen. A mod's script runs in a worker and cannot touch the DOM:
// it describes its UI as a tree of plain objects, the host cleans that tree up (types, sizes,
// depth) and ModView draws it with VoiceLab's own components. Callbacks never cross over: the
// worker swaps each function for an id, and the host sends that id back when the user interacts.

export type Tone = "muted" | "ok" | "warn" | "bad" | "mono";

export type Widget =
  | { type: "text"; text: string; tone: Tone | null }
  | { type: "heading"; text: string }
  | { type: "button"; label: string; fn: number | null; primary: boolean }
  | { type: "toggle"; label: string; value: boolean; fn: number | null }
  | { type: "slider"; label: string; value: number; min: number; max: number; step: number; unit: string; fn: number | null }
  | { type: "select"; label: string; value: string; options: { value: string; label: string }[]; fn: number | null }
  | { type: "input"; label: string; value: string; placeholder: string; fn: number | null }
  | { type: "meter"; label: string; value: number; tone: Tone | null }
  | { type: "row" | "column"; children: Widget[] }
  | { type: "card"; title: string; children: Widget[] }
  | { type: "divider" };

const MAX_NODES = 300;
const MAX_DEPTH = 8;
const TONES: Tone[] = ["muted", "ok", "warn", "bad", "mono"];

const str = (v: unknown, max = 300) => (typeof v === "string" ? v : typeof v === "number" || typeof v === "boolean" ? String(v) : "").slice(0, max);
const num = (v: unknown, fallback: number) => (typeof v === "number" && Number.isFinite(v) ? v : fallback);
const tone = (v: unknown): Tone | null => (TONES.includes(v as Tone) ? (v as Tone) : null);
const fnId = (v: unknown): number | null => {
  const id = (v as { __fn?: unknown } | null)?.__fn;
  return typeof id === "number" && Number.isInteger(id) ? id : null;
};

/** A safe copy of what a mod sent, or null if it is not a widget at all. */
export function sanitize(tree: unknown): Widget | null {
  let nodes = 0;
  const walk = (raw: unknown, depth: number): Widget | null => {
    if (!raw || typeof raw !== "object" || depth > MAX_DEPTH || ++nodes > MAX_NODES) return null;
    const n = raw as Record<string, unknown>;
    switch (n.type) {
      case "text":
        return { type: "text", text: str(n.text, 1000), tone: tone(n.tone) };
      case "heading":
        return { type: "heading", text: str(n.text, 120) };
      case "button":
        return { type: "button", label: str(n.label, 60), fn: fnId(n.onClick), primary: n.primary === true };
      case "toggle":
        return { type: "toggle", label: str(n.label, 80), value: n.value === true, fn: fnId(n.onChange) };
      case "slider": {
        const min = num(n.min, 0);
        const max = Math.max(min + 1e-9, num(n.max, 100));
        const step = Math.max(1e-6, num(n.step, 1));
        return { type: "slider", label: str(n.label, 80), value: Math.min(max, Math.max(min, num(n.value, min))), min, max, step, unit: str(n.unit, 8), fn: fnId(n.onChange) };
      }
      case "select": {
        const options = (Array.isArray(n.options) ? n.options : []).slice(0, 100).map((o) => {
          const opt = o as { value?: unknown; label?: unknown };
          return typeof o === "object" && o ? { value: str(opt.value, 100), label: str(opt.label ?? opt.value, 60) } : { value: str(o, 100), label: str(o, 60) };
        });
        return { type: "select", label: str(n.label, 80), value: str(n.value, 100), options, fn: fnId(n.onChange) };
      }
      case "input":
        return { type: "input", label: str(n.label, 80), value: str(n.value, 300), placeholder: str(n.placeholder, 80), fn: fnId(n.onChange) };
      case "meter":
        return { type: "meter", label: str(n.label, 40), value: Math.min(1, Math.max(0, num(n.value, 0))), tone: tone(n.tone) };
      case "row":
      case "column":
        return { type: n.type, children: kids(n.children, depth) };
      case "card":
        return { type: "card", title: str(n.title, 80), children: kids(n.children, depth) };
      case "divider":
        return { type: "divider" };
      default:
        return null;
    }
  };
  const kids = (raw: unknown, depth: number): Widget[] =>
    (Array.isArray(raw) ? raw : []).map((c) => walk(c, depth + 1)).filter((w): w is Widget => w !== null);
  return walk(tree, 0);
}
