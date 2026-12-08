# BranFlow — Product Specifications

Living specification of all shipped features in **BranFlow**. Keep this document updated whenever features are added or changed.

---

## 1. Audio Capture & Active Call Detection
- **Native macOS system audio + microphone capture:** Simultaneously captures system call audio (Core Audio Process Tap on macOS 14.2+) and local microphone input on separate channels, with no virtual audio drivers required. Dynamically tracks the aggregate device's live sample rate and PCM format (including 24 kHz / 16 kHz Bluetooth HFP modes such as AirPods), handles bidirectional audio interfaces cleanly, and automatically reconnects both system audio and microphone streams on mid-call device or sample-rate switches.
- **Anti-aliased continuous resampling:** Stateful polyphase Blackman-windowed sinc resampling to 16 kHz mono eliminates aliasing distortion and packet-boundary clicks across arbitrary callback sizes and sample rates (16 / 24 / 44.1 / 48 / 96 kHz).
- **Active call detection:** Detects active audio from common conferencing apps (Zoom, Google Meet in Chrome/Arc/Safari/Brave, Microsoft Teams, Slack) and offers one-click recording from the sidebar.
- **Audio import:** Imports local `.wav`, `.mp3`, `.m4a`, `.aac`, `.ogg`, `.flac`, and `.webm` files into any meeting for offline transcription and speaker separation.
- **Independent microphone mute (`⌘⇧M`):** Mute only your local microphone from the floating dock or the menu bar tray while continuing to record and transcribe remote call audio.
- **Personal voiceprint filter ("Only my voice") & utterance-level proximity gate:** One-click 6-second voice calibration in **Settings → Audio & voices** verifies local mic utterances against your enrolled acoustic voiceprint (recording the calibrated microphone name, automatically relaxing when switching microphones, and triggering a safety bypass with user notice if 5 consecutive turns are rejected) plus an optional utterance-level proximity threshold.
- **Headphone-aware echo suppression & live health alerts:** Automatically disables speaker-to-mic bleed gating when Bluetooth or wired headphones are active, surfaces Whisper/audio/permission warnings directly in the UI, logs diagnostics to `branflow.log`, drains queued chunks asynchronously on Stop (showing *"Finalizing…"*), and flushes active recordings cleanly on `Cmd+Q` / Dock quit.
- **Optional WAV archival:** Disabled by default to save disk space; configurable in Settings.

## 2. Local Transcription & Speaker Diarization
- **Local Whisper (Metal GPU + Flash Attention) with Silero VAD & BeamSearch:** Built-in model download manager (`Tiny`, `Base`, `Small`, `Large v3 Turbo Q5`, `Large v3 Turbo Q8`, `Large v3 Full Q5`, and `Large v3 Full F16`) with automatic hardware-aware model recommendation based on each Mac's chip and memory (`Apple Silicon` vs. Intel and RAM tier), running offline with Apple Silicon Metal + Flash Attention acceleration. Automatically caches the lightweight Silero neural VAD model (`~885 KB`) to strip non-speech noise/silence before decoding, paired with DC offset removal, 80 Hz high-pass filtering, click-resistant percentile loudness normalization, overlapping long-turn segmentation (avoiding mid-word cuts), `BeamSearch` decoding, calibrated `no_speech_prob` / confidence filtering, and dominant-repetition hallucination rejection.
- **Custom glossary & high-confidence rolling context:** Optional custom vocabulary (names, products, technical jargon) in **Settings → Local Whisper** conditions live Whisper decoding alongside the meeting title and per-channel high-confidence transcript context.
- **AI transcript post-processing with lossless version history:** One-click **Clean up** action (in the post-recording bar and Transcript drawer, plus optional auto-clean on recording stop) uses the active AI CLI/LLM to fix phonetic ASR errors, Spanglish/technical terms, and punctuation—or remove short noise hallucinations (with safety guardrails preventing deletion of substantial spoken turns)—while permanently preserving the original raw transcript in SQLite. Switch non-destructively between **Cleaned**, **Compare** (inline diff), and **Original** views, restore individual turns, or undo the full cleanup in one click.
- **Per-recording language override:** Default transcription language in Settings (`es`, `en`, `auto`, `pt`, `fr`, `de`, `it`) plus an individual language selector on every meeting (updates live even mid-recording).
- **Two-tier speaker diarization:**
  - Physical channel separation assigns microphone audio to the local user profile with speaker bleed/echo suppression.
  - Online acoustic clustering separates remote speakers automatically.
- **Speaker & transcript management:** Rename speakers, change colors, merge duplicate speaker profiles, reassign individual transcript turns, edit transcript text inline, delete unwanted transcript turns, filter by speaker/keyword, and insert quotes into notes.

## 3. Notes Workspace, Enhancement & Ask
- **Four primary document views:** `My notes`, `Enhanced`, `Action Items (N)`, and `Split` (side-by-side raw + enhanced).
- **Note enhancement templates:** Blends handwritten notes with the speaker-attributed transcript using built-in templates (*Executive summary*, *1:1 meeting*, *Discovery & sales*, *Daily / Standup*, *Tech & product design*).
- **Interactive Markdown & export:** Toggle checkboxes directly in rendered enhanced notes, edit raw Markdown, copy Markdown to clipboard, or download as `.md`.
- **Ask panel:** Conversational Q&A over the current meeting's notes and transcript with suggested prompts.
- **Floating bottom dock:** Quick access to **Record / Pause / Stop** (with live mic/system level meters), **Extract actions**, template selector, and **Enhance notes**.

## 4. Action Items, Bulk Triage & Ticket Creation
- **Conversation-level intelligent extraction & relevance filtering:** Analyzes the full transcript and notes to consolidate extended multi-minute discussions about the same feature, bug, or deliverable into **one cohesive ticket** (with sub-steps and acceptance criteria captured inside its Markdown description instead of over-fragmenting into micro-tasks), splitting only genuinely independent deliverables. Supports both a **standing default focus context** in **Settings → AI & CLIs** and an inline **per-extraction focus context** bar in the Action Items toolbar to filter out irrelevant tasks, plus defaults to the **transcript's spoken language** with an inline language override selector.
- **Center-stage Action Items workspace:**
  - Status filters (`All`, `To review`, `Approved`, `Tickets`).
  - Inline editing of multi-line title, assignee, priority (`Urgent`, `High`, `Medium`, `Low`), Markdown description, and labels.
  - Clickable transcript source quotes that open, scroll to, and highlight the exact spoken turn in the adjacent Transcript drawer.
  - Interactive **Split** (divides an item into two) and **Merge** (combines 2+ selected items).
  - Post-recording next-steps bar surfacing **Clean up transcript** (with Undo), **Enhance notes**, and **Extract actions** immediately when a recording or audio import finishes.
  - Per-turn quick **+ Action** button in the Transcript drawer.
- **Bulk actions:**
  - Master **Select all** checkbox (with indeterminate state), `Shift + Click` range selection, and `Esc` to clear.
  - Contextual bulk toolbar for selected items: **Create N tickets**, **Merge (N)**, **Delete (N)**, **Approve / To review**, **Assign to…**, **Priority…**, and **Add labels**.
  - Atomic SQLite transactions for bulk updates and deletes; items with already-created tickets remain protected from field mutation.
- **Extensible ticket providers (GitHub & Linear):**
  - Per-conversation repository/project binding picker (never tied globally to one repo).
  - Zero-token authentication via local CLIs (`gh`, `orca linear`) and MCP servers (stdio & Streamable HTTP, including official Linear MCP).
  - Single and batch ticket review modal with live destination loading, field overrides, and direct links to created issues.

## 5. AI Engines & Local CLI Management
- **Supported local AI CLIs:** **Claude Code (`claude`)**, **Codex CLI (`codex`)**, **Antigravity (`agy`)**, **OpenCode (`opencode`)**, and **Gemini CLI (`gemini`)**.
- **Additional engines:** Built-in offline engine, **Ollama (local)**, and **OpenAI-compatible API**.
- **Settings → AI & CLIs:**
  - Auto-detects installed CLIs, resolved binary paths, and versions (with on-demand re-scan).
  - Per-CLI custom configuration: custom binary/path override, optional model override, and optional extra CLI flags.
  - Live **Verify** action per CLI running a real end-to-end health check with latency and sample reply/error diagnostics.
  - Inline engine switcher directly in the Action Items workspace.

## 6. Menu Bar Tray & Calendar Meeting Detection
- **Close-to-tray:** Closing the main window hides BranFlow to the macOS menu bar tray (adaptive monochrome template icon) while keeping background monitoring active. Clicking the Dock icon or tray menu restores the window. Configurable in **Settings → General**.
- **Menu bar actions:** Open BranFlow, New Note, Start/Stop Recording, one-click recording for the next upcoming calendar meeting, Check for Updates, and Quit.
- **Calendar integration:**
  - Native **macOS Calendar (EventKit)** support (automatically reads synced iCloud, Google Calendar, and Exchange calendars, skipping canceled/declined events).
  - Optional `.ics` calendar feed URLs (including recurring `DAILY`/`WEEKLY` rules).
  - Automatic detection of video meeting links and platforms (`Google Meet`, `Zoom`, `Teams`, `Slack`) and attendee lists.
  - Upcoming meeting card and one-click calendar connect prompt in the sidebar.
- **Auto-dismissing floating meeting prompt:**
  - Always-on-top, non-focus-stealing top-right floating window shown ahead of upcoming meetings (even when the main window is hidden in the tray).
  - Displays meeting title, time, platform, and attendees with **Record call** (creates a pre-filled note, starts recording, and opens BranFlow) and **Ignore** actions.
  - Smooth countdown progress bar that pauses on hover and automatically hides the prompt if unanswered (configurable `15s / 30s / 45s / 60s` timeout + backend failsafe watchdog).
  - **Test floating prompt** button in **Settings → Calendar**.

## 7. Storage, Search, Appearance & Localization
- **Local storage & search:** All data stored locally in SQLite with full-text search across notes and transcripts, plus folder organization.
- **Appearance:** Light and dark themes with instant toggle.
- **Localization:** Full Spanish (`es`) and English (`en`) UI localization with live switching.
- **Native auto-updates & macOS releases:** Signed in-app updates via `tauri-plugin-updater` + `tauri-plugin-process` reading `latest.json` from GitHub Releases, with silent startup checks, a non-intrusive update notification with progress bar, manual **Check for updates** in **Settings → General** and the menu bar tray, and recording-safe install protection. Automated Apple Silicon `.dmg` and updater artifact publishing via GitHub Actions.
