<script lang="ts">
  import { onMount } from "svelte";
  import type { Api, DownloadProgress, Overview, Settings, SetupProbe, UpdateInfo } from "./api";
  import { THEMES, type ThemeInfo, applyLook, applyTheme, isHexColor } from "../theme";
  import HotkeyInput from "./HotkeyInput.svelte";
  import Icon from "./Icon.svelte";
  import Tips from "./Tips.svelte";

  let {
    api,
    overview,
    modThemes,
    onSave,
    onReplace,
    onModelsReady,
    onSetup,
    onMods,
    notify,
    update,
    updating,
    updateChecked,
    onCheckUpdate,
    onInstallUpdate,
  }: {
    api: Api;
    overview: Overview;
    /** Themes that running mods bring. */
    modThemes: ThemeInfo[];
    onSave: (s: Settings) => Promise<void>;
    /** Settings were replaced as a whole (imported or reset). */
    onReplace: (s: Settings) => void;
    onModelsReady: () => void;
    /** Open the automatic setup. */
    onSetup: () => void;
    /** Go to the Mods tab. */
    onMods: () => void;
    notify: (text: string, bad?: boolean) => void;
    update: UpdateInfo | null;
    updating: DownloadProgress | null;
    /** A check already ran, so "no update" means up to date. */
    updateChecked: boolean;
    onCheckUpdate: () => Promise<void>;
    onInstallUpdate: () => Promise<void>;
  } = $props();

  type Group = "general" | "look" | "audio" | "engine" | "keys" | "data" | "about";
  const GROUPS: { id: Group; label: string }[] = [
    { id: "general", label: "General" },
    { id: "look", label: "Apariencia" },
    { id: "audio", label: "Audio" },
    { id: "engine", label: "Motor" },
    { id: "keys", label: "Atajos" },
    { id: "data", label: "Datos" },
    { id: "about", label: "Acerca de" },
  ];
  let group = $state<Group>("general");

  let checkingUpdate = $state(false);
  async function checkUpdate() {
    checkingUpdate = true;
    try {
      await onCheckUpdate();
    } finally {
      checkingUpdate = false;
    }
  }

  // Local editable copy; saved on each change.
  // svelte-ignore state_referenced_locally
  let s = $state<Settings>({ ...overview.settings });
  let saveError = $state<string | null>(null);
  let progress = $state<DownloadProgress | null>(null);
  let downloadError = $state<string | null>(null);
  let probe = $state<SetupProbe | null>(null);
  onMount(() => {
    api.setupProbe().then((p) => (probe = p), () => {});
  });

  const gateOn = $derived(s.gate_db > -100);
  const cable = $derived(overview.virtual_cable);
  const toDb = (g: number) => Math.round(20 * Math.log10(g));
  const fromDb = (db: number) => Math.pow(10, db / 20);
  const signed = (db: number) => `${db > 0 ? "+" : ""}${db} dB`;
  const mb = (b: number) => (b / 1e6).toFixed(0);
  const allThemes = $derived([...THEMES, ...modThemes]);

  async function save() {
    saveError = null;
    try {
      await onSave($state.snapshot(s));
    } catch (e) {
      saveError = String(e);
    }
  }

  function pickTheme(id: string) {
    s.theme = id;
    applyTheme(id);
    save();
  }

  const ACCENTS = ["#ff8a1f", "#d23f14", "#35d0e5", "#ff4fa3", "#8b7bff", "#4ade80"];
  function setAccent(color: string, commit: boolean) {
    s.accent = color;
    applyLook(s);
    if (commit) save();
  }
  /** The swatch of a mod's theme: its own variables, on top of the base theme's. */
  const swatchStyle = (t: ThemeInfo) =>
    Object.entries(t.mod?.vars ?? {})
      .map(([k, v]) => `${k}:${v}`)
      .join(";");

  function setLook() {
    applyLook(s);
    save();
  }

  async function download() {
    downloadError = null;
    progress = { done: 0, total: 1, file: "" };
    try {
      await api.downloadModels((p) => (progress = p));
      onModelsReady();
    } catch (e) {
      downloadError = String(e);
    } finally {
      progress = null;
    }
  }

  // ---- Data ----
  const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));
  async function folder(kind: "data" | "voices" | "mods" | "models") {
    try {
      await api.openFolder(kind);
    } catch (e) {
      notify(msg(e), true);
    }
  }
  async function exportSettings() {
    try {
      const path = await api.pickSavePath("settings", "voicelab-ajustes.json");
      if (!path) return;
      await api.settingsExport(/\.json$/i.test(path) ? path : `${path}.json`);
      notify("Ajustes guardados en el archivo");
    } catch (e) {
      notify(msg(e), true);
    }
  }
  async function importSettings() {
    try {
      const path = await api.pickFile("settings");
      if (!path) return;
      replaced(await api.settingsImport(path));
      notify("Ajustes cargados. Revisa el micrófono y la salida: dependen de cada PC.");
    } catch (e) {
      notify(msg(e), true);
    }
  }
  async function resetSettings() {
    if (!confirm("¿Volver todas las opciones a como vienen de fábrica? Se conservan tu voz elegida y tus mods.")) return;
    try {
      replaced(await api.settingsReset());
      notify("Opciones restablecidas");
    } catch (e) {
      notify(msg(e), true);
    }
  }
  function replaced(next: Settings) {
    s = { ...next };
    applyTheme(next.theme);
    applyLook(next);
    onReplace(next);
  }

  const REPO = "https://github.com/AnonymoDGH/voicelab";
</script>

<section class="page">
  <h1>Ajustes</h1>

  <nav class="groups" aria-label="Secciones de Ajustes">
    {#each GROUPS as g (g.id)}
      <button class:on={group === g.id} aria-current={group === g.id ? "true" : undefined} onclick={() => (group = g.id)}>{g.label}</button>
    {/each}
  </nav>

  {#if group === "general"}
    <div class="section">
      <div class="side">
        <span class="label">Tu PC</span>
        <p>El asistente mira tu procesador, elige el mejor modo, busca el micrófono y calibra el nivel por ti.</p>
      </div>
      <div class="fields">
        {#if probe}
          <div class="pc mono">
            <span>{probe.hardware.cpu}</span>
            <span>{probe.hardware.physical_cores} núcleos · {probe.hardware.logical_cores} hilos · {probe.hardware.ram_gb.toFixed(1)} GB</span>
          </div>
        {/if}
        <button class="signal wand" onclick={onSetup}><Icon name="sparkles" size={15} /> {overview.settings.setup_done ? "Volver a configurar automáticamente" : "Configurar automáticamente"}</button>
        {#if probe}
          <span class="label tiplabel">Consejos para tu PC</span>
          <Tips tips={probe.tips} />
        {/if}
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Al abrir</span>
        <p>Qué hace VoiceLab cada vez que lo abres.</p>
      </div>
      <div class="fields">
        <label class="opt">
          <input type="checkbox" bind:checked={s.auto_start} onchange={save} />
          <span><b>Encender solo</b><small>Empieza a convertir tu voz en cuanto abres VoiceLab (si ya tiene modelos y una voz elegida).</small></span>
        </label>
        <label class="opt">
          <input type="checkbox" bind:checked={s.check_updates} onchange={save} />
          <span><b>Buscar actualizaciones</b><small>Avisa si hay una versión nueva. No envía nada tuyo.</small></span>
        </label>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Avisos</span>
        <p>Menos preguntas o más seguridad: tú eliges.</p>
      </div>
      <div class="fields">
        <label class="opt">
          <input type="checkbox" bind:checked={s.voice_notices} onchange={save} />
          <span><b>Avisar al cambiar de voz</b><small>Un mensaje breve cuando la voz cambia con un atajo, una escena o un mod.</small></span>
        </label>
        <label class="opt">
          <input type="checkbox" bind:checked={s.confirm_delete} onchange={save} />
          <span><b>Confirmar antes de borrar una voz</b><small>Si lo quitas, borrar una voz clonada es inmediato.</small></span>
        </label>
      </div>
    </div>
  {:else if group === "look"}
    <div class="section">
      <div class="side">
        <span class="label">Tema</span>
        <p>El tema cambia al instante. «Automático» sigue el modo claro u oscuro de Windows. Los mods pueden traer más temas.</p>
      </div>
      <div class="fields">
        <div class="themes">
          {#each allThemes as t (t.id)}
            <button class="theme" class:on={s.theme === t.id} onclick={() => pickTheme(t.id)} aria-pressed={s.theme === t.id}>
              {#if t.id === "auto"}
                <span class="swatch split">
                  <span class="half" data-theme="papel"><span class="mini"><i></i><b></b></span></span>
                  <span class="half" data-theme="estudio"><span class="mini"><i></i><b></b></span></span>
                </span>
              {:else if t.mod}
                <span class="swatch" data-theme={t.mod.base} style={swatchStyle(t)}><span class="mini"><i></i><b></b><em></em></span></span>
              {:else}
                <span class="swatch" data-theme={t.id}><span class="mini"><i></i><b></b><em></em></span></span>
              {/if}
              <span class="tname">{t.name}{#if t.mod}<span class="modtag mono">mod</span>{/if}</span>
              <span class="thint">{t.hint}</span>
            </button>
          {/each}
        </div>
        <button class="link" onclick={onMods}>Crear o instalar más temas en Mods →</button>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Color de acento</span>
        <p>El color de los botones, el encendido y lo elegido. Se aplica sobre cualquier tema.</p>
      </div>
      <div class="fields">
        <div class="accent">
          <input type="color" aria-label="Color de acento" value={isHexColor(s.accent) ? s.accent : "#ff8a1f"} oninput={(e) => setAccent(e.currentTarget.value, false)} onchange={(e) => setAccent(e.currentTarget.value, true)} />
          {#each ACCENTS as c (c)}
            <button class="dot" class:on={s.accent.toLowerCase() === c} style="background:{c}" aria-label="Acento {c}" onclick={() => setAccent(c, true)}></button>
          {/each}
          <button disabled={!s.accent} onclick={() => setAccent("", true)}>Usar el del tema</button>
        </div>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Interfaz</span>
        <p>Tamaño de todo el contenido y movimiento.</p>
      </div>
      <div class="fields">
        <div class="slider">
          <span>Tamaño de la interfaz</span>
          <input type="range" min="80" max="130" step="10" value={s.ui_scale} oninput={(e) => (s.ui_scale = +e.currentTarget.value)} onchange={() => (api.setZoom(s.ui_scale), save())} aria-label="Tamaño de la interfaz" />
          <span class="mono val">{s.ui_scale} %</span>
        </div>
        <label class="opt">
          <input type="checkbox" bind:checked={s.reduce_motion} onchange={setLook} />
          <span><b>Reducir animaciones</b><small>Quita transiciones y parpadeos. También se activa si Windows lo pide.</small></span>
        </label>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Voces</span>
        <p>Cómo se ve la biblioteca de voces.</p>
      </div>
      <div class="fields">
        <div class="seg" role="radiogroup" aria-label="Tamaño de las voces">
          {#each [["small", "Pequeñas"], ["medium", "Medianas"], ["large", "Grandes"]] as [id, label] (id)}
            <button role="radio" aria-checked={s.tile_size === id} class:on={s.tile_size === id} onclick={() => ((s.tile_size = id as Settings["tile_size"]), save())}>{label}</button>
          {/each}
        </div>
        <label class="opt">
          <input type="checkbox" bind:checked={s.show_portraits} onchange={save} />
          <span><b>Mostrar las fotos</b><small>Si lo quitas, cada voz muestra sus iniciales.</small></span>
        </label>
      </div>
    </div>
  {:else if group === "audio"}
    <div class="section">
      <div class="side">
        <span class="label">Dispositivos</span>
        <p>Tu micrófono entra, la voz convertida sale por el micrófono virtual.</p>
      </div>
      <div class="fields">
        <label class="field">
          <span>Micrófono</span>
          <select bind:value={s.input} onchange={save}>
            <option value={null}>Predeterminado del sistema</option>
            {#each overview.inputs as d (d.id)}
              <option value={d.id}>{d.name}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>Salida</span>
          <select bind:value={s.output} onchange={save}>
            <option value={null}>{cable ? `Automática · ${cable.name}` : "Automática (VB-Cable no instalado)"}</option>
            {#each overview.outputs as d (d.id)}
              <option value={d.id}>{d.name}{d.is_virtual_cable ? " · micrófono virtual" : ""}</option>
            {/each}
          </select>
        </label>
        <div class="note" class:ok={cable}>
          <Icon name={cable ? "check" : "alert"} size={15} />
          {#if cable}
            <span>Listo. En Discord, OBS o tu juego elige <b>CABLE Output</b> como micrófono.</span>
          {:else}
            <span>Instala el micrófono virtual gratuito VB-Cable para usar tu voz en otras apps.</span>
            <button onclick={() => api.openUrl(overview.vb_cable_url)}>Descargar <Icon name="external" size={13} /></button>
          {/if}
        </div>
        <label class="field">
          <span>Escucharme por</span>
          <select bind:value={s.monitor} onchange={save}>
            <option value={null}>Salida predeterminada</option>
            {#each overview.outputs.filter((d) => !d.is_virtual_cable) as d (d.id)}
              <option value={d.id}>{d.name}</option>
            {/each}
          </select>
        </label>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Nivel</span>
        <p>La puerta silencia la salida cuando no hablas, para que el ruido de fondo no se convierta.</p>
      </div>
      <div class="fields">
        <div class="slider">
          <label class="check">
            <input type="checkbox" checked={gateOn} onchange={(e) => ((s.gate_db = e.currentTarget.checked ? -50 : -100), save())} />
            Puerta de ruido
          </label>
          <input type="range" min="-80" max="-20" step="1" value={gateOn ? s.gate_db : -50} disabled={!gateOn}
            oninput={(e) => (s.gate_db = +e.currentTarget.value)} onchange={save} aria-label="Umbral de la puerta" />
          <span class="mono val">{gateOn ? `${s.gate_db} dB` : "apagada"}</span>
        </div>
        <div class="slider">
          <span>Ganancia de entrada</span>
          <input type="range" min="-12" max="12" step="1" value={toDb(s.input_gain)}
            oninput={(e) => (s.input_gain = fromDb(+e.currentTarget.value))} onchange={save} aria-label="Ganancia de entrada" />
          <span class="mono val">{signed(toDb(s.input_gain))}</span>
        </div>
        <div class="slider">
          <span>Ganancia de salida</span>
          <input type="range" min="-12" max="12" step="1" value={toDb(s.output_gain)}
            oninput={(e) => (s.output_gain = fromDb(+e.currentTarget.value))} onchange={save} aria-label="Ganancia de salida" />
          <span class="mono val">{signed(toDb(s.output_gain))}</span>
        </div>
        <label class="opt">
          <input type="checkbox" bind:checked={s.denoise} onchange={save} />
          <span><b>Reducir ruido del micrófono</b><small>El mismo interruptor de la columna izquierda.</small></span>
        </label>
      </div>
    </div>
  {:else if group === "engine"}
    <div class="section">
      <div class="side">
        <span class="label">Modo</span>
        <p>Rápido responde antes; Calidad pronuncia mejor y gasta la mitad de CPU; Ultra suena a 48 kHz, lo más realista, y pide un procesador más potente.</p>
      </div>
      <div class="fields">
        <div class="modes">
          <button class="mode" class:on={s.variant === "40ms"} onclick={() => ((s.variant = "40ms"), save())} aria-pressed={s.variant === "40ms"}>
            <span class="mname">Rápido</span>
            <span class="mono mstat">~225 ms · CPU ×2</span>
            <span class="mdesc">Para hablar en directo</span>
          </button>
          <button class="mode" class:on={s.variant === "120ms"} onclick={() => ((s.variant = "120ms"), save())} aria-pressed={s.variant === "120ms"}>
            <span class="mname">Calidad</span>
            <span class="mono mstat">~305 ms · CPU ×1</span>
            <span class="mdesc">PCs justos, grabaciones</span>
          </button>
          <button class="mode" class:on={s.variant === "ultra"} onclick={() => ((s.variant = "ultra"), (s.threads = Math.max(s.threads, 2)), save())} aria-pressed={s.variant === "ultra"}>
            <span class="mname">Ultra</span>
            <span class="mono mstat">~375 ms · CPU ×3</span>
            <span class="mdesc">48 kHz, lo más realista</span>
          </button>
        </div>
        <label class="field">
          <span>Hilos de CPU</span>
          <select bind:value={s.threads} onchange={save}>
            {#each [1, 2, 3, 4] as n (n)}
              <option value={n}>{n}{n === (s.variant === "ultra" ? 2 : 1) ? " · recomendado" : ""}</option>
            {/each}
          </select>
        </label>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Modelos</span>
        <p>Se descargan una sola vez y todo funciona sin conexión.</p>
      </div>
      <div class="fields">
        {#if overview.models_ready}
          <div class="note ok"><Icon name="check" size={15} /><span>Instalados en <span class="mono path">{overview.models_dir}</span></span></div>
        {:else if progress}
          <div class="progress"><div style="width:{(100 * progress.done) / Math.max(progress.total, 1)}%"></div></div>
          <span class="mono small">{mb(progress.done)} / {mb(progress.total)} MB · {progress.file}</span>
        {:else}
          <p class="text2">~800 MB desde <span class="mono">{new URL(overview.model_source).host}</span></p>
          <button class="signal dl" onclick={download}><Icon name="download" size={15} /> Descargar modelos</button>
        {/if}
        {#if downloadError}
          <p class="error">{downloadError}</p>
          <p class="text2 small">También puedes copiarlos a mano en <span class="mono">{overview.models_dir}</span>.</p>
        {/if}
      </div>
    </div>
  {:else if group === "keys"}
    <div class="section">
      <div class="side">
        <span class="label">Atajos globales</span>
        <p>Funcionan en cualquier app, también dentro de un juego. Pulsa el campo y teclea la combinación; Esc cancela y Retroceso la quita.</p>
      </div>
      <div class="fields">
        <div class="field">
          <span>Voz IA / tu voz</span>
          <HotkeyInput value={s.hotkey} allowEmpty={false} onChange={(v) => ((s.hotkey = v), save())} />
        </div>
        <div class="field">
          <span>Silenciarme</span>
          <HotkeyInput value={s.hotkey_mute} onChange={(v) => ((s.hotkey_mute = v), save())} />
        </div>
        <div class="field">
          <span>Escucharme (auriculares)</span>
          <HotkeyInput value={s.hotkey_monitor} onChange={(v) => ((s.hotkey_monitor = v), save())} />
        </div>
        <label class="opt">
          <input type="checkbox" bind:checked={s.voice_hotkeys} onchange={save} />
          <span><b>Cambiar de voz con <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd></b><small>Cada número es la voz de esa posición en la biblioteca: las tuyas primero y luego las incluidas.</small></span>
        </label>
        <p class="text2 small">Los mods y sus escenas pueden añadir sus propios atajos: lo ves en la pestaña Mods.</p>
      </div>
    </div>
  {:else if group === "data"}
    <div class="section">
      <div class="side">
        <span class="label">Carpetas</span>
        <p>Todo lo tuyo vive en tu perfil de Windows; actualizar VoiceLab no lo toca.</p>
      </div>
      <div class="fields">
        <div class="folders">
          <button onclick={() => folder("data")}>Datos de VoiceLab</button>
          <button onclick={() => folder("voices")}>Mis voces</button>
          <button onclick={() => folder("mods")}>Mods</button>
          <button onclick={() => folder("models")}>Modelos</button>
        </div>
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Ajustes</span>
        <p>Guarda una copia, llévalos a otro PC o empieza de cero. Los dispositivos de audio no se copian: cada PC tiene los suyos.</p>
      </div>
      <div class="fields">
        <div class="folders">
          <button onclick={exportSettings}>Guardar en un archivo…</button>
          <button onclick={importSettings}>Cargar de un archivo…</button>
          <button class="danger" onclick={resetSettings}>Restablecer opciones</button>
        </div>
        <p class="text2 small">Restablecer conserva la voz elegida y tus mods; vuelve todo lo demás a como viene de fábrica.</p>
      </div>
    </div>
  {:else}
    <div class="section">
      <div class="side">
        <span class="label">Versión</span>
        <p>Actualizar reemplaza la instalación que ya tienes: tus voces, ajustes y modelos se conservan.</p>
      </div>
      <div class="fields">
        <div class="ver mono">VoiceLab {overview.version}</div>
        {#if update}
          <div class="note ok">
            <Icon name="download" size={15} />
            <span>Hay una versión nueva: <b>{update.version}</b> ({mb(update.size)} MB)</span>
            <button class="signal" disabled={!!updating} onclick={onInstallUpdate}>{updating ? "Descargando…" : "Actualizar ahora"}</button>
          </div>
        {:else}
          <div class="actions">
            <button onclick={checkUpdate} disabled={checkingUpdate}>{checkingUpdate ? "Buscando…" : "Buscar actualizaciones"}</button>
            {#if updateChecked && !checkingUpdate}<span class="text2 small">No hay versiones nuevas.</span>{/if}
          </div>
        {/if}
      </div>
    </div>

    <div class="section">
      <div class="side">
        <span class="label">Proyecto</span>
        <p>VoiceLab es de código abierto y funciona sin conexión.</p>
      </div>
      <div class="fields">
        <div class="folders">
          <button onclick={() => api.openUrl(REPO)}>Código fuente <Icon name="external" size={13} /></button>
          <button onclick={() => api.openUrl(`${REPO}/releases`)}>Novedades <Icon name="external" size={13} /></button>
          <button onclick={() => api.openUrl(`${REPO}/issues`)}>Avisar de un problema <Icon name="external" size={13} /></button>
          <button onclick={() => api.openUrl(`${REPO}/blob/main/THIRD_PARTY.md`)}>Licencias <Icon name="external" size={13} /></button>
        </div>
      </div>
    </div>
  {/if}

  {#if saveError}<p class="error">{saveError}</p>{/if}
</section>

<style>
  .page {
    padding: 26px 28px 48px;
    max-width: 980px;
  }
  h1 {
    font-size: 26px;
    margin-bottom: 8px;
  }
  .section {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    gap: 28px;
    padding: 22px 0;
    border-bottom: 1px solid var(--line);
  }
  .side p {
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 1.5;
    margin-top: 6px;
  }
  .fields {
    display: grid;
    gap: 12px;
  }
  .field {
    display: grid;
    gap: 6px;
  }
  .field > span,
  .slider > span:first-child,
  .check {
    font-size: 13px;
    color: var(--text-2);
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .theme {
    display: grid;
    align-content: start;
    gap: 4px;
    padding: 8px 8px 10px;
    text-align: left;
    background: var(--surface);
    border-radius: var(--r-lg);
  }
  .theme.on {
    border-color: var(--signal);
    box-shadow: inset 0 0 0 1px var(--signal);
  }
  .swatch {
    display: block;
    height: 64px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--bg);
    border: 1px solid var(--line);
    margin-bottom: 6px;
  }
  .swatch.split {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .half {
    background: var(--bg);
  }
  .mini {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
    padding: 9px;
    height: 100%;
  }
  .mini i {
    grid-row: span 2;
    border-radius: 5px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .mini b {
    border-radius: 4px;
    background: var(--signal);
  }
  .mini em {
    border-radius: 4px;
    background: var(--text-3);
    opacity: 0.6;
  }
  .split .mini {
    grid-template-columns: 1fr;
  }
  .split .mini i {
    grid-row: auto;
  }
  .tname {
    font-weight: 600;
    padding: 0 2px;
  }
  .thint {
    font-size: 11.5px;
    color: var(--text-3);
    padding: 0 2px;
    line-height: 1.35;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--r);
    font-size: 13px;
    color: var(--warn);
    border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent);
    background: color-mix(in srgb, var(--warn) 8%, transparent);
  }
  .note.ok {
    color: var(--ok);
    border-color: color-mix(in srgb, var(--ok) 35%, transparent);
    background: color-mix(in srgb, var(--ok) 7%, transparent);
  }
  .note span {
    color: var(--text);
  }
  .note button {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    white-space: nowrap;
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  .mode {
    display: grid;
    gap: 3px;
    text-align: left;
    padding: 12px 14px;
    background: var(--surface);
    border-radius: var(--r-lg);
  }
  .mode.on {
    border-color: var(--signal);
    box-shadow: inset 0 0 0 1px var(--signal);
    background: var(--signal-soft);
  }
  .mname {
    font-weight: 600;
  }
  .mstat {
    font-size: 11.5px;
    color: var(--text-2);
  }
  .mdesc {
    font-size: 12px;
    color: var(--text-3);
  }
  .slider {
    display: grid;
    grid-template-columns: 170px 1fr 70px;
    align-items: center;
    gap: 12px;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    cursor: pointer;
  }
  .val {
    text-align: right;
    font-size: 12px;
    color: var(--text-2);
  }
  .progress {
    height: 6px;
    border-radius: 6px;
    background: var(--meter-off);
    overflow: hidden;
  }
  .progress div {
    height: 100%;
    background: var(--signal);
    transition: width 0.2s;
  }
  .pc {
    display: grid;
    gap: 2px;
    font-size: 12px;
    color: var(--text-2);
  }
  .pc span:first-child {
    color: var(--text);
    font-weight: 500;
  }
  .wand {
    display: flex;
    align-items: center;
    gap: 8px;
    width: fit-content;
  }
  .ver {
    font-size: 13px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .tiplabel {
    margin-top: 6px;
  }
  .dl {
    display: flex;
    align-items: center;
    gap: 8px;
    width: fit-content;
  }
  .text2 {
    color: var(--text-2);
  }
  .small {
    font-size: 12px;
  }
  .path {
    font-size: 12px;
    word-break: break-all;
  }
  .error {
    color: var(--bad);
  }

  .groups {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 4px;
  }
  .groups button {
    background: transparent;
    border-color: transparent;
    color: var(--text-2);
    padding: 6px 13px;
    border-radius: 999px;
  }
  .groups button:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .groups button.on {
    background: var(--signal-soft);
    border-color: var(--signal-line);
    color: var(--text);
  }
  .opt {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    cursor: pointer;
    font-size: 13px;
  }
  .opt input {
    margin-top: 3px;
  }
  .opt small {
    display: block;
    color: var(--text-3);
    font-size: 12px;
    line-height: 1.4;
    margin-top: 1px;
  }
  .opt b {
    font-weight: 500;
  }
  .modtag {
    margin-left: 6px;
    font-size: 9.5px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--signal);
    border: 1px solid var(--signal-line);
    border-radius: 4px;
    padding: 0 4px;
    vertical-align: 1px;
  }
  .link {
    justify-self: start;
    background: none;
    border: none;
    padding: 0;
    color: var(--signal);
  }
  .accent {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .accent input[type="color"] {
    width: 40px;
    height: 32px;
    padding: 2px;
    cursor: pointer;
  }
  .dot {
    width: 24px;
    height: 24px;
    padding: 0;
    border-radius: 50%;
    border: 2px solid var(--line-strong);
  }
  .dot.on {
    border-color: var(--text);
  }
  .seg {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: var(--r);
    overflow: hidden;
    width: fit-content;
  }
  .seg button {
    border: none;
    border-radius: 0;
    background: var(--surface);
  }
  .seg button + button {
    border-left: 1px solid var(--line);
  }
  .seg button.on {
    background: var(--signal-soft);
    color: var(--signal);
  }
  .folders {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .folders button {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .danger {
    color: var(--bad);
  }
  kbd {
    font-family: var(--mono);
    font-size: 11.5px;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--line-strong);
    background: var(--surface-2);
  }
</style>
