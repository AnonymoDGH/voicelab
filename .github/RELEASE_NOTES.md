Cambiador de voz con IA en tiempo real, solo con la CPU.

## Instalar

1. Instala [VB-Cable](https://vb-audio.com/Cable/) (gratis) y reinicia Windows.
2. Descarga **`VoiceLab_*_x64-setup.exe`** de abajo y ejecútalo.
   Windows puede avisar con SmartScreen porque el instalador aún no está firmado:
   pulsa *Más información → Ejecutar de todas formas*.
   **¿Ya tienes VoiceLab?** Dentro de la app, **Actualizar** hace todo solo; o ejecuta el
   instalador encima: detecta la instalación y la actualiza sin tocar tus voces ni tus ajustes.
3. Abre VoiceLab: la primera vez el asistente descarga los modelos de IA (~800 MB) desde este
   mismo release, mide tu PC y calibra el micrófono. Al actualizar no se vuelve a bajar nada.
4. Elige una voz, pulsa **EN VIVO** y en Discord/OBS elige **CABLE Output** como micrófono.

## Archivos

| Archivo | Qué es |
|---|---|
| `VoiceLab_*_x64-setup.exe` | Instalador de la app (Windows 10/11, x64) |
| `voicelab-cli-windows-x64.zip` | Línea de comandos `voicelab` con las voces incluidas |
| `*.onnx`, `manifest.json` | Modelos que la app descarga sola; no hace falta bajarlos a mano |

Con la línea de comandos: `voicelab download-models`, después `voicelab bench` y `voicelab run --voice carlos`.

## Cambios en esta versión

- **Configuración automática.** La primera vez (y cuando quieras, en **Ajustes → Configurar
  automáticamente**) VoiceLab mira tu PC y se deja listo: descarga los modelos, elige tu
  micrófono, comprueba VB-Cable, **mide qué modo aguanta tu procesador** (Ultra, Calidad o Rápido)
  y cuántos hilos usar, calibra la ganancia, la puerta de ruido y la reducción de ruido a tu
  habitación y te da consejos para tu equipo. `voicelab setup` hace el diagnóstico en la terminal.
- **Actualizar es solo actualizar.** Si ya tienes VoiceLab, la app avisa cuando hay una versión
  nueva y **Actualizar** descarga el instalador (comprueba su SHA-256), lo ejecuta con una barra
  de progreso y vuelve a abrir VoiceLab. Si ejecutas el instalador a mano también detecta la
  instalación existente y la reemplaza. Se conservan tus voces, ajustes y modelos, y quien ya
  tenía VoiceLab configurado no vuelve a pasar por el asistente.

## Qué incluye VoiceLab

- Conversión de voz en streaming con MeanVC2 sobre ONNX Runtime: modos Rápido (~225 ms), Calidad (~305 ms)
  y Ultra (~375 ms, 48 kHz).
- Clonado de voz desde un archivo o grabándote (10–20 s).
- 16 voces incluidas con retrato, efectos, reducción de ruido, seis temas y atajos globales.

Si algo falla, abre un issue con la salida de `voicelab devices` y `voicelab bench`.
