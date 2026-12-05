# BranFlow

**Website:** [www.branflow.com](https://www.branflow.com) · **Downloads:** [GitHub Releases](https://github.com/artdomg/branflow/releases)

A local-first desktop app built with **Tauri v2**, **React**, **TypeScript**, and **SQLite (FTS5)** to capture, transcribe, and turn calls from **Google Meet, Zoom, Microsoft Teams, Slack**, and other apps into structured notes and trackable tickets — directly on your Mac.

## Key Features

- **Native macOS audio capture (no virtual audio drivers):** On macOS 14.2+, uses Apple's **Core Audio Process Tap** (`AudioHardwareCreateProcessTap`) to capture system call audio while capturing your microphone on an independent channel.
- **Two-tier local speaker diarization:**
  1. **Physical channel separation:** Audio from your microphone is attributed to your local profile (`You`), with echo-bleed suppression when using speakers.
  2. **Acoustic clustering for remote participants:** Extracts 52-D MFCC, fundamental frequency (F0 pitch), and spectral features in Rust to dynamically separate remote voices (`Speaker 1`, `Speaker 2`…). Rename speakers, reassign turns, or merge profiles in one click.
- **100% local Whisper transcription (Metal GPU):** Built-in model manager for Apple Silicon Metal-accelerated GGML models (`Tiny`, `Base`, `Small`, `Large v3 Turbo Q5`) with per-recording language overrides.
- **Local AI CLIs with live configuration & verification:** Use your locally signed-in AI CLIs with no manual API keys required — **Claude Code (`claude`)**, **Codex CLI (`codex`)**, **Antigravity (`agy`)**, **OpenCode (`opencode`)**, and **Gemini CLI (`gemini`)** — alongside the built-in offline engine, **Ollama**, or any **OpenAI-compatible API**. Configure custom paths, models, and extra flags, and run live health checks directly in **Settings → AI & CLIs**.
- **Enhanced notes & Ask:** Take rough notes during a call and blend them with the speaker-attributed transcript using templates (*Executive summary*, *1:1 meeting*, *Discovery & sales*, *Daily / Standup*, *Tech & product design*), or ask questions across the call.
- **Action Items workspace, bulk actions & ticket creation (GitHub & Linear):**
  - Analyzes the full conversation to intelligently **split** multi-task dialogues into atomic items and **group** related turns, with interactive **Split**, **Merge**, clickable transcript citations, and **bulk actions** (select all, Shift+Click range selection, bulk approve, assign, set priority, add labels, merge, delete, and batch ticket creation).
  - Bind each conversation to any **GitHub** repository or **Linear** team/project using local CLIs (`gh`, `orca linear`) or **MCP** servers (including the official Linear MCP) with an extensible provider architecture ready for future trackers.
- **Menu bar tray & calendar meeting detection:**
  - Closing the main window sends BranFlow to the macOS menu bar tray so background monitoring stays active.
  - Connects natively to **macOS Calendar (EventKit)** (automatically syncing iCloud, Google Calendar, and Exchange accounts) plus optional `.ics` feeds, and displays a lightweight, always-on-top floating prompt before a meeting starts that **auto-dismisses** if unanswered.
- **Local SQLite storage + FTS5 search & ES/EN UI:** All meetings, notes, transcripts, speaker profiles, and action items stay on your device (`~/Library/Application Support/com.branflow.app/branflow.sqlite`), with full English and Spanish interface localization.

## Requirements (macOS)

- macOS 14.2 or later (Apple Silicon recommended for Metal-accelerated Whisper)
- Node.js 20+ and `pnpm`
- Rust (`cargo` / `rustc`) and Xcode Command Line Tools (`cmake`)
- Optional: `ffmpeg` (for importing external `.mp3`, `.m4a`, or `.ogg` recordings)
- Optional: `gh` CLI (for GitHub), `npx` / `orca linear` (for Linear), and any local AI CLI (`claude`, `codex`, `agy`, `opencode`, `gemini`)

## Development

```bash
pnpm install
pnpm tauri dev
```

When starting your first recording on macOS, the system will request permission for:
1. **Microphone** (to transcribe your voice as `You`).
2. **System Audio Recording** (*System Audio Recording Only* — no screen recording or BlackHole required).
3. **Calendar** (optional, in **Settings → Calendar**, to detect upcoming meetings and show the floating recording prompt).

Open **Settings → Local Whisper** to download a model (e.g., `Whisper Base`, 148 MB) for real-time offline transcription.

## Build Desktop App (.app / .dmg)

```bash
pnpm tauri build
```

## Tests

```bash
# Rust unit tests (SQLite FTS5, bulk action items, diarization, AI CLI runners, ICS/calendar detection)
cargo test --manifest-path src-tauri/Cargo.toml

# TypeScript type-check and React production build
pnpm build
```
