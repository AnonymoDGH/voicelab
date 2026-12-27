<script lang="ts">
  import { onMount } from "svelte";
  import type {
    Api,
    BenchOutcome,
    BenchStat,
    DownloadProgress,
    MicSuggestion,
    Overview,
    Settings,
    SetupProbe,
    SetupProgress,
    Tip,
    Variant,
  } from "./api";
  import Icon from "./Icon.svelte";
  import Tips from "./Tips.svelte";

  let {
    api,
    overview,
    onClose,
  }: {
    api: Api;
    overview: Overview;
    /** `applied`: the setup saved its settings; otherwise it was skipped. */
    onClose: (applied: boolean) => void;
  } = $props();

  type StepId = "pc" | "audio" | "mic" | "speed" | "done";
  const steps: { id: StepId; title: string; hint: string }[] = [
    { id: "pc", title: "Tu equipo", hint: "Procesador, memoria y modelos" },
    { id: "audio", title: "Audio", hint: "Micrófono y micrófono virtual" },
    { id: "mic", title: "Tu micrófono", hint: "Nivel, ruido y puerta" },
    { id: "speed", title: "Velocidad", hint: "Qué modo aguanta tu PC" },
    { id: "done", title: "Listo", hint: "Aplicar y consejos" },
  ];
  const index = (id: StepId) => steps.findIndex((s) => s.id === id);

  let step = $state<StepId>("pc");
  let furthest = $state(0);
  const at = $derived(index(step));

  // 1 · PC
  let probe = $state<SetupProbe | null>(null);
  let probeError = $state<string | null>(null);
  let modelsReady = $state(false);
  let dl = $state<DownloadProgress | null>(null);
  let dlError = $state<string | null>(null);

  // 2 · Audio
  let input = $state<string | null>(null);
  let checking = $state(false);

  // 3 · Micrófono
  type MicPhase = "idle" | "noise" | "speech" | "done" | "error";
  const NOISE_S = 2;
  const SPEECH_S = 4;
  let micPhase = $state<MicPhase>("idle");
  let mic = $state<MicSuggestion | null>(null);
  let micError = $state<string | null>(null);

  // 4 · Velocidad
  type Priority = "realism" | "speed";
  let bench = $state<BenchOutcome | null>(null);
  let benchError = $state<string | null>(null);
  let progress = $state<SetupProgress | null>(null);
  let priority = $state<Priority>("realism");
  let picked = $state<BenchStat | null>(null);

  // 5 · Listo
  let applying = $state(false);
  let applyError = $state<string | null>(null);
  let tips = $state<Tip[] | null>(null);

  const mb = (b: number) => (b / 1e6).toFixed(0);
  const db = (n: number) => `${Math.round(n)} dB`;
  const signedDb = (n: number) => `${n > 0 ? "+" : ""}${Math.round(n)} dB`;
  const level = (n: number) => `${Math.max(2, Math.min(100, ((n + 90) / 90) * 100))}%`;
  const loopback = /cable output|voicemeeter|stereo mix|mezcla est|loopback|voicelab/i;

  const inputs = $derived(overview.inputs.filter((d) => !loopback.test(d.name)));
  const systemInput = $derived(overview.inputs.find((d) => d.is_default)?.id ?? null);
  const cable = $derived(probe?.devices.virtual_cable ?? null);
  const first = $derived([...overview.voices.filter((v) => !v.builtin), ...overview.voices.filter((v) => v.builtin)][0] ?? null);

  const modes: { id: Variant; name: string; desc: string }[] = [
    { id: "ultra", name: "Ultra", desc: "48 kHz, la voz más realista" },
    { id: "120ms", name: "Calidad", desc: "Buena pronunciación, poca CPU" },
    { id: "40ms", name: "Rápido", desc: "Responde antes, para hablar en directo" },
  ];
  const recommended = $derived(bench ? (priority === "realism" ? bench.realism : bench.speed) : null);
  const verdictText = { comfortable: "Con margen", tight: "Justo", too_slow: "No llega" } as const;

  function go(id: StepId) {
    step = id;
    furthest = Math.max(furthest, index(id));
    if (id === "speed" && !bench && !progress) void runBench();
  }

  onMount(() => {
    void begin();
  });

  async function begin() {
    probeError = null;
    try {
      probe = await api.setupProbe();
      input = probe.devices.input && probe.devices.input.id !== systemInput ? probe.devices.input.id : null;
    } catch (e) {
      probeError = String(e);
      return;
    }
    modelsReady = probe.models_ready;
    if (!modelsReady) await download();
    if (modelsReady) setTimeout(() => step === "pc" && go("audio"), 1200);
  }

  async function download() {
    dlError = null;
    dl = { done: 0, total: 1, file: "" };
    try {
      await api.downloadModels((p) => (dl = p));
      modelsReady = true;
    } catch (e) {
      dlError = String(e);
    } finally {
      dl = null;
    }
  }

  async function recheck() {
    checking = true;
    try {
      probe = await api.setupProbe();
    } finally {
      checking = false;
    }
  }

  async function calibrateMic() {
    micError = null;
    mic = null;
    try {
      micPhase = "noise";
      const noise = await api.setupMeasureMic(input, NOISE_S);
      micPhase = "speech";
      const speech = await api.setupMeasureMic(input, SPEECH_S);
      mic = await api.setupCalibrate(noise, speech);
      micPhase = "done";
    } catch (e) {
      micError = String(e);
      micPhase = "error";
    }
  }

  async function runBench() {
    benchError = null;
    bench = null;
    progress = { label: "Preparando…", fraction: 0 };
    try {
      bench = await api.setupBenchmark((p) => (progress = p));
      picked = recommended;
    } catch (e) {
      benchError = String(e);
    } finally {
      progress = null;
    }
  }

  function setPriority(p: Priority) {
    priority = p;
    picked = recommended;
  }

  const statFor = (v: Variant) => bench?.best.find((b) => b.variant === v) ?? null;

  async function apply() {
    if (!probe) return;
    applying = true;
    applyError = null;
    const useMic = mic && mic.state !== "silent";
    const s: Settings = {
      ...overview.settings,
      setup_done: true,
      ...(picked ? { variant: picked.variant, threads: picked.threads } : {}),
      input: input === systemInput ? null : input,
      output: null, // automatic: the virtual cable when it is installed
      ...(useMic ? { gate_db: mic!.gate_db, input_gain: 10 ** (mic!.input_gain_db / 20), denoise: mic!.denoise } : {}),
      voice: overview.settings.voice ?? first?.id ?? null,
    };
    try {
      tips = await api.setupFinish(s, {
        hardware: probe.hardware,
        results: bench?.results ?? [],
        chosen: picked ? { variant: picked.variant, threads: picked.threads } : null,
        mic,
      });
    } catch (e) {
      applyError = String(e);
    } finally {
      applying = false;
    }
  }

  const micMessage = $derived.by(() => {
    switch (mic?.state) {
      case "good":
        return "Se oye bien.";
      case "too_quiet":
        return "Se oye muy bajo. Acércate al micrófono o súbelo en Windows; lo compenso en lo posible.";
      case "too_loud":
        return "Satura (se recorta). Bájalo en Windows o aléjate un poco.";
      case "silent":
        return "No llega sonido. Revisa que no esté silenciado y que Windows permita el acceso al micrófono.";
      default:
        return "";
    }
  });

  const modeName = (v: Variant | undefined) => modes.find((m) => m.id === v)?.name ?? "—";
  const inputName = $derived(inputs.find((d) => d.id === (input ?? systemInput))?.name ?? "Predeterminado del sistema");
</script>

<div class="setup">
  <aside>
    <div class="brand">
      <span class="mark"></span>
      <span class="word">voicelab</span>
    </div>
    <div class="intro">
      <span class="label">Configuración automática</span>
      <p>Miro tu PC y lo dejo listo. Tarda un minuto.</p>
    </div>
    <ol class="rail">
      {#each steps as s, i (s.id)}
        {@const done = i < at || (s.id === "done" && tips)}
        <li class:active={i === at} class:done>
          <span class="dot">
            {#if done}<Icon name="check" size={13} />{:else}{i + 1}{/if}
          </span>
          <span class="txt">
            <b>{s.title}</b>
            <small>{s.hint}</small>
          </span>
        </li>
      {/each}
    </ol>
    {#if !tips}
      <button class="skip" onclick={() => onClose(false)}>Omitir y configurar a mano</button>
    {/if}
  </aside>

  <main>
    <div class="head">
      <span class="label">Paso {at + 1} de {steps.length}</span>
      <h1>{steps[at].title}</h1>
    </div>

    {#if step === "pc"}
      <p class="lead">Compruebo tu procesador y bajo los modelos de IA si faltan (una sola vez).</p>
      {#if probeError}
        <p class="error">{probeError}</p>
        <button onclick={begin}>Reintentar</button>
      {:else if !probe}
        <div class="working"><span class="spin"></span> Mirando tu equipo…</div>
      {:else}
        <div class="spec">
          <div><span class="label">Procesador</span><b>{probe.hardware.cpu}</b></div>
          <div><span class="label">Núcleos</span><b class="mono">{probe.hardware.physical_cores} · {probe.hardware.logical_cores} hilos</b></div>
          <div><span class="label">Memoria</span><b class="mono">{probe.hardware.ram_gb.toFixed(1)} GB</b></div>
        </div>
        <div class="card">
          {#if dl}
            <div class="row"><span class="spin"></span> Descargando modelos de IA</div>
            <div class="bar"><div style="width:{(100 * dl.done) / Math.max(dl.total, 1)}%"></div></div>
            <span class="mono small">{mb(dl.done)} / {mb(dl.total)} MB · {dl.file}</span>
          {:else if modelsReady}
            <div class="row ok"><Icon name="check" size={15} /> Modelos listos, todo funciona sin conexión</div>
          {:else}
            <div class="row bad"><Icon name="alert" size={15} /> No se pudieron descargar los modelos</div>
            {#if dlError}<p class="error">{dlError}</p>{/if}
            <p class="small text2">También puedes copiarlos a mano en <span class="mono">{overview.models_dir}</span>.</p>
            <button class="signal fit" onclick={async () => (await download(), modelsReady && go("audio"))}>Reintentar</button>
          {/if}
        </div>
      {/if}
    {:else if step === "audio"}
      <p class="lead">Tu micrófono entra, la voz convertida sale por un micrófono virtual que Discord, OBS o tu juego pueden elegir.</p>
      <label class="field">
        <span class="label">Micrófono</span>
        <select bind:value={input}>
          <option value={null}>Predeterminado del sistema</option>
          {#each inputs as d (d.id)}
            <option value={d.id}>{d.name}{d.is_default ? " · predeterminado" : ""}</option>
          {/each}
        </select>
      </label>
      <div class="card">
        {#if cable}
          <div class="row ok"><Icon name="check" size={15} /> Micrófono virtual instalado</div>
          <p class="small text2">En Discord, OBS o tu juego elige <b>CABLE Output</b> como micrófono. VoiceLab ya envía la voz allí.</p>
        {:else}
          <div class="row warn"><Icon name="alert" size={15} /> Falta el micrófono virtual</div>
          <p class="small text2">Instala VB-Cable (gratis, ~1 MB), reinicia el PC y vuelve a comprobar. Sin él, la voz suena solo por tus altavoces.</p>
          <div class="actions">
            <button onclick={() => api.openUrl(overview.vb_cable_url)}>Descargar VB-Cable <Icon name="external" size={13} /></button>
            <button onclick={recheck} disabled={checking}>{checking ? "Comprobando…" : "Volver a comprobar"}</button>
          </div>
        {/if}
      </div>
      {#if probe?.devices.monitor}
        <p class="small text2">Para escucharte, VoiceLab usará <b>{probe.devices.monitor.name}</b>. Mejor con auriculares.</p>
      {/if}
    {:else if step === "mic"}
      <p class="lead">Dos mediciones cortas para ajustar el volumen, la puerta de ruido y la reducción de ruido a tu habitación.</p>
      <div class="card">
        {#if micPhase === "idle"}
          <p class="text2">Primero te pido silencio ({NOISE_S} s) y luego que hables ({SPEECH_S} s). Solo se mide el nivel: no se guarda ningún audio.</p>
          <div class="actions">
            <button class="signal fit" onclick={calibrateMic}><Icon name="mic" size={15} /> Calibrar ahora</button>
          </div>
        {:else if micPhase === "noise" || micPhase === "speech"}
          {#key micPhase}
            <div class="cue">
              <span class="rec"></span>
              {#if micPhase === "noise"}
                <b>Silencio, por favor…</b>
                <span class="text2">Mide el ruido de tu habitación</span>
              {:else}
                <b>Di: «Hola, esta es mi voz de prueba»</b>
                <span class="text2">Habla normal, como en una llamada</span>
              {/if}
            </div>
            <div class="bar"><div class="run" style="animation-duration:{micPhase === 'noise' ? NOISE_S : SPEECH_S}s"></div></div>
          {/key}
        {:else if micPhase === "error"}
          <div class="row bad"><Icon name="alert" size={15} /> No pude escuchar el micrófono</div>
          <p class="error">{micError}</p>
          <div class="actions"><button onclick={calibrateMic}>Reintentar</button></div>
        {:else if mic}
          <div class="meters">
            <div class="m"><span>Ruido de fondo</span><div class="track"><i class="noise" style="width:{level(mic.noise_db)}"></i></div><span class="mono">{db(mic.noise_db)}</span></div>
            <div class="m"><span>Tu voz</span><div class="track"><i style="width:{level(mic.speech_db)}"></i></div><span class="mono">{db(mic.speech_db)}</span></div>
          </div>
          <div class="row" class:ok={mic.state === "good"} class:warn={mic.state !== "good"}>
            <Icon name={mic.state === "good" ? "check" : "alert"} size={15} />
            {micMessage}
          </div>
          {#if mic.state !== "silent"}
            <p class="small text2">
              Aplicaré: puerta de ruido <b class="mono">{db(mic.gate_db)}</b>,
              ganancia <b class="mono">{signedDb(mic.input_gain_db)}</b>,
              reducción de ruido <b>{mic.denoise ? "activada" : "apagada"}</b>.
            </p>
          {/if}
          <div class="actions"><button onclick={calibrateMic}>Repetir</button></div>
        {/if}
      </div>
    {:else if step === "speed"}
      <p class="lead">Pruebo cada modo con los modelos reales en tu procesador y elijo el que aguanta con margen para que el juego o la llamada sigan fluidos.</p>
      {#if progress}
        <div class="card">
          <div class="row"><span class="spin"></span> {progress.label}</div>
          <div class="bar"><div style="width:{progress.fraction * 100}%"></div></div>
        </div>
      {:else if benchError}
        <div class="card"><div class="row bad"><Icon name="alert" size={15} /> No se pudo medir</div><p class="error">{benchError}</p><div class="actions"><button onclick={runBench}>Reintentar</button></div></div>
      {:else if bench}
        <div class="prio" role="radiogroup" aria-label="Prioridad">
          <button role="radio" aria-checked={priority === "realism"} class:on={priority === "realism"} onclick={() => setPriority("realism")}>Lo más realista</button>
          <button role="radio" aria-checked={priority === "speed"} class:on={priority === "speed"} onclick={() => setPriority("speed")}>Lo más rápido</button>
        </div>
        <div class="modes">
          {#each modes as m (m.id)}
            {@const st = statFor(m.id)}
            <button
              class="mode"
              class:on={st && picked?.variant === m.id}
              disabled={!st}
              aria-pressed={!!st && picked?.variant === m.id}
              onclick={() => (picked = st)}
            >
              <span class="mhead">
                <span class="mname">{m.name}</span>
                {#if st && recommended?.variant === m.id}<span class="tag">Recomendado</span>{/if}
              </span>
              <span class="mdesc">{m.desc}</span>
              {#if st}
                <span class="gauge"><i class={st.verdict} style="width:{Math.min(100, st.load * 100)}%"></i></span>
                <span class="mono mstat">Usa el {Math.round(st.load * 100)} % del tiempo · {st.threads} {st.threads === 1 ? "hilo" : "hilos"}</span>
                <span class="mono mstat">Máx. {Math.round(st.max_ms)} ms · {st.late_blocks} fuera de plazo</span>
                <span class="verdict {st.verdict}">{verdictText[st.verdict]}</span>
              {:else}
                <span class="mono mstat">Sin prueba automática</span>
              {/if}
            </button>
          {/each}
        </div>
        <p class="small text2">La prueba compara el tiempo de conversión (percentil 99) con la duración del bloque. Hasta el 60 % deja margen para otras aplicaciones. Con dos núcleos, Ultra queda como opción manual en Ajustes.</p>
      {/if}
    {:else if tips}
      <p class="lead">Todo aplicado. Estos consejos son para tu PC; los tienes siempre en Ajustes.</p>
      <Tips {tips} />
    {:else}
      <p class="lead">Esto es lo que voy a aplicar. Puedes cambiarlo cuando quieras en Ajustes.</p>
      <dl class="summary">
        <dt>Modo</dt>
        <dd>{picked ? `${modeName(picked.variant)} · ${picked.threads} ${picked.threads === 1 ? "hilo" : "hilos"}` : "Sin cambios"}</dd>
        <dt>Micrófono</dt>
        <dd>{inputName}</dd>
        <dt>Salida</dt>
        <dd>{cable ? cable.name : "Altavoces (falta VB-Cable)"}</dd>
        <dt>Sonido</dt>
        <dd>
          {#if mic && mic.state !== "silent"}
            Puerta {db(mic.gate_db)} · ganancia {signedDb(mic.input_gain_db)} · ruido {mic.denoise ? "reducido" : "sin reducir"}
          {:else}
            Sin calibrar
          {/if}
        </dd>
        <dt>Voz inicial</dt>
        <dd>{overview.settings.voice ? (overview.voices.find((v) => v.id === overview.settings.voice)?.name ?? "—") : (first?.name ?? "—")}</dd>
      </dl>
      {#if applyError}<p class="error">{applyError}</p>{/if}
    {/if}

    <footer>
      {#if step === "done" && tips}
        <button class="signal" onclick={() => onClose(true)}>Empezar a usar VoiceLab</button>
      {:else if step === "done"}
        <button class="signal" disabled={applying} onclick={apply}>{applying ? "Aplicando…" : "Aplicar y empezar"}</button>
      {:else if step === "pc"}
        <button class="signal" disabled={!modelsReady} onclick={() => go("audio")}>Continuar</button>
      {:else if step === "audio"}
        <button class="signal" onclick={() => go("mic")}>Continuar</button>
      {:else if step === "mic"}
        <button disabled={micPhase === "noise" || micPhase === "speech"} onclick={() => go("speed")}>
          {micPhase === "done" ? "Continuar" : "Omitir este paso"}
        </button>
      {:else if step === "speed"}
        <button class="signal" disabled={!!progress} onclick={() => go("done")}>Continuar</button>
      {/if}
    </footer>
  </main>
</div>

<style>
  .setup {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    height: 100vh;
    background: var(--bg);
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 24px;
    padding: 18px 20px 20px;
    background: var(--surface);
    border-right: 1px solid var(--line);
    min-height: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 24px;
  }
  .mark {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: var(--signal);
    box-shadow: var(--glow);
  }
  .word {
    font-family: var(--mono);
    font-weight: 600;
    font-size: 15px;
    letter-spacing: -0.02em;
  }
  .intro p {
    margin-top: 6px;
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 1.5;
  }
  .rail {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  .rail li {
    display: grid;
    grid-template-columns: 26px 1fr;
    gap: 10px;
    align-items: center;
    padding: 8px 10px;
    border-radius: var(--r);
    border: 1px solid transparent;
    color: var(--text-3);
  }
  .rail li.active {
    background: var(--signal-soft);
    border-color: var(--signal-line);
    color: var(--text);
  }
  .rail li.done {
    color: var(--text-2);
  }
  .dot {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    font-family: var(--mono);
    font-size: 11px;
  }
  .active .dot {
    border-color: var(--signal);
    color: var(--signal);
  }
  .done .dot {
    background: var(--signal);
    border-color: var(--signal);
    color: var(--signal-ink);
  }
  .txt {
    display: grid;
    line-height: 1.25;
  }
  .txt b {
    font-weight: 600;
    font-size: 13px;
  }
  .txt small {
    font-size: 11.5px;
    color: var(--text-3);
  }
  .skip {
    margin-top: auto;
    background: transparent;
    border-color: transparent;
    color: var(--text-3);
    font-size: 12.5px;
  }
  main {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 34px 48px 28px;
    max-width: 780px;
    min-height: 0;
    overflow-y: auto;
  }
  h1 {
    margin-top: 6px;
    font-size: 28px;
  }
  .lead {
    color: var(--text-2);
    font-size: 14px;
    line-height: 1.55;
    max-width: 60ch;
  }
  .card {
    display: grid;
    gap: 10px;
    padding: 16px 18px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 500;
  }
  .row.ok {
    color: var(--ok);
  }
  .row.warn {
    color: var(--warn);
  }
  .row.bad {
    color: var(--bad);
  }
  .text2 {
    color: var(--text-2);
  }
  .small {
    font-size: 12.5px;
    line-height: 1.5;
  }
  .error {
    color: var(--bad);
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .actions button,
  .fit {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    width: fit-content;
  }
  .field {
    display: grid;
    gap: 6px;
  }
  .spec {
    display: grid;
    grid-template-columns: 1.6fr 1fr 1fr;
    gap: 10px;
  }
  .spec div {
    display: grid;
    gap: 4px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface);
  }
  .spec b {
    font-weight: 600;
    font-size: 13px;
    line-height: 1.3;
  }
  .working {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-2);
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid var(--line-strong);
    border-top-color: var(--signal);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .bar {
    height: 6px;
    border-radius: 6px;
    background: var(--meter-off);
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    background: var(--signal);
    transition: width 0.3s;
  }
  .bar .run {
    width: 0;
    transition: none;
    animation: fill linear forwards;
  }
  @keyframes fill {
    to {
      width: 100%;
    }
  }
  .cue {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: 12px;
    align-items: center;
  }
  .cue b {
    font-size: 16px;
  }
  .cue .text2 {
    grid-column: 2;
    font-size: 12.5px;
  }
  .rec {
    grid-row: span 2;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--bad);
    box-shadow: 0 0 10px var(--bad);
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  .meters {
    display: grid;
    gap: 8px;
  }
  .m {
    display: grid;
    grid-template-columns: 120px 1fr 60px;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--text-2);
  }
  .m .mono {
    text-align: right;
    font-size: 12px;
  }
  .track {
    height: 8px;
    border-radius: 8px;
    background: var(--meter-off);
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    background: var(--signal);
  }
  .track i.noise {
    background: var(--text-3);
  }
  .prio {
    display: inline-flex;
    width: fit-content;
    padding: 3px;
    gap: 3px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface);
  }
  .prio button {
    border: none;
    background: transparent;
    padding: 6px 14px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .prio button.on {
    background: var(--signal);
    color: var(--signal-ink);
    font-weight: 600;
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .mode {
    display: grid;
    align-content: start;
    gap: 6px;
    text-align: left;
    padding: 14px;
    background: var(--surface);
    border-radius: var(--r-lg);
  }
  .mode.on {
    border-color: var(--signal);
    box-shadow: inset 0 0 0 1px var(--signal);
    background: var(--signal-soft);
  }
  .mhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }
  .mname {
    font-weight: 600;
    font-size: 15px;
  }
  .tag {
    font-family: var(--mono);
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--signal);
    color: var(--signal-ink);
  }
  .mdesc {
    font-size: 12px;
    color: var(--text-3);
    line-height: 1.35;
    min-height: 32px;
  }
  .gauge {
    height: 6px;
    border-radius: 6px;
    background: var(--meter-off);
    overflow: hidden;
    margin-top: 4px;
  }
  .gauge i {
    display: block;
    height: 100%;
  }
  .gauge i.comfortable {
    background: var(--ok);
  }
  .gauge i.tight {
    background: var(--warn);
  }
  .gauge i.too_slow {
    background: var(--bad);
  }
  .mstat {
    font-size: 11px;
    color: var(--text-2);
    line-height: 1.4;
  }
  .verdict {
    font-size: 12px;
    font-weight: 600;
  }
  .verdict.comfortable {
    color: var(--ok);
  }
  .verdict.tight {
    color: var(--warn);
  }
  .verdict.too_slow {
    color: var(--bad);
  }
  .summary {
    display: grid;
    grid-template-columns: 110px 1fr;
    gap: 0;
    margin: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .summary dt,
  .summary dd {
    margin: 0;
    padding: 11px 14px;
    border-bottom: 1px solid var(--line);
  }
  .summary dt {
    font-family: var(--mono);
    font-size: 10.5px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--text-3);
    display: flex;
    align-items: center;
  }
  .summary dd {
    font-size: 13px;
    font-weight: 500;
  }
  .summary dt:nth-last-child(2),
  .summary dd:last-child {
    border-bottom: none;
  }
  footer {
    margin-top: auto;
    display: flex;
    justify-content: flex-end;
    padding-top: 8px;
  }
  footer button {
    min-width: 150px;
    padding: 10px 20px;
  }
</style>
