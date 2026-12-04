# BranFlow

Aplicacion de escritorio local inspirada en [Granola](https://www.granola.ai), construida con **Tauri v2**, **React**, **TypeScript** y **SQLite (FTS5)** para tomar notas de tus llamadas de **Google Meet, Zoom, Microsoft Teams, Slack** y otras apps **sin unir bots** a la reunion.

## Caracteristicas principales

- **Sin bots ni drivers virtuales:** En macOS 14.2+, utiliza la API nativa **Core Audio Process Tap** (`AudioHardwareCreateProcessTap`) para capturar directamente el audio del sistema mientras captura tu microfono en paralelo en un canal independiente.
- **Diferenciacion automatica de hablantes (2 niveles):**
  1. **Separacion por canal fisico:** Todo lo que entra por tu microfono se atribuye a tu perfil local (`Tú`), con supresion de eco/sangrado cuando usas altavoces.
  2. **Huella acustica local para participantes remotos:** Extrae caracteristicas MFCC + frecuencia fundamental (pitch F0) + perfil espectral directamente en Rust y agrupa dinamicamente las voces remotas (`Participante 1`, `Participante 2`...). Puedes renombrar hablantes, reasignar turnos o fusionar perfiles en un clic.
- **Transcripcion 100% local con Whisper (Metal GPU):** Incluye gestor integrado para descargar modelos GGML (`Tiny`, `Base`, `Small`, `Large v3 Turbo Q5`) acelerados por Apple Silicon Metal.
- **Notas estilo Granola ("Mejorar notas"):** Escribe apuntes rapidos durante la llamada y combinalos con la transcripcion atribuida por hablante usando plantillas (*Resumen ejecutivo*, *1:1*, *Descubrimiento y ventas*, *Daily / Standup*, *Diseno tecnico*). Incluye motor local integrado sin servidor y soporte opcional para **Ollama / LM Studio** (`http://localhost:11434/v1`).
- **Base de datos SQLite local + busqueda instantanea FTS5:** Todas las llamadas, notas, hablantes, transcripciones y perfiles acusticos viven unicamente en tu equipo (`~/Library/Application Support/com.branflow.app/branflow.sqlite`).
- **Deteccion de llamadas activas e importacion de audio:** Detecta cuando Zoom, Google Meet (Chrome/Arc/Safari/Brave), Teams o Slack tienen audio activo, y permite importar grabaciones `.wav`, `.mp3`, `.m4a` para transcribirlas y separar hablantes localmente.

## Requisitos (macOS)

- macOS 14.2 o superior (recomendado Apple Silicon para aceleracion Metal en Whisper)
- Node.js 20+ y `pnpm`
- Rust (`cargo` / `rustc`) y Xcode Command Line Tools (`cmake`)
- Opcional: `ffmpeg` (para importar archivos `.mp3`/`.m4a`/`.ogg` externos)

## Ejecutar en modo desarrollo

```bash
pnpm install
pnpm tauri dev
```

Al iniciar la primera grabacion en macOS, el sistema solicitara permisos para:
1. **Microfono** (para transcribir tu voz como `Tú`).
2. **Audio del sistema** (*Solo grabacion de audio del sistema*, sin necesidad de compartir pantalla ni instalar BlackHole).

Dentro de **Ajustes > Whisper local**, descarga un modelo (por ejemplo `Whisper Base`, 148 MB) para habilitar la transcripcion offline en tiempo real.

## Compilar aplicacion de escritorio (.app / .dmg)

```bash
pnpm tauri build
```

## Pruebas

```bash
# Pruebas unitarias en Rust (SQLite FTS5, fusion de hablantes y diarizacion acustica)
cargo test --manifest-path src-tauri/Cargo.toml

# Verificacion de tipos y build de produccion React
pnpm build
```
