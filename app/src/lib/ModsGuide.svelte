<script lang="ts">
  import { PERMISSIONS } from "./mods/meta";

  const API: [string, string, string][] = [
    ["VoiceLab.notify(texto, { bad })", "—", "Muestra un aviso en pantalla (rojo si bad es true)."],
    ["VoiceLab.log(...)  ·  console.log(...)", "—", "Escribe en el registro del mod (tarjeta del mod → Registro)."],
    ["VoiceLab.storage.get(clave) / set(clave, valor) / remove(clave)", "—", "Datos propios del mod: sobreviven al cerrar VoiceLab (hasta ~200 KB)."],
    ["VoiceLab.app.info()", "—", "{ version, theme, mod }"],
    ["VoiceLab.voices.list()", "voices", "Lista de voces: [{ id, name, description, builtin }]."],
    ["VoiceLab.voices.current()  ·  .select(id)", "voices", "La voz en uso, o cambia a otra."],
    ["VoiceLab.fx.get()  ·  .set({ pitch, effect, denoise })", "effects", "Tono (−12…12), efecto (none, robot, radio, demon, chipmunk, echo, cave) y reducción de ruido."],
    ["VoiceLab.engine.status()", "status", "{ running, enabled, muted, input_db, output_db, cpu, latency_ms, gate_open }"],
    ["VoiceLab.engine.start() / stop()", "engine", "Enciende o apaga VoiceLab (necesita modelos y una voz)."],
    ["VoiceLab.engine.setMuted(b) / setEnabled(b) / setMonitor(b)", "engine", "Silenciarte, alternar voz IA / tu voz, o «Escucharme»."],
    ["VoiceLab.on(\"voice\" | \"status\" | \"power\", fn)", "voices / status", "Avisa de cambios de voz, del estado (4 veces por segundo) y del encendido. Devuelve una función para dejar de escuchar."],
    ["VoiceLab.hotkeys.register(atajo, fn)", "hotkeys", "Atajo global, p. ej. \"CommandOrControl+Alt+R\". Devuelve una función para quitarlo."],
    ["VoiceLab.theme.list() / set(id) / vars({ \"--signal\": \"#f0a\" }) / reset()", "appearance", "Cambia de tema o ajusta variables de color mientras el mod funciona."],
    ["VoiceLab.ui.panel(árbol)  ·  VoiceLab.ui.deck(árbol)", "ui", "Dibuja una página en la pestaña Mods, o un bloque en la columna izquierda. Llámalo de nuevo para actualizarlo."],
  ];

  const WIDGETS: [string, string][] = [
    ["ui.text(texto, tono?)", "Párrafo. Tonos: muted, ok, warn, bad, mono."],
    ["ui.heading(texto)", "Título."],
    ["ui.button(texto, alPulsar, { primary })", "Botón."],
    ["ui.toggle(texto, valor, alCambiar)", "Interruptor: alCambiar recibe true/false."],
    ["ui.slider(texto, valor, alCambiar, { min, max, step, unit })", "Control deslizante."],
    ["ui.select(texto, valor, opciones, alCambiar)", "Lista; opciones: [\"a\", \"b\"] o [{ value, label }]."],
    ["ui.input(texto, valor, alCambiar, { placeholder })", "Campo de texto (se envía con Enter o al salir)."],
    ["ui.meter(0…1, { label, tone })", "Barra de nivel."],
    ["ui.row([…])  ·  ui.column([…])  ·  ui.card(título, […])  ·  ui.divider()", "Para ordenar lo anterior."],
  ];

  const MANIFEST = `{
  "id": "mi-mod",                 // minúsculas, números y guiones; igual que el nombre de la carpeta
  "name": "Mi mod",
  "version": "1.0.0",
  "author": "Tú",
  "description": "Qué hace, en una frase",
  "permissions": ["voices", "ui"], // solo para el script; temas, estilo y escenas no los necesitan
  "style": "style.css",            // opcional: CSS para toda la app
  "script": "main.js",             // opcional: código en un entorno aislado
  "themes": [{ "id": "mio", "name": "Mío", "base": "estudio", "dark": true,
               "vars": { "--signal": "#8b7bff", "--bg": "#14131a" } }],
  "scenes": [{ "id": "radio", "name": "Radio vieja", "effect": "radio", "pitch": 0,
               "voice": null, "denoise": null, "hotkey": "CommandOrControl+Alt+9" }]
}`;

  const SAMPLE = `// main.js: cambia a una voz al azar con un atajo y lo cuenta en un panel
const { ui } = VoiceLab;
let ultima = "ninguna";

function pintar() {
  ui.panel(ui.card("Voz aleatoria", [ui.text("Última: " + ultima)]));
}

await VoiceLab.hotkeys.register("CommandOrControl+Alt+R", async () => {
  const voces = await VoiceLab.voices.list();
  const v = voces[Math.floor(Math.random() * voces.length)];
  await VoiceLab.voices.select(v.id);
  ultima = v.name;
  pintar();
});
pintar();`;
</script>

<div class="guide">
  <section>
    <h2>Qué es un mod</h2>
    <p>
      Un mod es una carpeta con un archivo <span class="mono">mod.json</span> y, si hace falta, un <span class="mono">style.css</span> y un
      <span class="mono">main.js</span>. Puede añadir <b>temas de color</b>, <b>cambiar el aspecto</b> con CSS, <b>escenas</b> (voz + efecto en un clic, con atajo)
      y <b>programas propios</b> con paneles, botones, atajos y lectura del estado en vivo.
    </p>
    <p>
      Se crean aquí mismo (pestaña <b>Crear</b>) o a mano en la carpeta de mods (botón <b>Abrir carpeta</b>). Para compartirlos se exportan a un
      archivo <span class="mono">.vlmod</span>, que otra persona importa o pega.
    </p>
  </section>

  <section>
    <h2>mod.json</h2>
    <pre class="code mono">{MANIFEST}</pre>
    <p class="note">Los comentarios de arriba son solo para explicar: el archivo real es JSON puro, sin comentarios.</p>
  </section>

  <section>
    <h2>Permisos</h2>
    <p>El script solo puede usar lo que el mod declara y tú aceptas al activarlo. Si un mod pide más después de una actualización, vuelve a preguntarte.</p>
    <dl class="perms">
      {#each PERMISSIONS as p (p.id)}
        <dt class="mono">{p.id}</dt>
        <dd>{p.desc}</dd>
      {/each}
    </dl>
  </section>

  <section>
    <h2>Funciones del script</h2>
    <p>Todo cuelga de <span class="mono">VoiceLab</span>. Las funciones devuelven promesas: usa <span class="mono">await</span>. El código va en modo estricto y puede usar <span class="mono">await</span> en el nivel superior.</p>
    <div class="table" role="table">
      {#each API as [fn, perm, what] (fn)}
        <div class="row" role="row">
          <span class="mono fn">{fn}</span>
          <span class="mono perm">{perm}</span>
          <span class="what">{what}</span>
        </div>
      {/each}
    </div>
  </section>

  <section>
    <h2>Paneles y controles</h2>
    <p>El script no toca la pantalla: describe lo que quiere ver y VoiceLab lo dibuja con sus propios componentes. Para actualizar, vuelve a llamar a <span class="mono">ui.panel(...)</span>.</p>
    <div class="table" role="table">
      {#each WIDGETS as [fn, what] (fn)}
        <div class="row two" role="row"><span class="mono fn">{fn}</span><span class="what">{what}</span></div>
      {/each}
    </div>
  </section>

  <section>
    <h2>Ejemplo completo</h2>
    <pre class="code mono">{SAMPLE}</pre>
  </section>

  <section>
    <h2>Seguridad</h2>
    <ul>
      <li>El script corre aislado: no ve tus archivos ni la ventana de VoiceLab y no tiene acceso a internet.</li>
      <li>Cada llamada se comprueba contra los permisos que aceptaste; sin permiso, falla con un mensaje claro.</li>
      <li>Si un script se queda colgado, VoiceLab lo detiene. Tiene un límite de llamadas por segundo y de datos guardados.</li>
      <li>El CSS de un mod puede cambiar cómo se ve cualquier cosa, también esconder o imitar botones. Instala mods solo de gente que conozcas y mira su contenido antes (Editar).</li>
    </ul>
  </section>
</div>

<style>
  .guide {
    display: grid;
    gap: 26px;
    max-width: 820px;
  }
  section {
    display: grid;
    gap: 9px;
  }
  h2 {
    font-size: 16px;
  }
  p,
  li {
    color: var(--text-2);
    font-size: 13.5px;
    line-height: 1.55;
  }
  p b {
    color: var(--text);
    font-weight: 600;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 5px;
  }
  .note {
    font-size: 12px;
    color: var(--text-3);
  }
  .code {
    margin: 0;
    padding: 12px 14px;
    overflow-x: auto;
    font-size: 12.5px;
    line-height: 1.55;
    background: var(--lcd);
    color: var(--lcd-text);
    border: 1px solid var(--line);
    border-radius: var(--r);
    white-space: pre;
  }
  .perms {
    display: grid;
    grid-template-columns: 110px 1fr;
    gap: 6px 14px;
    margin: 0;
    font-size: 13px;
  }
  dt {
    color: var(--signal);
  }
  dd {
    margin: 0;
    color: var(--text-2);
  }
  .table {
    display: grid;
    border: 1px solid var(--line);
    border-radius: var(--r);
    overflow: hidden;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) 90px minmax(0, 1.4fr);
    gap: 12px;
    padding: 9px 12px;
    border-top: 1px solid var(--line);
    align-items: start;
  }
  .row:first-child {
    border-top: none;
  }
  .row.two {
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1.4fr);
  }
  .fn {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .perm {
    font-size: 11.5px;
    color: var(--signal);
  }
  .what {
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
