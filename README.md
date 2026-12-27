<p align="center">
  <img src="docs/images/banner.webp" alt="VoiceLab: tu voz, otra voz. Cambiador de voz con IA en tiempo real, solo con la CPU." width="100%">
</p>

<p align="center">
  <a href="https://github.com/AnonymoDGH/voicelab/actions/workflows/ci.yml"><img src="https://github.com/AnonymoDGH/voicelab/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/licencia-Apache--2.0-1f1d19" alt="Licencia Apache-2.0">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-1f1d19" alt="Windows 10 y 11">
  <img src="https://img.shields.io/badge/GPU-no%20necesaria-ff8a1f" alt="Sin GPU">
  <img src="https://img.shields.io/badge/hecho%20con-Rust%20%2B%20ONNX-1f1d19" alt="Rust y ONNX Runtime">
</p>

<p align="center">
  <a href="https://github.com/AnonymoDGH/voicelab/releases/latest"><b>Descargar para Windows</b></a> ·
  <a href="#empezar">Empezar</a> ·
  <a href="#escúchalo">Escúchalo</a> ·
  <a href="#temas">Temas</a> ·
  <a href="#rendimiento">Rendimiento</a> ·
  <a href="#cómo-funciona">Cómo funciona</a> ·
  <a href="#compilar">Compilar</a>
</p>

**VoiceLab** cambia tu voz por la de otra persona **mientras hablas**, usando solo el procesador.
Hablas por tu micrófono y en Discord, OBS o tu juego suenas con otra voz. Es una alternativa
abierta a Voicemod, en español y sin enviar nada a internet.

<p align="center">
  <img src="docs/images/app.webp" alt="VoiceLab en vivo con la voz Carlos: panel con botón EN VIVO, medidores LED y biblioteca de voces" width="100%">
</p>

## Qué hace

- **Voces clonadas, no filtros.** No es un pitch-shift con efectos: una red neuronal reconstruye tu
  voz con el timbre de otra persona y conserva lo que dices y cómo lo dices.
- **Clona cualquier voz con 10–20 segundos.** Desde un archivo o grabándote. No hay que entrenar nada.
- **Se configura solo.** La primera vez mira tu PC, baja los modelos, busca tu micrófono y VB-Cable,
  **mide qué modo aguanta tu procesador** (Ultra, Calidad o Rápido), calibra el volumen, la puerta
  de ruido y la reducción de ruido a tu habitación, y te da consejos para tu equipo.
- **Funciona en un i5 sin GPU.** Usa un solo hilo de CPU; hay margen de sobra para jugar o emitir.
- **Modo Ultra a 48 kHz.** Más pasos del modelo y una segunda red que reconstruye los agudos que
  faltan (de 16 a 48 kHz): sibilantes y aire, lo más parecido a una voz real.
- **Efectos y tono.** Robot, radio, demonio, ardilla, eco y cueva, encima de la voz IA o de la
  tuya, y tono de -12 a +12 semitonos. Con **Reducir ruido** (RNNoise) el teclado y el ventilador
  no llegan al modelo.
- **16 voces incluidas con retrato**, de licencia libre: 8 del corpus VCTK y 8 donadas por
  voluntarios (CC0), la mitad con acento hispano.
- **Sale como un micrófono más.** Con [VB-Cable](https://vb-audio.com/Cable/), cualquier programa la elige como micrófono.
- **Cambia de voz sin cortar.** `Ctrl+Alt+1`…`9` eligen voz desde cualquier app (`1`–`9` dentro de
  VoiceLab) y `Ctrl+Alt+V` alterna voz IA ↔ tu voz.
- **Privado.** Todo corre en tu PC. Cada voz es un archivo `.vlvoice` de 1 KB.

## Escúchalo

Una misma frase en español, convertida por el motor de VoiceLab (archivos de 12 s):

| | |
|---|---|
| Entrada | [original.wav](docs/audio/original.wav) (voz sintética generada con [pocket-tts](https://github.com/kyutai-labs/pocket-tts)) |
| Como **Carlos**, modo Calidad | [convertida-carlos.wav](docs/audio/convertida-carlos.wav) |
| Como **Lucía**, modo Rápido | [convertida-lucia.wav](docs/audio/convertida-lucia.wav) |
| Como **Valeria**, modo **Ultra** (48 kHz) | [ultra-valeria.wav](docs/audio/ultra-valeria.wav) |

## Empezar

1. Instala [VB-Cable](https://vb-audio.com/Cable/) (gratis) y reinicia Windows.
2. Descarga el instalador de la [última versión](https://github.com/AnonymoDGH/voicelab/releases/latest)
   y ábrelo. El **asistente de configuración** arranca solo (ver abajo).
3. Elige una voz, o clona la tuya en **Clonar**, y pulsa **EN VIVO**.
4. En Discord, OBS o tu juego elige **CABLE Output** como micrófono.

Para oírte mientras hablas, activa **Escucharme** con auriculares.

**Actualizar.** Si ya tienes VoiceLab, la app avisa de las versiones nuevas y **Actualizar** descarga
el instalador (verifica su SHA-256), lo ejecuta con una barra de progreso y la reabre. Ejecutar el
instalador a mano también detecta la instalación existente y la reemplaza. Tus voces, ajustes y
modelos viven en `%APPDATA%\VoiceLab`, así que se conservan.

### Configuración automática

<p align="center">
  <img src="docs/images/setup.webp" alt="Asistente de configuración: prueba de velocidad con Ultra recomendado, Calidad y Rápido con su carga medida" width="86%">
</p>

El asistente se abre la primera vez y cuando quieras desde **Ajustes → Configurar automáticamente**:

1. **Tu equipo.** Detecta procesador, núcleos y memoria, y descarga los modelos (~800 MB, una vez).
2. **Audio.** Elige tu micrófono (evita los de Bluetooth y los bucles como «CABLE Output») y
   comprueba que VB-Cable está instalado.
3. **Tu micrófono.** Dos mediciones de unos segundos, silencio y voz. Solo se mide el nivel, no se
   guarda audio. Con ellas ajusta la ganancia, el umbral de la puerta de ruido y si hace falta
   reducir ruido.
4. **Velocidad.** Prueba los modos compatibles con el presupuesto de hilos de tu CPU y mide el percentil 99,
   el máximo y cuántos bloques tardaron más de lo disponible. Recomienda el más realista (Ultra) o el más rápido que
   aguante **con margen** (por debajo del 60 % del tiempo del bloque, para que el juego o la
   llamada sigan fluidos) y, si hace falta, cuántos hilos usar. Puedes elegir otro.
5. **Listo.** Aplica todo y muestra consejos para tu PC: plan de energía del portátil, micrófono
   Bluetooth, poca memoria, qué desactivar en Discord, cómo arreglar un micrófono mudo, etc.
   Los consejos siguen en Ajustes.

Sin interfaz: `voicelab setup` hace lo mismo en la terminal (`--mic 3` calibra también el micrófono).

## Temas

Seis temas, con vista previa real en **Ajustes → Apariencia**. *Automático* sigue el modo claro u
oscuro de Windows.

<table>
  <tr>
    <td width="33%"><img src="docs/images/tema-estudio.webp" alt="Tema Estudio"><br><b>Estudio</b>: grafito cálido y ámbar</td>
    <td width="33%"><img src="docs/images/tema-papel.webp" alt="Tema Papel"><br><b>Papel</b>: claro, tinta y bermellón</td>
    <td width="33%"><img src="docs/images/tema-medianoche.webp" alt="Tema Medianoche"><br><b>Medianoche</b>: azul pizarra y cian</td>
  </tr>
  <tr>
    <td><img src="docs/images/tema-neon.webp" alt="Tema Neón"><br><b>Neón</b>: rosa eléctrico, para streaming</td>
    <td><img src="docs/images/tema-contraste.webp" alt="Tema Alto contraste"><br><b>Alto contraste</b>: máxima legibilidad</td>
    <td><img src="docs/images/ajustes.webp" alt="Selector de temas en Ajustes"><br><b>Ajustes</b>: elige el tuyo</td>
  </tr>
</table>

## Ajustes y mods

**Ajustes** tiene siete grupos: General, Apariencia (tema, color de acento, tamaño de la interfaz,
menos animación), Audio, Motor, Atajos (incluye silenciar y «Escucharme»), Datos (carpetas,
exportar, importar y restablecer) y Acerca de.

La pestaña **Mods** te deja ampliar VoiceLab tú mismo: temas, hojas de estilo, escenas con atajo
global (voz + tono + efecto en un clic) y scripts con su propio panel. Se crean en la app
(**Crear**), se importan (carpeta o archivo `.vlmod`) o se instalan desde la galería. Los scripts
corren aislados y solo hacen lo que concedes al activarlos. Guía en la propia pestaña; ejemplo
completo en [`mods/ejemplo-ia/`](mods/ejemplo-ia) y skill para IAs en
[`.claude/skills/voicelab-mods`](.claude/skills/voicelab-mods/SKILL.md).

## Clonar una voz

<img src="docs/images/clonar.webp" alt="Pantalla Clonar una voz con tres pasos: audio de referencia, nombre y permiso" width="100%">

Elige un audio de 10–20 s de una sola persona hablando (wav, mp3, flac u ogg), o grábate desde el
micrófono. VoiceLab calcula su **huella de voz** y la guarda como archivo `.vlvoice`. Las barras del
panel de la izquierda son esa huella dibujada: voces parecidas se parecen.

Cada voz tiene además su retrato: las incluidas, un personaje ilustrado (ficticio); las tuyas, la
foto que elijas al clonarla o después, con el botón de la cámara de su tarjeta. La foto también puede
sustituir a la ilustración de una voz incluida.

Solo con tu voz o con permiso de la persona; lee [Uso responsable](#uso-responsable).

## Rendimiento

### Para portátiles de dos núcleos

Empieza con **Calidad, un hilo**. El asistente reserva un núcleo físico cuando puede
y deja Ultra disponible en **Ajustes → Motor** si el presupuesto automático es de un hilo.
En modo manual, los tres modos respetan el número de hilos elegido.

- **Carga** indica la fracción del tiempo disponible que consumió el bloque más lento del
  último segundo. Incluye la entrada, el modelo, la extensión de Ultra, los efectos y
  las salidas. El contador de bloques fuera de plazo aparece al pasar el puntero sobre el
  porcentaje. El búfer puede absorber un pico ocasional.
- La latencia estimada incluye los retardos de remuestreo, reducción de ruido y tono.
  El controlador y los dispositivos añaden sus propios búferes.
- Después de un segundo por debajo del umbral, con la puerta cerrada, la IA descansa.
  El micrófono sigue activo y el motor conserva el contexto para reanudar la conversión.
  Si desactivas la puerta de ruido, la inferencia se mantiene activa.
- Al convertir archivos, el motor completa el último bloque. Ultra reconstruye los
  agudos en lotes de un segundo para limitar la memoria temporal. La cuantización
  dinámica puede producir pequeñas diferencias frente a procesar todo el archivo de una vez.
- La exportación compacta los grafos DiT en FP32 antes de validarlos. Puedes seleccionar
  una carpeta de modelos completa con la variable de entorno `VOICELAB_MODELS`.
  Los modelos de la versión 0.3.0 siguen siendo compatibles.

### Referencia de la versión 0.3.0 original

Medido con `voicelab bench` (1 hilo de CPU, Intel Xeon a 2.1 GHz, más lento por núcleo que un i5
de escritorio actual):

| Modo | Bloque | Latencia del modelo¹ | Tiempo por bloque (p50 / p99) | RTF² |
|---|---|---|---|---|
| **Rápido** | 80 ms | ~225 ms | 20 / 24 ms | 0.25 |
| **Calidad** | 160 ms | ~305 ms | 18 / 30 ms | 0.12 |
| **Ultra** (2 hilos) | 160 ms | ~375 ms | 66 / 107 ms | 0.46 |

¹ Algoritmo más margen de búfer. El driver de audio suma unos 10–30 ms. En los silencios la salida
descarta el búfer que no ha hecho falta, así que la latencia real baja sola hasta unos 12 ms de margen.
² Tiempo de cálculo dividido entre la duración del audio. Por debajo de 1 hay tiempo real; 0.25 deja el 75 % de margen.

En nuestras pruebas, Whisper reconoce igual que en el original el 94–100 % de las palabras del
español convertido. Comprueba tu PC:

```sh
voicelab bench
```

## Cómo funciona

```mermaid
flowchart LR
    mic([Micrófono]) --> rn[Reducir ruido<br/>RNNoise]
    rn --> rs[Remuestreo a 16 kHz]
    rs --> fb[Fbank Kaldi]
    fb --> asr[Fast-U2++<br/>qué dices]
    asr --> dit[DiT mean-flow<br/>2 o 4 pasos · KV-cache]
    dit --> voc[Vocos + iSTFT]
    voc --> gate[Puerta de ruido]
    gate --> bwe[Ultra: AP-BWE<br/>16 → 48 kHz]
    bwe --> fx[Tono y efectos]
    fx --> cable([VB-Cable<br/>CABLE Output])
    ref([Audio de referencia<br/>10–20 s]) --> spk[WavLM + ECAPA]
    spk --> print[(Huella de voz<br/>.vlvoice)]
    print --> gtm[Memoria de timbre]
    gtm --> dit
```

- **Modelo:** [MeanVC2](https://github.com/ASLP-lab/MeanVC2) (Apache-2.0) exportado a ONNX. El DiT
  tiene 18 M parámetros y hace los dos pasos de *mean flow* en un solo grafo con KV-cache de tamaño
  fijo. Corre con ONNX Runtime desde Rust, unas 3 veces más rápido que PyTorch en CPU.
- **Ultra:** 4 pasos de *mean flow* (PESQ estimado +0,3 frente a 2, misma similitud de voz) y
  [AP-BWE](https://github.com/yxlu-0102/AP-BWE) (MIT) en int8, que predice el espectro de 8 a
  24 kHz. Se procesa por bloques con 27 tramas de contexto a cada lado: el resultado es el mismo
  que con la frase entera, a cambio de 50 ms más de latencia.
- **Audio:** `cpal` (WASAPI en Windows), buffers sin bloqueos (`rtrb`) y el modelo en su propio
  hilo. Compensa la deriva de reloj entre el micrófono y la salida.
- **Paridad verificada:** cada grafo ONNX se compara con PyTorch y el motor Rust con la
  especificación Python, etapa por etapa (SNR de salida de 76–80 dB).
- **Interfaz:** Tauri 2 + Svelte 5.
- **Inspiración:** [pocket-tts](https://github.com/kyutai-labs/pocket-tts) de Kyutai: CPU primero,
  estados de voz precalculados en archivos y modelos que se descargan en el primer arranque.

## Línea de comandos

```sh
voicelab download-models                          # modelos de IA (~800 MB, una vez)
voicelab devices                                  # micrófonos y salidas (marca VB-Cable)
voicelab bench                                    # ¿llega tu CPU a tiempo real?
voicelab setup                                    # configuración automática: modo recomendado y consejos
voicelab run --voice carlos                       # micrófono -> voz IA -> VB-Cable
voicelab run --voice carlos --monitor "Auriculares"
voicelab convert entrada.wav salida.wav --voice lucia
voicelab convert entrada.wav salida.wav --voice valeria --variant ultra   # 48 kHz
voicelab clone-voice referencia.mp3 --name "Mi voz"
voicelab voices
```

## Compilar

Requisitos: Rust estable y Node 20 o superior. En Linux también `libasound2-dev` y las
[dependencias de Tauri](https://v2.tauri.app/start/prerequisites/).

Para publicar una versión, sube la versión en `Cargo.toml` y crea un tag `vX.Y.Z` (o haz push de un
commit que contenga `[release]`): el workflow [Release](.github/workflows/release.yml) exporta los
modelos, compila el instalador en Windows y sube todo al release.

```sh
# Motor y CLI
cargo build --release -p voicelab-cli
cargo test -p voicelab-core          # los tests del modelo necesitan VOICELAB_MODELS

# App de escritorio
cd app
npm ci
npm run tauri build                  # en Windows genera el instalador NSIS
npm run screenshots                  # regenera las imágenes de este README
npm run portraits                    # regenera los retratos de las voces incluidas
```

<details>
<summary><b>Regenerar los modelos ONNX</b> (opcional)</summary>

```sh
cd tools/export
uv run python download.py                         # checkpoints de MeanVC2, WavLM y AP-BWE
uv run python export_onnx.py --out ../../models   # exporta y verifica contra PyTorch
uv run python quantize.py --models ../../models   # encoder de voz y AP-BWE en int8
uv run python make_golden.py --source voz.wav --target ref.wav
uv run python make_voices.py
```

</details>

### Estructura

```
crates/voicelab-core   motor: DSP, pipeline streaming sobre ONNX, audio en tiempo real, voces
crates/voicelab-cli    binario `voicelab`
app/                   app de escritorio (Tauri + Svelte); app/media y app/scripts generan las imágenes
tools/export/          MeanVC2 -> ONNX, fixtures golden y voces incluidas (solo desarrollo)
tests/fixtures/        tensores de referencia para los tests de paridad
voices/                voces incluidas (.vlvoice) y sus retratos (.svg)
docs/                  imágenes y audios de este README
```

## Uso responsable

Clona solo tu voz o la de personas que te hayan dado permiso. No uses VoiceLab para suplantar a
nadie, estafar ni engañar. La app pide confirmarlo antes de crear cada voz.

## Créditos y licencia

VoiceLab se publica con licencia **Apache-2.0**. Se apoya en MeanVC2 (ASLP-lab), Fast-U2++/WeNet,
Vocos, WavLM (Microsoft), AP-BWE, RNNoise, el corpus VCTK (CSTR, Universidad de Edimburgo), las
voces donadas al Unmute Voice Donation Project (Kyutai), las ilustraciones Notionists y las
tipografías Geist.
Licencias y atribuciones en [THIRD_PARTY.md](THIRD_PARTY.md) y [NOTICE](NOTICE).
