import React, { useEffect, useRef, useState } from "react";
import {
  Calendar,
  Check,
  Mic,
  MicOff,
  RotateCcw,
  ShieldCheck,
  Terminal,
  Ticket,
  X,
} from "lucide-react";

/* ============================================================================
 * Chapter 2 Stage: Personal Voiceprint ("Only my voice") & Room Noise Filter
 * ========================================================================== */

const MIC_EVENTS = [
  {
    id: "m1",
    speaker: "You",
    time: "01:12",
    isOwner: true,
    matchPct: 93,
    text: "Let's ship the macOS release candidate after the afternoon review.",
  },
  {
    id: "m2",
    speaker: "Someone else in the room",
    time: "01:28",
    isOwner: false,
    matchPct: 38,
    text: "Hey, did the delivery package arrive downstairs yet?",
  },
  {
    id: "m3",
    speaker: "You",
    time: "01:44",
    isOwner: true,
    matchPct: 91,
    text: "I will double-check the calendar reminders before we cut the tag.",
  },
];

export const RoomVoiceStage: React.FC = () => {
  const [voiceFilterOn, setVoiceFilterOn] = useState(true);
  const [micMuted, setMicMuted] = useState(false);

  return (
    <div className="rounded-2xl border border-[var(--border-light)] bg-[var(--bg-light)] p-5 sm:p-6">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-light)] pb-4">
        <div className="flex items-center gap-2.5">
          <ShieldCheck className="h-5 w-5 text-[var(--accent)]" />
          <span className="type-body font-semibold text-[var(--ink-primary)]">
            Microphone protection
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-4 type-sm">
          <label className="inline-flex items-center gap-2 font-medium text-[var(--ink-primary)] cursor-pointer select-none">
            <input
              type="checkbox"
              checked={voiceFilterOn}
              onChange={(e) => setVoiceFilterOn(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent)] cursor-pointer"
            />
            <span>Only my voice</span>
          </label>

          <label className="inline-flex items-center gap-2 font-medium text-[var(--ink-secondary)] cursor-pointer select-none">
            <input
              type="checkbox"
              checked={micMuted}
              onChange={(e) => setMicMuted(e.target.checked)}
              className="h-4 w-4 accent-[var(--danger)] cursor-pointer"
            />
            <span>Mute my mic</span>
          </label>
        </div>
      </div>

      <div className="mt-4 divide-y divide-[var(--border-light)]">
        {MIC_EVENTS.map((ev) => {
          const blockedByMute = micMuted;
          const blockedByVoiceprint = !micMuted && voiceFilterOn && !ev.isOwner;
          const isFiltered = blockedByMute || blockedByVoiceprint;

          return (
            <div key={ev.id} className="bf-transition py-3.5">
              <div className="flex flex-wrap items-center justify-between gap-2 type-sm">
                <div className="flex items-center gap-2">
                  {blockedByMute ? (
                    <MicOff className="h-4 w-4 text-[var(--danger)]" />
                  ) : (
                    <Mic
                      className={`h-4 w-4 ${
                        ev.isOwner
                          ? "text-[var(--accent)]"
                          : "text-[var(--ink-muted)]"
                      }`}
                    />
                  )}
                  <span
                    className={`font-semibold ${
                      isFiltered
                        ? "text-[var(--ink-muted)]"
                        : "text-[var(--ink-primary)]"
                    }`}
                  >
                    {ev.isOwner || !voiceFilterOn ? "You" : ev.speaker}
                  </span>
                  <span className="text-[var(--ink-muted)] tabular-nums">
                    {ev.time}
                  </span>
                </div>

                <span
                  className={`font-medium tabular-nums ${
                    isFiltered
                      ? "text-[var(--danger)]"
                      : "text-[var(--ok)]"
                  }`}
                >
                  {blockedByMute
                    ? "Mic muted (call audio active)"
                    : blockedByVoiceprint
                    ? `Filtered (${ev.matchPct}% match)`
                    : `Kept (${ev.matchPct}% match)`}
                </span>
              </div>

              <p
                className={`mt-1.5 pl-6 type-sm ${
                  isFiltered
                    ? "text-[var(--ink-muted)] line-through"
                    : "text-[var(--ink-secondary)]"
                }`}
              >
                {ev.text}
              </p>
            </div>
          );
        })}
      </div>
    </div>
  );
};

/* ============================================================================
 * Chapter 3 Stage: Multi-Task Dialogue Decomposition into Atomic Tickets
 * ========================================================================== */

export const DialogueSplitStage: React.FC = () => {
  const [splitMode, setSplitMode] = useState<"split" | "single">("split");

  return (
    <div className="rounded-2xl border border-[var(--border-light-strong)] bg-[var(--bg-light)] p-5 sm:p-6">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-light)] pb-4">
        <span className="type-body font-semibold text-[var(--ink-primary)]">
          Conversation decomposition
        </span>
        <div
          role="tablist"
          aria-label="Ticket splitting mode"
          className="inline-flex rounded-lg bg-[var(--bg-light-alt)] p-0.5 type-sm"
        >
          {(
            [
              ["split", "Atomic tickets"],
              ["single", "Raw single turn"],
            ] as const
          ).map(([mode, label]) => (
            <button
              key={mode}
              type="button"
              role="tab"
              aria-selected={splitMode === mode}
              onClick={() => setSplitMode(mode)}
              className={`bf-transition rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                splitMode === mode
                  ? "bg-[var(--bg-light)] text-[var(--ink-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                  : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {/* Spoken Source Quote */}
      <blockquote className="mt-4 border-l-2 border-[var(--accent)] pl-4 type-body text-[var(--ink-secondary)]">
        <span className="font-semibold text-[var(--ink-primary)]">
          Sofia · 04:12:
        </span>{" "}
        "I will finalize the onboarding copy before Thursday, and Mateo can
        verify the Linear webhook retries tonight."
      </blockquote>

      {/* Resulting Output */}
      <div className="mt-5 divide-y divide-[var(--border-light)] border-t border-[var(--border-light)]">
        {splitMode === "split" ? (
          <>
            <div className="flex items-start justify-between gap-3 py-3.5">
              <div>
                <p className="type-body font-medium text-[var(--ink-primary)]">
                  Finalize onboarding copy before Thursday
                </p>
                <p className="mt-0.5 type-sm text-[var(--ink-secondary)]">
                  Assigned to Sofia · Medium priority · GitHub artdomg/branflow
                </p>
              </div>
              <span className="inline-flex shrink-0 items-center gap-1 type-sm font-medium text-[var(--accent)]">
                <Ticket className="h-4 w-4" /> Ready
              </span>
            </div>

            <div className="flex items-start justify-between gap-3 py-3.5">
              <div>
                <p className="type-body font-medium text-[var(--ink-primary)]">
                  Verify Linear webhook retry behavior tonight
                </p>
                <p className="mt-0.5 type-sm text-[var(--ink-secondary)]">
                  Assigned to Mateo · High priority · Linear Engineering
                </p>
              </div>
              <span className="inline-flex shrink-0 items-center gap-1 type-sm font-medium text-[var(--accent)]">
                <Ticket className="h-4 w-4" /> Ready
              </span>
            </div>
          </>
        ) : (
          <div className="py-3.5">
            <p className="type-body font-medium text-[var(--ink-secondary)]">
              I will finalize the onboarding copy before Thursday, and Mateo can
              verify the Linear webhook retries tonight.
            </p>
            <p className="mt-1 type-sm text-[var(--ink-muted)]">
              Two owners and two deliverables tangled in one ticket
            </p>
          </div>
        )}
      </div>
    </div>
  );
};

/* ============================================================================
 * Chapter 4 Left Stage: Local AI CLI Selector & Live Health Verification
 * ========================================================================== */

const AI_CLIS = [
  {
    id: "claude",
    name: "Claude Code",
    binary: "claude",
    latency: "610 ms",
    note: "Runs headless with your existing local Claude Code sign-in. Zero manual API keys.",
    command: "claude -p --output-format text --no-session-persistence",
  },
  {
    id: "codex",
    name: "Codex CLI",
    binary: "codex",
    latency: "740 ms",
    note: "Ephemeral read-only execution using your local OpenAI Codex CLI session.",
    command: "codex exec --ephemeral --skip-git-repo-check -s read-only",
  },
  {
    id: "agy",
    name: "Antigravity",
    binary: "agy",
    latency: "520 ms",
    note: "Direct print mode via agy CLI with custom model and reasoning effort flags.",
    command: "agy --output-format text --disable-slash-commands -p",
  },
  {
    id: "opencode",
    name: "OpenCode",
    binary: "opencode",
    latency: "680 ms",
    note: "Archived structured run using whichever model provider you configured in OpenCode.",
    command: "opencode run --archived --format json",
  },
  {
    id: "gemini",
    name: "Gemini CLI",
    binary: "gemini",
    latency: "590 ms",
    note: "Non-interactive text mode with optional model override and local health checks.",
    command: "gemini --output-format text -p",
  },
];

export const AiCliSelectorStage: React.FC = () => {
  const [activeId, setActiveId] = useState("claude");
  const active = AI_CLIS.find((c) => c.id === activeId) ?? AI_CLIS[0];

  return (
    <div className="mt-6 overflow-hidden rounded-xl border border-[var(--border-dark-strong)] bg-[var(--bg-dark-surface)]">
      <div
        role="tablist"
        aria-label="Supported local AI CLIs"
        className="flex flex-wrap items-center gap-1 border-b border-[var(--border-dark)] bg-[var(--bg-dark-elevated)]/70 p-1.5 type-sm"
      >
        {AI_CLIS.map((cli) => (
          <button
            key={cli.id}
            type="button"
            role="tab"
            aria-selected={activeId === cli.id}
            onClick={() => setActiveId(cli.id)}
            className={`bf-transition whitespace-nowrap rounded-lg px-2.5 py-1 font-medium cursor-pointer ${
              activeId === cli.id
                ? "bg-[var(--accent)] text-white"
                : "text-[var(--dark-secondary)] hover:text-[var(--dark-primary)]"
            }`}
          >
            {cli.name}
          </button>
        ))}
      </div>

      <div className="p-4 space-y-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2 type-sm">
          <span className="inline-flex items-center gap-2 font-medium text-[var(--dark-primary)] break-all">
            <Terminal className="h-4 w-4 shrink-0 text-[var(--accent-bright)]" />
            <span>{active.command}</span>
          </span>
          <span className="inline-flex shrink-0 items-center gap-1 font-medium text-[var(--ok-bright)] tabular-nums">
            <Check className="h-3.5 w-3.5" />
            Verified · {active.latency}
          </span>
        </div>
        <p className="type-sm text-[var(--dark-secondary)]">{active.note}</p>
      </div>
    </div>
  );
};

/* ============================================================================
 * Chapter 4 Right Stage: Interactive Auto-Dismiss Floating Calendar Prompt
 * ========================================================================== */

export const CalendarPromptPreview: React.FC = () => {
  const [secondsLeft, setSecondsLeft] = useState(30);
  const [hovered, setHovered] = useState(false);
  const [state, setState] = useState<"visible" | "recording" | "dismissed">(
    "visible"
  );
  const hoveredRef = useRef(false);

  useEffect(() => {
    hoveredRef.current = hovered;
  }, [hovered]);

  useEffect(() => {
    if (state !== "visible") return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduced) return;

    const id = window.setInterval(() => {
      if (hoveredRef.current) return;
      setSecondsLeft((prev) => {
        if (prev <= 1) {
          return 30;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [state]);

  const replay = () => {
    setSecondsLeft(30);
    setState("visible");
  };

  if (state !== "visible") {
    return (
      <div className="mt-6 flex items-center justify-between rounded-xl border border-[var(--border-dark)] bg-[var(--bg-dark-surface)] px-4 py-4 type-sm">
        <span className="text-[var(--dark-secondary)]">
          {state === "recording"
            ? "Recording started for Product Weekly Sync."
            : "Prompt dismissed quietly. BranFlow stays in your menu bar."}
        </span>
        <button
          type="button"
          onClick={replay}
          className="bf-transition inline-flex shrink-0 items-center gap-1.5 font-medium text-[var(--accent-bright)] hover:underline cursor-pointer"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Replay
        </button>
      </div>
    );
  }

  const pct = (secondsLeft / 30) * 100;

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="mt-6 overflow-hidden rounded-xl border border-[var(--border-dark-strong)] bg-[var(--bg-dark-surface)]"
    >
      <div className="p-4 space-y-2.5">
        <div className="flex items-center justify-between gap-2 type-sm">
          <span className="inline-flex items-center gap-2 font-medium text-[var(--accent-bright)]">
            <Calendar className="h-4 w-4" />
            Starts in 1 min
          </span>
          <button
            type="button"
            aria-label="Ignore meeting prompt"
            onClick={() => setState("dismissed")}
            className="bf-transition rounded p-1 text-[var(--dark-muted)] hover:bg-[var(--bg-dark-elevated)] hover:text-[var(--dark-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div>
          <div className="type-body font-semibold text-[var(--dark-primary)]">
            Product Weekly Sync
          </div>
          <p className="type-sm text-[var(--dark-muted)] tabular-nums">
            15:00 · Google Meet · Sofia, Mateo
          </p>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setState("recording")}
              className="bf-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 type-sm font-medium text-white hover:bg-[var(--accent-hover)] cursor-pointer"
            >
              <Mic className="h-3.5 w-3.5" />
              Record call
            </button>
            <button
              type="button"
              onClick={() => setState("dismissed")}
              className="bf-transition rounded-lg border border-[var(--border-dark-strong)] px-3 py-1.5 type-sm font-medium text-[var(--dark-secondary)] hover:text-[var(--dark-primary)] cursor-pointer"
            >
              Ignore
            </button>
          </div>
          <span className="type-sm text-[var(--dark-muted)] tabular-nums">
            {hovered ? "Paused on hover" : `Auto-hides in ${secondsLeft}s`}
          </span>
        </div>
      </div>

      <div className="h-[3px] w-full bg-[var(--bg-dark-elevated)]">
        <div
          className="h-full bg-[var(--accent-bright)] transition-[width] duration-700 ease-linear"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
};
