# AGENTS.md

Essential rules, gotchas, and learnings for working on **BranFlow**.

## Product & UX Rules
- **Brand:** Always use **BranFlow** (`com.branflow.app`). Never mention competing note-taking apps in docs or UI.
- **Clean user copy:** Avoid internal/technical jargon in user-facing UI (do not mention SQLite/FTS5, Core Audio Process Tap, or "bot-free" labels).
- **Localization:** Every user-facing string must be added in both Spanish (`es`) and English (`en`) in `src/lib/i18n.tsx`.
- **Per-conversation project binding:** Never tie GitHub, Linear, or future ticket providers globally to a single repo/project or require manual access tokens — prefer local CLIs and MCP servers, with target selection per conversation.
- **Living spec:** Update `SPECS.md` whenever features are added, changed, or removed.

## macOS, Tauri & WebView Gotchas
- **GUI `PATH`:** macOS GUI apps do not inherit shell `PATH`. Always spawn/resolve external CLIs (`gh`, `npx`, `orca`, `claude`, `codex`, `agy`, `opencode`, `gemini`, `ffmpeg`) using `integrations::enriched_path()`.
- **Multi-window & drag capabilities:** Any new Tauri window label (e.g., `meeting-prompt`) must be listed in `src-tauri/capabilities/default.json` or its `invoke`/event calls will fail silently. Window dragging via `data-tauri-drag-region` also requires `"core:window:allow-start-dragging"` explicitly (not included in `core:default`).
- **macOS TCC permissions & Hardened Runtime:** Keep both `src-tauri/Info.plist` (Microphone, System Audio, Calendar) and `src-tauri/Entitlements.plist` (`com.apple.security.device.audio-input`, `com.apple.security.personal-information.calendars`, `com.apple.security.cs.allow-jit`) wired in `tauri.conf.json`; without entitlements, packaged Hardened Runtime `.app` builds silently block EventKit/Mic prompts even though `tauri dev` works. Avoid `macOSPrivateApi` in `tauri.conf.json`.
- **WKWebView `<select>` height:** Native `<select>` controls collapse vertically on macOS WKWebView unless `appearance: none` and explicit height/padding are applied (use `.cn-select-field` / `.cn-select-compact`).
- **Tray icon API:** Use `TrayIconBuilder::icon_templated` on macOS with a monochrome PNG template icon so light/dark menu bars adapt cleanly.
- **`pnpm` v12 builds:** Native build scripts (`esbuild`, `@tailwindcss/oxide`) require explicit approval in `pnpm-workspace.yaml`.

## AI CLI Gotchas
- **`agy` (Antigravity):** Pass flags before `-p <prompt>` (`-p` consumes the next argument; it does not read stdin).
- **`opencode`:** Use `opencode run --archived --format json` (stdin) and parse `type == "text"` NDJSON events to avoid ANSI/banner output.
- **`claude`:** Use `-p --output-format text --tools "" --no-session-persistence` (stdin).
- **`codex`:** Use `exec --ephemeral --skip-git-repo-check -s read-only -o <tmp_file> -` (stdin).

## Verification
- Backend: `cargo test --manifest-path src-tauri/Cargo.toml`
- Frontend: `pnpm build` (`tsc && vite build`)
- Visually verify UI changes at desktop width (`1280×840`) to catch wrapping, clipping, or layout regressions.
