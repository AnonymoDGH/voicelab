// Ejemplo para IAs. Corre en un Web Worker aislado: sin DOM, sin red, sin `window`.
// Solo existe `VoiceLab`. Cada llamada es asíncrona y exige el permiso en mod.json.
// Es un script async: puedes usar `await` arriba del todo. Los errores salen en «Registro».
const { ui } = VoiceLab;

// ---- Memoria propia (siempre permitida, máx. ~200 KB, sobrevive a reinicios) ----
let usos = (await VoiceLab.storage.get("usos")) ?? 0;
usos += 1;
await VoiceLab.storage.set("usos", usos);

// ---- Estado compartido entre eventos y dibujo ----
let estado = null; // último "status"
let voz = null; // voz actual, o null
let fx = await VoiceLab.fx.get(); // { pitch, effect, denoise }  (permiso: effects)

// -60 dB (silencio) .. 0 dB (máximo) -> 0 .. 1, que es lo que pide ui.meter
const nivel = (db) => Math.max(0, Math.min(1, (db + 60) / 60));
const tono = (db) => (db > -3 ? "bad" : db > -12 ? "warn" : "ok");

// ---- Atajo global (permiso: hotkeys). Devuelve una función para quitarlo ----
await VoiceLab.hotkeys.register("CommandOrControl+Alt+M", async () => {
  const s = await VoiceLab.engine.status(); // permiso: status
  await VoiceLab.engine.setMuted(!s.muted); // permiso: engine
  VoiceLab.notify(s.muted ? "Micrófono activo" : "Silenciado");
});

// ---- Dibujo: se vuelve a llamar con un árbol nuevo cada vez que algo cambia ----
// Los callbacks (onClick, onChange) se pasan como funciones normales.
function dibujar() {
  const s = estado;
  ui.panel(
    ui.column([
      ui.heading("Ejemplo para IAs"),
      ui.text(`Has abierto este mod ${usos} ${usos === 1 ? "vez" : "veces"}.`, "muted"),
      ui.card("Niveles", [
        ui.meter(nivel(s?.input_db ?? -100), { label: "Entrada", tone: tono(s?.input_db ?? -100) }),
        ui.meter(nivel(s?.output_db ?? -100), { label: "Salida", tone: tono(s?.output_db ?? -100) }),
        ui.text(s ? `CPU ${s.cpu} %  ·  Latencia ${s.latency_ms} ms` : "Motor detenido", "mono"),
      ]),
      ui.card("Voz y efecto", [
        ui.text(voz ? `Voz: ${voz.name}` : "Sin voz elegida", "muted"),
        ui.slider("Tono", fx.pitch, async (v) => { fx = { ...fx, pitch: v }; await VoiceLab.fx.set({ pitch: v }); dibujar(); }, { min: -12, max: 12, step: 1, unit: "st" }),
        ui.toggle("Reducir ruido", fx.denoise, async (v) => { fx = { ...fx, denoise: v }; await VoiceLab.fx.set({ denoise: v }); dibujar(); }),
        ui.row([
          ui.button("Limpio", async () => { await VoiceLab.fx.set({ effect: "none" }); }),
          ui.button("Robot", async () => { await VoiceLab.fx.set({ effect: "robot" }); }, { primary: true }),
        ]),
      ]),
      ui.divider(),
      ui.button(s?.running ? "Detener" : "Empezar", () => (s?.running ? VoiceLab.engine.stop() : VoiceLab.engine.start())),
    ]),
  );
  // También puedes poner widgets en la columna izquierda (Voces) con ui.deck(...):
  ui.deck(ui.card("Ejemplo IA", [ui.text(s?.running ? "En vivo" : "Apagado", s?.running ? "ok" : "muted")]));
}

// ---- Eventos: "voice" (permiso voices), "status" y "power" (permiso status) ----
// Cada suscripción envía el estado actual de inmediato. `on` devuelve una función para dejar de escuchar.
VoiceLab.on("status", (s) => { estado = s; dibujar(); });
VoiceLab.on("voice", (v) => { voz = v; dibujar(); });

dibujar();
VoiceLab.log("Listo. Info de la app:", await VoiceLab.app.info());
