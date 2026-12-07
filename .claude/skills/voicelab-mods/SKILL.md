---
name: voicelab-mods
description: Crea, edita o revisa mods de VoiceLab (temas, estilos CSS, escenas con atajo y scripts con panel). Úsalo cuando el usuario pida un mod, un tema, una escena, un atajo o una extensión para VoiceLab, o un archivo .vlmod / mod.json.
---

# Mods de VoiceLab

Un mod añade cosas a VoiceLab sin tocar su código. El usuario lo importa en **Mods → Mis mods → Importar** (carpeta o `.vlmod`) o lo pega en **Crear**. Referencia completa y funcionando: `mods/ejemplo-ia/` (copia esa carpeta y cambia lo que haga falta). Las pruebas `cargo test -p voicelab-app mods::` validan esa carpeta.

## Flujo

1. Pregunta solo lo imprescindible; si no, elige valores razonables.
2. Crea la carpeta `<id>/` con `mod.json` y, solo si hacen falta, `style.css` y/o `main.js`.
3. Pide **solo los permisos que usa el script** (cada llamada sin permiso falla con error).
4. Entrega la carpeta y, si el usuario quiere un solo archivo, un `.vlmod`.
5. Textos de interfaz en español, breves.

## Formato

Carpeta `<datos>/mods/<id>/`: `mod.json` + archivos opcionales. Límites: ≤16 archivos, 512 KB por archivo, 1 MB en total; nombres `[A-Za-z0-9._-]` (máx. 64, sin carpetas, sin empezar por `.`); extensiones `css js json txt md`.

`.vlmod` = un JSON: `{ "vlmod": 1, "manifest": { ...mod.json... }, "files": { "style.css": "texto", "main.js": "texto" } }`. `files` no incluye `mod.json`.

### mod.json

```json
{
  "id": "mi-mod",            // ^[a-z0-9][a-z0-9-]{0,39}$ y igual al nombre de la carpeta
  "name": "Mi mod",          // ≤60 letras, sin < >
  "version": "1.0.0",
  "author": "Yo",
  "description": "≤400 letras",
  "permissions": ["voices"], // ver abajo
  "style": "style.css",      // opcional, debe acabar en .css
  "script": "main.js",       // opcional, debe acabar en .js
  "themes": [],
  "scenes": []
}
```

**themes** (máx. 8): `{ id, name, hint, base, dark, vars }`. `base` ∈ `estudio|papel|medianoche|neon|contraste` (rellena lo que no definas). `vars`: máx. 60, nombres `--[A-Za-z0-9-]`, valores ≤120 caracteres sin `; { } < > \ " ' @` y sin `url(`, `image(`, `image-set(`, `expression`, `import`, `src(`. Variables útiles: `--bg --surface --surface-2 --surface-3 --line --line-strong --text --text-2 --text-3 --signal --signal-ink --signal-soft --signal-line --glow`. `color-mix(in srgb, …)` y `var(--x)` sirven. Copia las del ejemplo.

**scenes** (máx. 24): `{ id, name, voice?, pitch?, effect?, denoise?, hotkey? }`. `pitch` −12..12; `effect` ∈ `none|robot|radio|demon|chipmunk|echo|cave`; `voice` = id de voz; `hotkey` tipo `CommandOrControl+Alt+1` (solo letras, números y `+`). Las escenas no necesitan permisos ni script. Evita atajos que ya usa la app: Ctrl+Alt+V (voz IA) y Ctrl+Alt+1..9 (voces); si dos mods piden el mismo atajo, gana el primero.

### Permisos

`voices` (listar/cambiar voz) · `effects` (tono, efecto, denoise) · `engine` (encender/apagar, silenciar, escucharme) · `status` (niveles, CPU, latencia) · `hotkeys` (atajos globales) · `ui` (panel y widgets) · `appearance` (tema y variables). Siempre permitido: `notify`, `log`, `storage`, `app.info`. El usuario concede los permisos al activar el mod.

## Script (`main.js`)

Corre en un Web Worker aislado: sin DOM, `window`, `fetch`, XHR, WebSocket ni red; modo estricto; `await` de nivel superior permitido; errores y `VoiceLab.log` aparecen en «Registro». Si el script se queda sin responder más de ~6 s, se mata. Límite: 300 llamadas/s. Todo es asíncrono (`await`).

```js
VoiceLab.log(...)                       VoiceLab.notify("texto", { bad: true })
await VoiceLab.app.info()               // { version, theme, mod }
VoiceLab.on("voice"|"status"|"power", cb) -> quitar()   // manda el estado al suscribirse
await VoiceLab.storage.get(k) / .set(k, v) / .remove(k) // JSON, ~200 KB
await VoiceLab.voices.list() / .current() / .select(id) // voz: { id, name, description, builtin }
await VoiceLab.fx.get() / .set({ pitch, effect, denoise })
await VoiceLab.engine.status() / .start() / .stop() / .setEnabled(b) / .setMuted(b) / .setMonitor(b)
  // status: { running, enabled, muted, input_db, output_db, cpu, latency_ms, gate_open }
await VoiceLab.hotkeys.register("CommandOrControl+Alt+R", cb) -> quitar()
await VoiceLab.theme.list() / .set(id) / .vars({ "--signal": "#ff4fa3" }) / .reset()
```

### Interfaz

`ui.panel(árbol)` dibuja una página en la pestaña del mod; `ui.deck(árbol)` un bloque en la columna izquierda de Voces; `null` lo quita. Vuelve a llamarlas con un árbol nuevo para actualizar. Widgets (máx. 300 nodos, 8 de profundidad): `ui.text(texto, tono)` · `ui.heading(texto)` · `ui.button(label, onClick, {primary})` · `ui.toggle(label, valor, onChange)` · `ui.slider(label, valor, onChange, {min,max,step,unit})` · `ui.select(label, valor, [{value,label}], onChange)` · `ui.input(label, valor, onChange, {placeholder})` · `ui.meter(0..1, {label, tone})` · `ui.row([…])` · `ui.column([…])` · `ui.card(título, [...])` · `ui.divider()`. Tonos: `muted ok warn bad mono`. Los widgets no guardan estado: actualiza tu variable y vuelve a dibujar.

## Errores típicos

- `id` distinto del nombre de carpeta, o con mayúsculas/espacios.
- Usar `fetch`, `document`, `window`, `import` o `require` (no existen).
- Usar una API sin su permiso en `permissions`.
- `style`/`script` apuntando a un archivo que no está en la carpeta o `files`.
- Variables CSS con `url(...)`, comillas o `;`.
- Olvidar el `await` en `register`/`select`.

## Comprobar

`cargo test -p voicelab-app mods::` (formato y límites). En la app: importar, activar, revisar «Registro» del mod.
