Cambiador de voz con IA en tiempo real, solo con la CPU.

## Instalar

1. Instala [VB-Cable](https://vb-audio.com/Cable/) (gratis) y reinicia Windows.
2. Descarga **`VoiceLab_*_x64-setup.exe`** de abajo y ejecútalo.
   Windows puede avisar con SmartScreen porque el instalador aún no está firmado:
   pulsa *Más información → Ejecutar de todas formas*.
   **¿Ya tienes VoiceLab?** Dentro de la app, **Actualizar** hace todo solo; o ejecuta el
   instalador encima: detecta la instalación y la actualiza sin tocar tus voces ni tus ajustes.
3. Abre VoiceLab: la primera vez el asistente descarga los modelos de IA (~720 MB) desde este
   mismo release, mide tu PC y calibra el micrófono. Si actualizas, los modelos anteriores siguen siendo compatibles.
4. Elige una voz, pulsa **EN VIVO** y en Discord/OBS elige **CABLE Output** como micrófono.

## Archivos

| Archivo | Qué es |
|---|---|
| `VoiceLab_*_x64-setup.exe` | Instalador de la app (Windows 10/11, x64) |
| `voicelab-cli-windows-x64.zip` | Línea de comandos `voicelab` con las voces incluidas |
| `*.onnx`, `manifest.json` | Modelos que la app descarga sola; no hace falta bajarlos a mano |

Con la línea de comandos: `voicelab download-models`, después `voicelab bench` y `voicelab run --voice carlos`.

## Cambios en la versión 0.3.1

- **Menos trabajo en silencio.** La IA descansa cuando la puerta lleva cerrada y el nivel se mantiene bajo. El motor conserva el contexto para reanudar la voz y reutiliza memoria entre bloques.
- **Portátiles de dos núcleos.** El asistente reserva un núcleo cuando puede. Ultra queda disponible en Ajustes y respeta el número de hilos elegido.
- **Carga y latencia.** La carga incluye la reducción de ruido, Ultra, los efectos y las salidas. La prueba indica el tiempo máximo y los bloques fuera de plazo.
- **Archivos completos.** Se conserva el final de las grabaciones. La extensión a 48 kHz procesa lotes de un segundo para reducir el uso de memoria.
- **Modelos más pequeños.** Los nuevos grafos DiT conservan la precisión FP32.
- **Inicio de audio.** Se comprueba que los dispositivos arranquen y se liberan si falla el inicio del motor.

Si encuentras un problema, abre un issue con la salida de `voicelab devices` y `voicelab bench`.
