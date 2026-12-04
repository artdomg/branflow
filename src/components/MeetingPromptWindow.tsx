import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Calendar, Loader2, Mic, X } from "lucide-react";
import { api } from "../lib/api";
import { platformLabel } from "../lib/format";
import { MESSAGES, normalizeLocale, type UiLocale } from "../lib/i18n";
import type { MeetingPromptPayload } from "../types";

export const MeetingPromptWindow: React.FC = () => {
  const [payload, setPayload] = useState<MeetingPromptPayload | null>(null);
  const [locale, setLocale] = useState<UiLocale>("es");
  const [remainingMs, setRemainingMs] = useState<number>(30_000);
  const [hovered, setHovered] = useState(false);
  const [busy, setBusy] = useState(false);

  const hoveredRef = useRef(false);
  const dismissedRef = useRef(false);

  const t = MESSAGES[locale];

  const applyPayload = useCallback((next: MeetingPromptPayload | null) => {
    dismissedRef.current = false;
    setBusy(false);
    setPayload(next);
    if (next) {
      setRemainingMs(Math.max(10, next.timeoutSecs || 30) * 1000);
    }
  }, []);

  useEffect(() => {
    let mounted = true;
    let unlisten: (() => void) | undefined;

    (async () => {
      try {
        const [s, active] = await Promise.all([
          api.getSettings(),
          api.getActiveMeetingPrompt(),
        ]);
        if (!mounted) return;
        setLocale(normalizeLocale(s.uiLanguage));
        document.documentElement.setAttribute(
          "data-theme",
          s.theme === "dark" ? "dark" : "light"
        );
        applyPayload(active);
      } catch {
        // Ignore transient init errors
      }

      unlisten = await api.onCalendarPrompt((incoming) => {
        if (!mounted) return;
        api
          .getSettings()
          .then((s) => {
            if (!mounted) return;
            setLocale(normalizeLocale(s.uiLanguage));
            document.documentElement.setAttribute(
              "data-theme",
              s.theme === "dark" ? "dark" : "light"
            );
          })
          .catch(() => {});
        applyPayload(incoming);
      });
    })();

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, [applyPayload]);

  const handleDismiss = useCallback(async () => {
    if (dismissedRef.current) return;
    dismissedRef.current = true;
    await api.dismissMeetingPrompt();
  }, []);

  const handleRecord = useCallback(async () => {
    if (!payload || busy) return;
    setBusy(true);
    dismissedRef.current = true;
    try {
      await api.acceptMeetingPrompt(payload.event);
    } catch {
      setBusy(false);
      dismissedRef.current = false;
    }
  }, [payload, busy]);

  // Smooth countdown timer that pauses while hovered and auto-dismisses at 0
  useEffect(() => {
    if (!payload) return;
    let lastTick = performance.now();
    const timer = window.setInterval(() => {
      const now = performance.now();
      const delta = now - lastTick;
      lastTick = now;
      if (hoveredRef.current || busy || dismissedRef.current) return;
      setRemainingMs((prev) => {
        const next = Math.max(0, prev - delta);
        if (next === 0 && !dismissedRef.current) {
          void handleDismiss();
        }
        return next;
      });
    }, 100);
    return () => window.clearInterval(timer);
  }, [payload, busy, handleDismiss]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void handleDismiss();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [handleDismiss]);

  const timingLabel = useMemo(() => {
    if (!payload) return "";
    const nowSecs = Math.floor(Date.now() / 1000);
    const diffMins = Math.round((payload.event.startEpoch - nowSecs) / 60);
    if (diffMins < -1) return t.promptInProgress;
    return t.promptStartsInMins(diffMins);
  }, [payload, t]);

  const timeFormatted = useMemo(() => {
    if (!payload) return "";
    return new Intl.DateTimeFormat(locale === "en" ? "en-US" : "es-ES", {
      hour: "2-digit",
      minute: "2-digit",
    }).format(new Date(payload.event.startEpoch * 1000));
  }, [payload, locale]);

  const totalMs = Math.max(10, payload?.timeoutSecs || 30) * 1000;
  const pct = Math.max(0, Math.min(100, (remainingMs / totalMs) * 100));
  const secsLeft = Math.ceil(remainingMs / 1000);

  if (!payload) {
    return (
      <div className="flex h-full w-full items-center justify-center bg-[var(--bg-surface)] text-scale-sm text-[var(--text-muted)]">
        BranFlow
      </div>
    );
  }

  const { event } = payload;
  const hasKnownPlatform = event.platform && event.platform !== "other";

  return (
    <div
      onMouseEnter={() => {
        hoveredRef.current = true;
        setHovered(true);
        void api.setMeetingPromptHovered(true);
      }}
      onMouseLeave={() => {
        hoveredRef.current = false;
        setHovered(false);
        void api.setMeetingPromptHovered(false);
      }}
      className="relative flex h-full w-full flex-col justify-between overflow-hidden border border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--text-primary)] select-none"
    >
      <div className="px-4 pt-3.5 pb-2.5">
        {/* Top Eyebrow Row */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <span
              className="flex h-5 w-5 shrink-0 items-center justify-center rounded bg-[var(--accent)] text-[var(--accent-ink)]"
              aria-hidden="true"
            >
              <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
                <rect x="2.5" y="5" width="2.2" height="6" rx="1.1" fill="currentColor" />
                <rect x="6.9" y="2.5" width="2.2" height="11" rx="1.1" fill="currentColor" />
                <rect x="11.3" y="4.2" width="2.2" height="7.6" rx="1.1" fill="currentColor" />
              </svg>
            </span>
            <span className="inline-flex items-center gap-1 truncate text-scale-sm font-medium text-[var(--text-secondary)]">
              <Calendar className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
              <span className="truncate">{timingLabel}</span>
            </span>
          </div>

          <button
            type="button"
            onClick={() => void handleDismiss()}
            aria-label={t.promptDismissCta}
            className="cn-transition rounded-md p-1 text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Meeting Title & Metadata */}
        <div className="mt-2">
          <h1 className="font-editorial truncate text-[1.0625rem] font-semibold leading-snug tracking-[-0.015em] text-[var(--text-primary)]">
            {event.title}
          </h1>
          <div className="mt-0.5 flex items-center gap-1.5 truncate text-scale-sm text-[var(--text-secondary)]">
            <span className="tabular-nums">{timeFormatted}</span>
            {hasKnownPlatform && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span>{platformLabel(event.platform, locale)}</span>
              </>
            )}
            {event.attendees.length > 0 && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span className="truncate">
                  {event.attendees.slice(0, 2).join(", ")}
                  {event.attendees.length > 2
                    ? ` +${event.attendees.length - 2}`
                    : ""}
                </span>
              </>
            )}
          </div>
          <p className="mt-1.5 text-scale-sm text-[var(--text-muted)]">
            {t.promptQuestion}
          </p>
        </div>
      </div>

      {/* Actions + Auto-Dismiss Countdown */}
      <div>
        <div className="flex items-center justify-between gap-2 px-4 pb-3">
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleRecord()}
              className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Mic className="h-3.5 w-3.5" />
              )}
              <span>{t.promptRecordCta}</span>
            </button>

            <button
              type="button"
              disabled={busy}
              onClick={() => void handleDismiss()}
              className="cn-transition rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              {t.promptDismissCta}
            </button>
          </div>

          <span className="tabular-nums text-[0.75rem] text-[var(--text-muted)]">
            {hovered ? t.promptPausedOnHover : t.promptAutoCloseSecs(secsLeft)}
          </span>
        </div>

        {/* Auto-dismiss progress bar */}
        <div className="h-[3px] w-full bg-[var(--bg-subtle)]">
          <div
            className="h-full bg-[var(--accent)] transition-[width] duration-100 ease-linear"
            style={{ width: `${pct}%` }}
          />
        </div>
      </div>
    </div>
  );
};
