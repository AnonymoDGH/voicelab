<script lang="ts">
  import type { Effect, ModBundle, ModManifest, ModScene, Permission, VoiceInfo } from "./api";
  import { inkFor } from "../theme";
  import HotkeyInput from "./HotkeyInput.svelte";
  import type { ModHost } from "./mods/host.svelte";
  import { EFFECTS, PERMISSIONS, slug } from "./mods/meta";

  let {
    host,
    voices,
    initial,
    onSaved,
    onCancel,
    onGuide,
  }: {
    host: ModHost;
    voices: VoiceInfo[];
    /** The mod to edit; null starts a new one. */
    initial: ModBundle | null;
    onSaved: (id: string, activate: boolean) => void;
    onCancel: () => void;
    onGuide: () => void;
  } = $props();

  // ---- Colour themes made from five colours ----
  interface ThemeDraft {
    id: string;
    name: string;
    dark: boolean;
    base: string;
    bg: string;
    surface: string;
    text: string;
    signal: string;
    /** Made by hand in mod.json: kept as it is. */
    raw: Record<string, string> | null;
  }

  const mix = (a: string, pct: number, b: string) => `color-mix(in srgb, var(${a}) ${pct}%, ${b.startsWith("--") ? `var(${b})` : b})`;
  function makeVars(t: ThemeDraft): Record<string, string> {
    return {
      "--bg": t.bg,
      "--surface": t.surface,
      "--surface-2": mix("--surface", 92, "--text"),
      "--surface-3": mix("--surface", 84, "--text"),
      "--line": mix("--surface", 82, "--text"),
      "--line-strong": mix("--surface", 64, "--text"),
      "--text": t.text,
      "--text-2": mix("--text", 68, "--bg"),
      "--text-3": mix("--text", 45, "--bg"),
      "--signal": t.signal,
      "--signal-ink": inkFor(t.signal),
      "--signal-soft": mix("--signal", 13, "transparent"),
      "--signal-line": mix("--signal", 55, "transparent"),
      "--meter-off": mix("--surface", 80, "--text"),
      "--glow": `0 0 22px ${mix("--signal", 35, "transparent")}`,
    };
  }
  const style = (t: ThemeDraft) =>
    Object.entries(t.raw ?? makeVars(t))
      .map(([k, v]) => `${k}:${v}`)
      .join(";");

  const HEX = /^#[0-9a-fA-F]{6}$/;
  function draftOf(t: ModManifest["themes"][number]): ThemeDraft {
    const v = t.vars;
    const generated = v["--surface-2"] === mix("--surface", 92, "--text");
    const simple = ["--bg", "--surface", "--text", "--signal"].every((k) => HEX.test(v[k] ?? ""));
    return {
      id: t.id,
      name: t.name,
      dark: t.dark,
      base: t.base,
      bg: v["--bg"] ?? "#131210",
      surface: v["--surface"] ?? "#1b1a17",
      text: v["--text"] ?? "#f1ede4",
      signal: v["--signal"] ?? "#ff8a1f",
      raw: generated && simple ? null : v,
    };
  }
  const newTheme = (): ThemeDraft => ({ id: "", name: "Mi tema", dark: true, base: "estudio", bg: "#14131a", surface: "#1d1b26", text: "#eeeaf7", signal: "#8b7bff", raw: null });

  // ---- Form state ----
  // svelte-ignore state_referenced_locally
  const m0 = initial?.manifest;
  // svelte-ignore state_referenced_locally
  let id = $state(m0?.id ?? "");
  // svelte-ignore state_referenced_locally
  let name = $state(m0?.name ?? "");
  // svelte-ignore state_referenced_locally
  let author = $state(m0?.author ?? "");
  // svelte-ignore state_referenced_locally
  let version = $state(m0?.version ?? "1.0.0");
  // svelte-ignore state_referenced_locally
  let description = $state(m0?.description ?? "");
  // svelte-ignore state_referenced_locally
  let permissions = $state<Permission[]>([...(m0?.permissions ?? [])]);
  // svelte-ignore state_referenced_locally
  let css = $state(m0?.style ? (initial?.files[m0.style] ?? "") : "");
  // svelte-ignore state_referenced_locally
  let js = $state(m0?.script ? (initial?.files[m0.script] ?? "") : "");
  // svelte-ignore state_referenced_locally
  let themes = $state<ThemeDraft[]>((m0?.themes ?? []).map(draftOf));
  // svelte-ignore state_referenced_locally
  let scenes = $state<ModScene[]>((m0?.scenes ?? []).map((s) => ({ ...s })));
  let error = $state<string | null>(null);
  let saving = $state(false);
  // svelte-ignore state_referenced_locally
  let idTouched = $state(!!initial);
  // svelte-ignore state_referenced_locally
  const editing = !!initial;

  $effect(() => {
    if (!idTouched) id = slug(name);
  });

  const TEMPLATES: { label: string; hint: string; apply: () => void }[] = [
    { label: "En blanco", hint: "Tú decides qué añade", apply: () => {} },
    { label: "Tema de color", hint: "Cinco colores y listo", apply: () => ((name ||= "Mi tema"), (themes = [newTheme()])) },
    {
      label: "Escenas",
      hint: "Voz + efecto en un clic",
      apply: () => ((name ||= "Mis escenas"), (scenes = [{ id: "escena-1", name: "Escena 1", voice: null, pitch: 0, effect: "radio", denoise: null, hotkey: null }])),
    },
    { label: "Estilo (CSS)", hint: "Retoca el aspecto", apply: () => ((name ||= "Mi estilo"), (css = STARTER_CSS)) },
    { label: "Script", hint: "Panel con código", apply: () => ((name ||= "Mi script"), (js = STARTER_JS), (permissions = ["ui", "status"])) },
  ];

  const STARTER_CSS = `/* Todo lo que escribas aquí se aplica a VoiceLab mientras el mod esté activo.
   Casi todos los colores salen de variables: prueba a cambiarlas. */
:root {
  --r: 6px;          /* redondeo de botones y campos */
  --r-lg: 10px;      /* redondeo de tarjetas */
}
`;
  const STARTER_JS = `// Este código corre en un entorno aislado. Todo lo que hace con VoiceLab pasa por \`VoiceLab\`.
// Pestaña «Guía» de Mods: lista completa de funciones.
const { ui } = VoiceLab;
let veces = (await VoiceLab.storage.get("veces")) ?? 0;

function pintar() {
  ui.panel(
    ui.card("Mi primer mod", [
      ui.text("Has pulsado el botón " + veces + " veces.", "muted"),
      ui.button("Pulsar", async () => {
        veces++;
        await VoiceLab.storage.set("veces", veces);
        pintar();
      }, { primary: true }),
    ]),
  );
}
pintar();
`;

  // ---- Permissions the script seems to use ----
  const USES: [Permission, RegExp][] = [
    ["voices", /VoiceLab\.voices\b|["']voice["']/],
    ["effects", /VoiceLab\.fx\b/],
    ["engine", /VoiceLab\.engine\.(start|stop|set)/],
    ["status", /VoiceLab\.engine\.status|\.on\(\s*["'](status|power)["']/],
    ["hotkeys", /VoiceLab\.hotkeys\b/],
    ["ui", /\bui\.(panel|deck)\b|VoiceLab\.ui\.(panel|deck)/],
    ["appearance", /VoiceLab\.theme\b/],
  ];
  const missing = $derived(USES.filter(([p, re]) => re.test(js) && !permissions.includes(p)).map(([p]) => p));

  function toggle(p: Permission, on: boolean) {
    permissions = on ? [...new Set([...permissions, p])] : permissions.filter((x) => x !== p);
  }

  function tab(e: KeyboardEvent & { currentTarget: HTMLTextAreaElement }, set: (v: string) => void) {
    if (e.key !== "Tab") return;
    e.preventDefault();
    const t = e.currentTarget;
    const { selectionStart: a, selectionEnd: b, value } = t;
    set(value.slice(0, a) + "  " + value.slice(b));
    queueMicrotask(() => (t.selectionStart = t.selectionEnd = a + 2));
  }

  function addScene() {
    let n = scenes.length + 1;
    while (scenes.some((s) => s.id === `escena-${n}`)) n++;
    scenes.push({ id: `escena-${n}`, name: `Escena ${n}`, voice: null, pitch: null, effect: null, denoise: null, hotkey: null });
  }

  function uniqueId(base: string, taken: string[]) {
    let out = base || "tema";
    for (let n = 2; taken.includes(out); n++) out = `${base}-${n}`;
    return out;
  }

  function build(): ModBundle {
    const files = { ...(initial?.files ?? {}) };
    const styleFile = m0?.style ?? "style.css";
    const scriptFile = m0?.script ?? "main.js";
    delete files[styleFile];
    delete files[scriptFile];
    if (css.trim()) files[styleFile] = css;
    if (js.trim()) files[scriptFile] = js;
    const used: string[] = [];
    const manifest: ModManifest = {
      id,
      name: name.trim(),
      version: version.trim() || "1.0.0",
      author: author.trim(),
      description: description.trim(),
      permissions: PERMISSIONS.map((p) => p.id).filter((p) => permissions.includes(p)),
      style: css.trim() ? styleFile : null,
      script: js.trim() ? scriptFile : null,
      themes: themes.map((t) => {
        const tid = uniqueId(t.id || slug(t.name), used);
        used.push(tid);
        return { id: tid, name: t.name.trim() || "Tema", hint: "", base: t.base, dark: t.dark, vars: t.raw ?? makeVars(t) };
      }),
      scenes: scenes.map((s) => ({ ...s, name: s.name.trim() || "Escena" })),
    };
    return { vlmod: 1, manifest, files };
  }

  async function save(activate: boolean) {
    error = null;
    if (!name.trim()) return (error = "Ponle un nombre al mod.");
    if (!/^[a-z0-9][a-z0-9-]{0,39}$/.test(id)) return (error = "El id solo puede llevar minúsculas, números y guiones.");
    if (!editing && host.entries.some((e) => e.id === id) && !confirm(`Ya existe un mod con el id «${id}». ¿Reemplazarlo?`)) return;
    saving = true;
    try {
      const bundle = build();
      await host.install(JSON.stringify(bundle));
      if (activate) await host.enable(id, bundle.manifest.permissions);
      onSaved(id, activate);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="editor">
  <div class="head">
    <h2>{editing ? `Editar «${m0?.name}»` : "Crear un mod"}</h2>
    <button class="link" onclick={onGuide}>Ver la guía</button>
  </div>

  {#if !editing}
    <div class="templates" role="group" aria-label="Plantillas">
      <span class="label">Empezar con</span>
      {#each TEMPLATES as t (t.label)}
        <button class="tpl" onclick={t.apply}><b>{t.label}</b><small>{t.hint}</small></button>
      {/each}
    </div>
  {/if}

  <section class="block">
    <span class="label">Información</span>
    <div class="grid2">
      <label class="field"><span>Nombre</span><input bind:value={name} placeholder="Mi mod" maxlength="60" /></label>
      <label class="field">
        <span>Id {editing ? "(no se puede cambiar)" : ""}</span>
        <input class="mono" bind:value={id} oninput={() => (idTouched = true)} disabled={editing} maxlength="40" />
      </label>
      <label class="field"><span>Autor</span><input bind:value={author} placeholder="Tu nombre" maxlength="60" /></label>
      <label class="field"><span>Versión</span><input class="mono" bind:value={version} maxlength="20" /></label>
    </div>
    <label class="field"><span>Descripción</span><input bind:value={description} placeholder="Qué hace, en una frase" maxlength="400" /></label>
  </section>

  <details class="block" open={themes.length > 0}>
    <summary><span class="label">Temas de color</span><span class="count">{themes.length}</span></summary>
    {#each themes as t, i (i)}
      <div class="theme" style={style(t)}>
        <div class="swatch"><i></i><b></b><em></em></div>
        <div class="theme-fields">
          <label class="field"><span>Nombre</span><input bind:value={t.name} maxlength="40" /></label>
          {#if t.raw}
            <p class="note">Tema avanzado (hecho a mano en mod.json): se conserva tal cual.</p>
          {:else}
            <div class="colors">
              <label><input type="color" bind:value={t.bg} /> Fondo</label>
              <label><input type="color" bind:value={t.surface} /> Paneles</label>
              <label><input type="color" bind:value={t.text} /> Texto</label>
              <label><input type="color" bind:value={t.signal} /> Acento</label>
            </div>
          {/if}
          <div class="colors">
            <label class="check"><input type="checkbox" bind:checked={t.dark} /> Es oscuro</label>
            <label class="inline">
              <span>Completa con</span>
              <select bind:value={t.base}>
                {#each ["estudio", "papel", "medianoche", "neon", "contraste"] as b (b)}<option value={b}>{b}</option>{/each}
              </select>
            </label>
            <button class="danger" onclick={() => themes.splice(i, 1)}>Quitar</button>
          </div>
        </div>
      </div>
    {/each}
    <button class="add" onclick={() => themes.push(newTheme())}>+ Añadir un tema</button>
  </details>

  <details class="block" open={scenes.length > 0}>
    <summary><span class="label">Escenas</span><span class="count">{scenes.length}</span></summary>
    <p class="note">Una escena cambia la voz, el tono y el efecto de una vez. Aparecen en la columna izquierda y pueden tener un atajo global.</p>
    {#each scenes as s, i (i)}
      <div class="scene">
        <label class="field"><span>Nombre</span><input bind:value={s.name} maxlength="40" /></label>
        <label class="field">
          <span>Voz</span>
          <select value={s.voice ?? ""} onchange={(e) => (s.voice = e.currentTarget.value || null)}>
            <option value="">No cambiar</option>
            {#each voices as v (v.id)}<option value={v.id}>{v.name}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span>Efecto</span>
          <select value={s.effect ?? ""} onchange={(e) => (s.effect = (e.currentTarget.value || null) as Effect | null)}>
            <option value="">No cambiar</option>
            {#each EFFECTS as e (e.id)}<option value={e.id}>{e.label}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span>Tono {s.pitch === null ? "(no cambiar)" : s.pitch > 0 ? `+${s.pitch}` : s.pitch}</span>
          <span class="pitch">
            <input type="range" min="-12" max="12" step="1" value={s.pitch ?? 0} oninput={(e) => (s.pitch = +e.currentTarget.value)} />
            <button class="mini" disabled={s.pitch === null} onclick={() => (s.pitch = null)}>No cambiar</button>
          </span>
        </label>
        <label class="field">
          <span>Reducir ruido</span>
          <select value={s.denoise === null ? "" : String(s.denoise)} onchange={(e) => (s.denoise = e.currentTarget.value === "" ? null : e.currentTarget.value === "true")}>
            <option value="">No cambiar</option>
            <option value="true">Activar</option>
            <option value="false">Desactivar</option>
          </select>
        </label>
        <div class="field">
          <span>Atajo global</span>
          <HotkeyInput value={s.hotkey ?? ""} onChange={(v) => (s.hotkey = v || null)} />
        </div>
        <button class="danger" onclick={() => scenes.splice(i, 1)}>Quitar escena</button>
      </div>
    {/each}
    <button class="add" onclick={addScene}>+ Añadir una escena</button>
  </details>

  <details class="block" open={!!css.trim()}>
    <summary><span class="label">Estilo (CSS)</span><span class="count">{css.trim() ? "sí" : "—"}</span></summary>
    <p class="note">Se aplica a toda la aplicación. Usa las variables de color (<span class="mono">--signal</span>, <span class="mono">--bg</span>…) para que funcione en todos los temas.</p>
    <textarea class="code mono" bind:value={css} spellcheck="false" rows="9" onkeydown={(e) => tab(e, (v) => (css = v))} aria-label="CSS del mod"></textarea>
  </details>

  <details class="block" open={!!js.trim()}>
    <summary><span class="label">Script (JavaScript)</span><span class="count">{js.trim() ? "sí" : "—"}</span></summary>
    <p class="note">Corre aislado: sin red, sin acceso a tus archivos. Solo puede hacer lo que permitas abajo.</p>
    <textarea class="code mono" bind:value={js} spellcheck="false" rows="14" onkeydown={(e) => tab(e, (v) => (js = v))} aria-label="Script del mod"></textarea>
  </details>

  <section class="block">
    <span class="label">Permisos del script</span>
    <div class="perms">
      {#each PERMISSIONS as p (p.id)}
        <label class="perm">
          <input type="checkbox" checked={permissions.includes(p.id)} onchange={(e) => toggle(p.id, e.currentTarget.checked)} />
          <span><b>{p.label}</b><small>{p.desc}</small></span>
        </label>
      {/each}
    </div>
    {#if missing.length}
      <p class="warn">
        Tu script parece usar {missing.join(", ")} y no lo has permitido.
        <button class="mini" onclick={() => missing.forEach((p) => toggle(p, true))}>Añadir</button>
      </p>
    {/if}
  </section>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="actions">
    <button onclick={onCancel}>Cancelar</button>
    <button disabled={saving} onclick={() => save(false)}>Guardar</button>
    <button class="signal" disabled={saving} onclick={() => save(true)}>Guardar y activar</button>
  </div>
</div>

<style>
  .editor {
    display: grid;
    gap: 14px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h2 {
    font-size: 18px;
  }
  .link {
    background: none;
    border: none;
    color: var(--signal);
    padding: 0;
  }
  .templates {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    gap: 8px;
  }
  .templates .label {
    align-self: center;
    margin-right: 4px;
  }
  .tpl {
    display: grid;
    gap: 2px;
    text-align: left;
    padding: 8px 12px;
  }
  .tpl small {
    color: var(--text-3);
    font-size: 11.5px;
  }
  .block {
    display: grid;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
  }
  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
  }
  details[open] > summary {
    margin-bottom: 4px;
  }
  .count {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--text-3);
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  .field {
    display: grid;
    gap: 5px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .note {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .code {
    width: 100%;
    resize: vertical;
    font-size: 12.5px;
    line-height: 1.5;
    padding: 10px 12px;
    background: var(--lcd);
    color: var(--lcd-text);
    border: 1px solid var(--line);
    border-radius: var(--r);
    outline: none;
    tab-size: 2;
    white-space: pre;
    overflow: auto;
  }
  .code:focus {
    border-color: var(--signal-line);
  }
  .theme {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr);
    gap: 14px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--bg);
    color: var(--text);
  }
  .swatch {
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
    gap: 6px;
    padding: 10px;
    border-radius: 8px;
    background: var(--bg);
    border: 1px solid var(--line-strong);
    min-height: 84px;
  }
  .swatch i {
    grid-row: span 2;
    border-radius: 5px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .swatch b {
    border-radius: 4px;
    background: var(--signal);
  }
  .swatch em {
    border-radius: 4px;
    background: var(--text-3);
    opacity: 0.6;
  }
  .theme-fields {
    display: grid;
    gap: 10px;
    min-width: 0;
  }
  .colors {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .colors label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  input[type="color"] {
    width: 34px;
    height: 28px;
    padding: 2px;
    border-radius: 6px;
    cursor: pointer;
  }
  .inline {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .inline select {
    width: auto;
    padding: 5px 8px;
  }
  .scene {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface-2);
    align-items: end;
  }
  .scene .danger {
    justify-self: start;
  }
  .pitch {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pitch input {
    flex: 1;
  }
  .mini {
    padding: 3px 9px;
    font-size: 12px;
    white-space: nowrap;
  }
  .add {
    justify-self: start;
  }
  .danger {
    color: var(--bad);
  }
  .perms {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .perm {
    display: flex;
    gap: 9px;
    align-items: flex-start;
    padding: 9px 11px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    cursor: pointer;
    font-size: 13px;
  }
  .perm small {
    display: block;
    color: var(--text-3);
    font-size: 11.5px;
    line-height: 1.35;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .warn {
    color: var(--warn);
    font-size: 13px;
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .error {
    color: var(--bad);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
