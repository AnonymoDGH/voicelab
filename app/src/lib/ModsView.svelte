<script lang="ts">
  import type { Api, ModBundle, ModEntry, Permission, VoiceInfo } from "./api";
  import Icon from "./Icon.svelte";
  import ModEditor from "./ModEditor.svelte";
  import ModsGuide from "./ModsGuide.svelte";
  import { EXAMPLES } from "./mods/examples";
  import type { ModHost } from "./mods/host.svelte";
  import ModView from "./mods/ModView.svelte";
  import { PERMISSIONS, contents, permissionLabel } from "./mods/meta";

  let {
    api,
    host,
    voices,
    notify,
  }: {
    api: Api;
    host: ModHost;
    voices: VoiceInfo[];
    notify: (text: string, bad?: boolean) => void;
  } = $props();

  type Tab = "installed" | "create" | "gallery" | "guide" | `page:${string}`;
  let tab = $state<Tab>("installed");
  let editing = $state<ModBundle | null>(null);
  let pasting = $state(false);
  let pasted = $state("");
  let consent = $state<ModEntry | null>(null);
  let logsOf = $state<string | null>(null);
  let busy = $state(false);

  const pages = $derived(host.entries.filter((e) => e.manifest && host.runtime[e.id]?.panel));
  const installedIds = $derived(new Set(host.entries.map((e) => e.id)));
  // A page tab that disappeared (its mod stopped) sends you back to the list.
  $effect(() => {
    if (tab.startsWith("page:") && !pages.some((e) => `page:${e.id}` === tab)) tab = "installed";
  });

  const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function guard<T>(work: () => Promise<T>): Promise<T | undefined> {
    busy = true;
    try {
      return await work();
    } catch (e) {
      notify(msg(e), true);
    } finally {
      busy = false;
    }
  }

  // ---- Switch on and off ----
  function wantsOn(entry: ModEntry) {
    const m = entry.manifest!;
    // Nothing that can act on its own (no script, no permissions)? One click, no questions.
    if (m.permissions.length === 0 && !m.script) {
      void guard(() => host.enable(entry.id, []));
    } else {
      consent = entry;
    }
  }

  async function accept() {
    const entry = consent;
    if (!entry?.manifest) return;
    consent = null;
    await guard(() => host.enable(entry.id, entry.manifest!.permissions));
  }

  async function toggle(entry: ModEntry, on: boolean) {
    if (!on) return void guard(() => host.disable(entry.id));
    wantsOn(entry);
  }

  // ---- Files ----
  async function importFile() {
    const path = await api.pickFile("mod");
    if (!path) return;
    const entry = await guard(() => host.importFile(path));
    if (entry) {
      tab = "installed";
      notify(`Mod «${entry.manifest?.name ?? entry.id}» instalado. Actívalo cuando quieras.`);
    }
  }

  async function installPasted() {
    const entry = await guard(() => host.install(pasted));
    if (entry) {
      pasting = false;
      pasted = "";
      tab = "installed";
      notify(`Mod «${entry.manifest?.name ?? entry.id}» instalado. Actívalo cuando quieras.`);
    }
  }

  async function exportMod(entry: ModEntry) {
    const path = await api.pickSavePath("mod", `${entry.id}.vlmod`);
    if (!path) return;
    const out = /\.(vlmod|json)$/i.test(path) ? path : `${path}.vlmod`;
    if (await guard(() => host.exportTo(entry.id, out).then(() => true))) notify("Mod exportado");
  }

  async function edit(entry: ModEntry) {
    const bundle = await guard(() => host.bundle(entry.id));
    if (bundle) {
      editing = bundle;
      tab = "create";
    }
  }

  async function remove(entry: ModEntry) {
    if (!confirm(`¿Borrar el mod «${entry.manifest?.name ?? entry.id}» y sus datos? No se puede deshacer.`)) return;
    await guard(() => host.remove(entry.id));
  }

  async function addExample(i: number) {
    const ex = EXAMPLES[i];
    const entry = await guard(() => host.install(JSON.stringify(ex.bundle)));
    if (entry) {
      notify(`«${ex.bundle.manifest.name}» instalado: actívalo en Mis mods`);
    }
  }

  function startCreate() {
    editing = null;
    tab = "create";
  }

  function saved(id: string, activate: boolean) {
    editing = null;
    tab = activate && host.runtime[id]?.panel ? `page:${id}` : "installed";
    notify(activate ? "Mod guardado y activado" : "Mod guardado");
  }

  const time = (at: number) => new Date(at).toLocaleTimeString("es", { hour12: false });
</script>

<section class="page">
  <h1>Mods</h1>
  <p class="lead">Añade a VoiceLab lo que imagines: temas, estilos, escenas y programas propios. Crea los tuyos o importa los de otras personas.</p>

  <nav class="tabs" aria-label="Mods">
    <button class:on={tab === "installed"} onclick={() => (tab = "installed")}>Mis mods <span class="n mono">{host.entries.length}</span></button>
    <button class:on={tab === "create"} onclick={startCreate}>Crear</button>
    <button class:on={tab === "gallery"} onclick={() => (tab = "gallery")}>Galería</button>
    <button class:on={tab === "guide"} onclick={() => (tab = "guide")}>Guía</button>
    {#if pages.length}<span class="sep"></span>{/if}
    {#each pages as e (e.id)}
      <button class="pagetab" class:on={tab === `page:${e.id}`} onclick={() => (tab = `page:${e.id}`)}>{e.manifest?.name}</button>
    {/each}
  </nav>

  {#if tab === "installed"}
    <div class="toolbar">
      <button onclick={importFile} disabled={busy}><Icon name="upload" size={15} /> Importar archivo…</button>
      <button onclick={() => (pasting = !pasting)}>Pegar código…</button>
      <button onclick={() => api.openFolder("mods")}>Abrir carpeta</button>
      <button onclick={() => guard(() => host.load())}>Recargar</button>
    </div>

    {#if pasting}
      <div class="paste">
        <textarea class="mono" bind:value={pasted} rows="7" spellcheck="false" placeholder={'Pega aquí el contenido de un archivo .vlmod  ({"vlmod":1,"manifest":…})'} aria-label="Código del mod"></textarea>
        <div class="row">
          <button onclick={() => ((pasting = false), (pasted = ""))}>Cancelar</button>
          <button class="signal" disabled={!pasted.trim() || busy} onclick={installPasted}>Instalar</button>
        </div>
      </div>
    {/if}

    {#if host.entries.length === 0}
      <div class="empty">
        <Icon name="sparkles" size={26} />
        <h2>Aún no tienes mods</h2>
        <p>Empieza con uno de la galería o crea el tuyo en un minuto.</p>
        <div class="row">
          <button class="signal" onclick={() => (tab = "gallery")}>Ver la galería</button>
          <button onclick={startCreate}>Crear un mod</button>
        </div>
      </div>
    {/if}

    <ul class="list">
      {#each host.entries as e (e.id)}
        {@const m = e.manifest}
        {@const state = host.state(e.id)}
        {@const rt = host.runtime[e.id]}
        <li class="mod" class:broken={!m} class:on={state === "on"}>
          {#if m}
            <div class="top">
              <div class="info">
                <div class="name">
                  <b>{m.name}</b>
                  <span class="ver mono">{m.version}{m.author ? ` · ${m.author}` : ""}</span>
                </div>
                {#if m.description}<p class="desc">{m.description}</p>{/if}
              </div>
              <label class="switch" title={state === "on" ? "Desactivar" : "Activar"}>
                <input type="checkbox" role="switch" checked={state === "on"} disabled={busy} onchange={(ev) => toggle(e, ev.currentTarget.checked)} aria-label="Activar {m.name}" />
                <span class="track"></span>
              </label>
            </div>
            <div class="chips">
              {#if m.style}<span class="chip">Estilo</span>{/if}
              {#if m.themes.length}<span class="chip">{m.themes.length} {m.themes.length === 1 ? "tema" : "temas"}</span>{/if}
              {#if m.scenes.length}<span class="chip">{m.scenes.length} {m.scenes.length === 1 ? "escena" : "escenas"}</span>{/if}
              {#if m.script}<span class="chip code">Script</span>{/if}
              {#each m.permissions as p (p)}<span class="chip perm" title={PERMISSIONS.find((x) => x.id === p)?.desc}>{permissionLabel(p)}</span>{/each}
            </div>
            {#if state === "needs"}
              <p class="warn"><Icon name="alert" size={14} /> Este mod pide permisos nuevos. Vuelve a activarlo para revisarlos.</p>
            {/if}
            {#if rt?.status === "error"}
              <p class="bad"><Icon name="alert" size={14} /> {rt.error}</p>
            {/if}
            <div class="actions">
              <button onclick={() => edit(e)} disabled={busy}>Editar</button>
              <button onclick={() => exportMod(e)} disabled={busy}>Exportar</button>
              {#if rt && (rt.logs.length || m.script)}
                <button onclick={() => (logsOf = logsOf === e.id ? null : e.id)}>Registro{rt.logs.length ? ` (${rt.logs.length})` : ""}</button>
              {/if}
              {#if rt?.status === "error" || (state === "on" && m.script)}
                <button onclick={() => guard(() => host.restart(e.id))}>Reiniciar</button>
              {/if}
              {#if rt?.panel}<button onclick={() => (tab = `page:${e.id}`)}>Abrir página</button>{/if}
              <button class="danger" onclick={() => remove(e)} disabled={busy}>Borrar</button>
            </div>
            {#if logsOf === e.id}
              <div class="logs mono" role="log" aria-label="Registro de {m.name}">
                {#each rt?.logs ?? [] as l, i (i)}
                  <div class={l.level}><span>{time(l.at)}</span> {l.text}</div>
                {:else}
                  <div class="muted">Sin mensajes todavía.</div>
                {/each}
              </div>
            {/if}
          {:else}
            <div class="top">
              <div class="info">
                <div class="name"><b class="mono">{e.id}</b> <span class="ver">no se puede cargar</span></div>
                <p class="desc bad">{e.error}</p>
              </div>
            </div>
            <div class="actions"><button class="danger" onclick={() => remove(e)}>Borrar carpeta</button></div>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if tab === "create"}
    {#key editing?.manifest.id ?? "new"}
      <ModEditor {host} {voices} initial={editing} onSaved={saved} onCancel={() => ((editing = null), (tab = "installed"))} onGuide={() => (tab = "guide")} />
    {/key}
  {:else if tab === "gallery"}
    <p class="note">Mods de ejemplo que vienen con VoiceLab. Instálalos, mira cómo están hechos con <b>Editar</b> y úsalos como punto de partida.</p>
    <ul class="gallery">
      {#each EXAMPLES as ex, i (ex.bundle.manifest.id)}
        {@const m = ex.bundle.manifest}
        <li class="card">
          <div class="kind mono">{ex.kind}</div>
          <b>{m.name}</b>
          <p class="desc">{m.description}</p>
          <div class="chips">{#each m.permissions as p (p)}<span class="chip perm">{permissionLabel(p)}</span>{/each}</div>
          {#if installedIds.has(m.id)}
            <button disabled><Icon name="check" size={14} /> Instalado</button>
          {:else}
            <button class="signal" disabled={busy} onclick={() => addExample(i)}>Instalar</button>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if tab === "guide"}
    <ModsGuide />
  {:else}
    {@const id = tab.slice(5)}
    {@const rt = host.runtime[id]}
    <div class="modpage">
      {#if rt?.panel}
        <ModView tree={rt.panel} fire={(fn, v) => host.fire(id, fn, v)} />
      {/if}
    </div>
  {/if}
</section>

{#if consent?.manifest}
  {@const m = consent.manifest}
  <div class="scrim" role="presentation" onclick={() => (consent = null)}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Activar {m.name}">
    <h2>¿Activar «{m.name}»?</h2>
    {#if m.author}<p class="by">de {m.author}</p>{/if}
    {#if contents(m).length}
      <span class="label">Este mod</span>
      <ul>{#each contents(m) as c (c)}<li>{c}</li>{/each}</ul>
    {/if}
    {#if m.permissions.length}
      <span class="label">Permisos que pide su programa</span>
      <ul>
        {#each m.permissions as p (p)}
          {@const info = PERMISSIONS.find((x) => x.id === (p as Permission))}
          <li><b>{info?.label ?? p}</b>: {info?.desc ?? ""}</li>
        {/each}
      </ul>
    {/if}
    <p class="fine">Los mods son código de otra persona. Actívalo solo si confías en quien lo hizo; puedes verlo entero con «Editar».</p>
    <div class="row end">
      <button onclick={() => (consent = null)}>Cancelar</button>
      <button class="signal" onclick={accept}>Activar</button>
    </div>
  </div>
{/if}

<style>
  .page {
    padding: 26px 28px 48px;
    max-width: 980px;
    display: grid;
    gap: 16px;
    align-content: start;
  }
  h1 {
    font-size: 26px;
  }
  .lead,
  .note {
    color: var(--text-2);
    font-size: 13.5px;
    margin-top: -6px;
  }
  .note b {
    color: var(--text);
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .tabs button {
    background: transparent;
    border-color: transparent;
    color: var(--text-2);
    padding: 6px 12px;
    border-radius: 999px;
  }
  .tabs button:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .tabs button.on {
    background: var(--signal-soft);
    border-color: var(--signal-line);
    color: var(--text);
  }
  .n {
    font-size: 11px;
    color: var(--text-3);
    margin-left: 4px;
  }
  .sep {
    width: 1px;
    height: 18px;
    background: var(--line-strong);
    margin: 0 4px;
  }
  .toolbar,
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .toolbar button {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .row.end {
    justify-content: flex-end;
  }
  .paste {
    display: grid;
    gap: 8px;
  }
  textarea {
    width: 100%;
    font-size: 12px;
    padding: 10px 12px;
    background: var(--surface-2);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: var(--r);
    outline: none;
    resize: vertical;
  }
  textarea:focus {
    border-color: var(--signal-line);
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 40px 20px;
    border: 1px dashed var(--line-strong);
    border-radius: var(--r-lg);
    color: var(--text-2);
    text-align: center;
  }
  .empty :global(svg) {
    color: var(--signal);
  }
  .empty h2 {
    color: var(--text);
    font-size: 17px;
  }
  .list,
  .gallery {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 10px;
  }
  .mod {
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
  }
  .mod.on {
    border-color: var(--signal-line);
  }
  .mod.broken {
    border-color: color-mix(in srgb, var(--bad) 50%, transparent);
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 14px;
  }
  .info {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .name {
    display: flex;
    align-items: baseline;
    gap: 10px;
    flex-wrap: wrap;
  }
  .ver {
    font-size: 11.5px;
    color: var(--text-3);
  }
  .desc {
    font-size: 13px;
    color: var(--text-2);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    font-size: 11.5px;
    padding: 2px 9px;
    border-radius: 999px;
    border: 1px solid var(--line-strong);
    color: var(--text-2);
  }
  .chip.code {
    color: var(--signal);
    border-color: var(--signal-line);
  }
  .chip.perm {
    border-style: dashed;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .actions button {
    padding: 5px 11px;
    font-size: 13px;
  }
  .danger {
    color: var(--bad);
  }
  .warn,
  .bad {
    display: flex;
    gap: 7px;
    align-items: flex-start;
    font-size: 12.5px;
  }
  .warn {
    color: var(--warn);
  }
  .bad {
    color: var(--bad);
  }
  .logs {
    max-height: 180px;
    overflow: auto;
    padding: 8px 10px;
    border-radius: var(--r);
    background: var(--lcd);
    color: var(--lcd-text);
    font-size: 12px;
    line-height: 1.5;
  }
  .logs span {
    color: var(--lcd-text-2);
    margin-right: 6px;
  }
  .logs .warn {
    color: var(--warn);
  }
  .logs .error {
    color: var(--bad);
  }
  .logs .muted {
    color: var(--lcd-text-2);
  }
  /* A real switch: the checkbox stays for keyboards and screen readers. */
  .switch {
    position: relative;
    flex: none;
    width: 42px;
    height: 24px;
    cursor: pointer;
  }
  .switch input {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    cursor: pointer;
  }
  .track {
    position: absolute;
    inset: 0;
    border-radius: 999px;
    background: var(--meter-off);
    border: 1px solid var(--line-strong);
    transition: background 0.15s;
    pointer-events: none;
  }
  .track::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--text-2);
    transition: transform 0.15s, background 0.15s;
  }
  .switch input:checked + .track {
    background: var(--signal);
    border-color: var(--signal);
  }
  .switch input:checked + .track::after {
    transform: translateX(18px);
    background: var(--signal-ink);
  }
  .switch input:focus-visible + .track {
    outline: 2px solid var(--signal);
    outline-offset: 2px;
  }
  .gallery {
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  }
  .card {
    display: grid;
    gap: 7px;
    align-content: start;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
  }
  .card button {
    justify-self: start;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .kind {
    font-size: 10.5px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--signal);
  }
  .modpage {
    display: grid;
    gap: 12px;
    max-width: 640px;
  }
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    z-index: 20;
  }
  .dialog {
    position: fixed;
    z-index: 21;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(520px, calc(100vw - 40px));
    max-height: calc(100vh - 60px);
    overflow-y: auto;
    display: grid;
    gap: 9px;
    padding: 22px;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow);
  }
  .dialog h2 {
    font-size: 18px;
  }
  .dialog ul {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 5px;
    font-size: 13px;
    color: var(--text-2);
  }
  .dialog li b {
    color: var(--text);
  }
  .by {
    color: var(--text-3);
    font-size: 12.5px;
    margin-top: -6px;
  }
  .fine {
    font-size: 12px;
    color: var(--text-3);
  }
</style>
