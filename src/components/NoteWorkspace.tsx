import React, { useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
  Download,
  Globe,
  Loader2,
  Menu,
  Mic,
  PanelRight,
  Pause,
  Play,
  Sparkles,
  Square,
  Trash2,
  Volume2,
} from "lucide-react";
import type {
  AudioLevelsEvent,
  MeetingDetail,
  NoteTemplate,
  RecordingStatus,
} from "../types";
import {
  formatDuration,
  formatMeetingDate,
  getPlatforms,
  languageShortLabel,
} from "../lib/format";
import { isTauriRuntime } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { MarkdownView } from "./MarkdownView";

type NoteViewMode = "raw" | "enhanced" | "split";

interface NoteWorkspaceProps {
  detail: MeetingDetail | null;
  templates: NoteTemplate[];
  defaultLanguage: string;
  recordingStatus: RecordingStatus;
  audioLevels: AudioLevelsEvent | null;
  isEnhancing: boolean;
  saveState: "saved" | "saving";
  drawerOpen: boolean;
  onUpdateField: (patch: {
    title?: string;
    rawNotes?: string;
    enhancedNotes?: string;
    platform?: string;
    folder?: string;
    language?: string;
    templateId?: string;
  }) => void;
  onDeleteMeeting: () => void;
  onStartRecording: () => void;
  onTogglePause: () => void;
  onStopRecording: () => void;
  onEnhanceNotes: (templateId: string) => void;
  onExportMarkdown: () => Promise<string>;
  onToggleDrawer: () => void;
  onOpenMobileSidebar: () => void;
  onOpenSettings: () => void;
  onCreateMeeting: () => void;
}

export const NoteWorkspace: React.FC<NoteWorkspaceProps> = ({
  detail,
  templates,
  defaultLanguage,
  recordingStatus,
  audioLevels,
  isEnhancing,
  saveState,
  drawerOpen,
  onUpdateField,
  onDeleteMeeting,
  onStartRecording,
  onTogglePause,
  onStopRecording,
  onEnhanceNotes,
  onExportMarkdown,
  onToggleDrawer,
  onOpenMobileSidebar,
  onOpenSettings,
  onCreateMeeting,
}) => {
  const { locale, t } = useI18n();
  const [viewMode, setViewMode] = useState<NoteViewMode>("raw");
  const [editingEnhanced, setEditingEnhanced] = useState(false);
  const [copied, setCopied] = useState(false);
  const prevMeetingId = useRef<string | null>(null);

  useEffect(() => {
    if (!detail) return;
    if (prevMeetingId.current !== detail.meeting.id) {
      prevMeetingId.current = detail.meeting.id;
      setEditingEnhanced(false);
      if (
        detail.meeting.enhancedNotes.trim().length > 0 &&
        detail.meeting.status === "completed"
      ) {
        setViewMode("enhanced");
      } else {
        setViewMode("raw");
      }
    }
  }, [detail]);

  if (!detail) {
    return (
      <main className="flex flex-1 flex-col items-center justify-center bg-[var(--bg-canvas)] px-6 text-center">
        <h1 className="font-editorial text-[2rem] font-medium tracking-[-0.02em] text-[var(--text-primary)]">
          {t.emptyHeadline}
        </h1>
        <p className="mt-2 max-w-[46ch] text-scale-body text-[var(--text-secondary)]">
          {t.emptyBody}
        </p>
        <button
          type="button"
          onClick={onCreateMeeting}
          className="cn-transition mt-6 rounded-lg bg-[var(--accent)] px-4 py-2 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer"
        >
          {t.createFirstNote}
        </button>
      </main>
    );
  }

  const { meeting, speakers, segments } = detail;
  const platforms = getPlatforms(locale);
  const isRecordingThis =
    recordingStatus.isRecording && recordingStatus.meetingId === meeting.id;
  const elapsedSecs = isRecordingThis
    ? audioLevels?.elapsedSecs ?? recordingStatus.elapsedSecs
    : meeting.durationSecs;

  const micLevel = isRecordingThis ? audioLevels?.micLevel ?? 0 : 0;
  const sysLevel = isRecordingThis ? audioLevels?.systemLevel ?? 0 : 0;

  const handleCopyMarkdown = async () => {
    const md = await onExportMarkdown();
    try {
      await navigator.clipboard.writeText(md);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard blocked in non-secure context
    }
  };

  const handleDownloadMarkdown = async () => {
    const md = await onExportMarkdown();
    const blob = new Blob([md], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const safeName = (meeting.title || t.exportFallbackName)
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    a.href = url;
    a.download = `${safeName || t.exportFallbackName}.md`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleNotesKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      const target = e.currentTarget;
      const start = target.selectionStart;
      const value = target.value;
      const lineStart = value.lastIndexOf("\n", start - 1) + 1;
      const currentLine = value.slice(lineStart, start);

      const checkboxMatch = currentLine.match(/^(\s*-\s+\[[ xX]\]\s+)/);
      const bulletMatch = currentLine.match(/^(\s*[-*•]\s+)/);

      if (checkboxMatch && currentLine.trim() !== "- [ ]") {
        e.preventDefault();
        const insert = "\n- [ ] ";
        const next =
          value.slice(0, start) + insert + value.slice(target.selectionEnd);
        onUpdateField({ rawNotes: next });
        requestAnimationFrame(() => {
          target.selectionStart = target.selectionEnd = start + insert.length;
        });
      } else if (bulletMatch && currentLine.trim() !== "-") {
        e.preventDefault();
        const insert = `\n${bulletMatch[1]}`;
        const next =
          value.slice(0, start) + insert + value.slice(target.selectionEnd);
        onUpdateField({ rawNotes: next });
        requestAnimationFrame(() => {
          target.selectionStart = target.selectionEnd = start + insert.length;
        });
      }
    }
  };

  const handleToggleEnhancedCheckbox = (lineIndex: number) => {
    const lines = meeting.enhancedNotes.split("\n");
    const line = lines[lineIndex];
    if (!line) return;
    if (line.includes("- [ ]")) {
      lines[lineIndex] = line.replace("- [ ]", "- [x]");
    } else if (line.includes("- [x]") || line.includes("- [X]")) {
      lines[lineIndex] = line.replace(/- \[[xX]\]/, "- [ ]");
    }
    onUpdateField({ enhancedNotes: lines.join("\n") });
  };

  const handleRunEnhance = () => {
    onEnhanceNotes(meeting.templateId || "executive_summary");
    setViewMode("enhanced");
    setEditingEnhanced(false);
  };

  return (
    <main className="relative flex flex-1 flex-col min-w-0 max-w-full overflow-x-hidden bg-[var(--bg-canvas)]">
      {/* Top Toolbar */}
      <header
        data-tauri-drag-region
        className={`flex shrink-0 items-center justify-between gap-2 border-b border-[var(--border)] px-3 sm:px-5 pb-2.5 ${
          isTauriRuntime() ? "pt-3.5" : "pt-3"
        }`}
      >
        <div className="flex items-center gap-2 min-w-0">
          <button
            type="button"
            onClick={onOpenMobileSidebar}
            aria-label={t.openMeetingsList}
            className="cn-transition shrink-0 rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] lg:hidden cursor-pointer"
          >
            <Menu className="h-4 w-4" />
          </button>

          {/* Segmented view control */}
          <div
            role="tablist"
            aria-label={t.notesViewAria}
            className="inline-flex shrink-0 rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm"
          >
            {(
              [
                ["raw", t.tabRaw],
                ["enhanced", t.tabEnhanced],
                ["split", t.tabSplit],
              ] as [NoteViewMode, string][]
            ).map(([mode, label]) => {
              const active = viewMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setViewMode(mode)}
                  className={`cn-transition whitespace-nowrap rounded-md px-2 sm:px-2.5 py-1 font-medium cursor-pointer ${
                    active
                      ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                      : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>

          <span className="hidden 2xl:inline whitespace-nowrap text-scale-sm text-[var(--text-muted)]">
            {saveState === "saving" ? t.saving : t.saved}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-0.5 sm:gap-1">
          <button
            type="button"
            onClick={handleCopyMarkdown}
            title={t.copyMarkdownTitle}
            className="cn-transition flex items-center gap-1.5 whitespace-nowrap rounded-md p-1.5 sm:px-2 text-scale-sm text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {copied ? (
              <Check className="h-4 w-4 text-[var(--accent)]" />
            ) : (
              <Copy className="h-4 w-4" />
            )}
            <span className="hidden xl:inline">{copied ? t.copied : t.copy}</span>
          </button>

          <button
            type="button"
            onClick={handleDownloadMarkdown}
            title={t.exportMarkdownTitle}
            className="cn-transition hidden sm:inline-flex rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <Download className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onDeleteMeeting}
            title={t.deleteMeetingTitle}
            className="cn-transition hidden sm:inline-flex rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--recording-soft)] hover:text-[var(--recording)] cursor-pointer"
          >
            <Trash2 className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onToggleDrawer}
            aria-label={t.toggleTranscriptAria}
            title={t.toggleTranscriptTitle}
            className={`cn-transition ml-0.5 flex items-center gap-1.5 whitespace-nowrap rounded-md px-2 sm:px-2.5 py-1.5 text-scale-sm font-medium cursor-pointer ${
              drawerOpen
                ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                : "text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]"
            }`}
          >
            <PanelRight className="h-4 w-4 shrink-0" />
            <span className="hidden sm:inline tabular-nums">
              {t.transcriptCount(segments.length)}
            </span>
          </button>
        </div>
      </header>

      {/* Scrollable Document Sheet */}
      <div className="flex-1 overflow-y-auto overflow-x-hidden px-4 pb-36 pt-6 sm:px-9 sm:pt-8">
        <div
          className={`mx-auto w-full ${
            viewMode === "split" ? "max-w-[1040px]" : "max-w-[65ch]"
          }`}
        >
          {/* Editable Document H1 */}
          <input
            type="text"
            value={meeting.title}
            onChange={(e) => onUpdateField({ title: e.target.value })}
            placeholder={t.titlePlaceholder}
            className="font-editorial w-full border-none bg-transparent text-[1.5rem] sm:text-[1.875rem] leading-[1.2] font-medium tracking-[-0.025em] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />

          {/* Metadata row */}
          <div className="mt-2.5 flex flex-wrap items-center gap-x-2 gap-y-1 border-b border-[var(--border)] pb-4 text-scale-sm text-[var(--text-secondary)]">
            <span>{formatMeetingDate(meeting.createdAt, locale)}</span>
            <span className="text-[var(--border-strong)]">·</span>
            <select
              aria-label={t.platformAria}
              value={meeting.platform}
              onChange={(e) => onUpdateField({ platform: e.target.value })}
              className="bg-transparent py-0.5 pl-0 pr-5 font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] focus:outline-none cursor-pointer"
            >
              {platforms.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
            <span className="text-[var(--border-strong)]">·</span>
            <input
              type="text"
              aria-label={t.folderAria}
              value={meeting.folder}
              size={Math.max((meeting.folder || t.folderPlaceholder).length + 1, 7)}
              onChange={(e) => onUpdateField({ folder: e.target.value })}
              placeholder={t.folderPlaceholder}
              className="w-auto max-w-[160px] bg-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)] focus:text-[var(--text-primary)] focus:outline-none"
            />
            <span className="text-[var(--border-strong)]">·</span>
            <label
              className="inline-flex items-center gap-1 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              title={t.recordingLangTitle}
            >
              <Globe className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
              <select
                aria-label={t.recordingLangAria}
                value={meeting.language || ""}
                onChange={(e) => onUpdateField({ language: e.target.value })}
                className="bg-transparent py-0.5 pl-0 pr-5 font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] focus:outline-none cursor-pointer"
              >
                <option value="">
                  {t.defaultLangBadge(languageShortLabel(defaultLanguage, locale))}
                </option>
                {t.languages.map((lang) => (
                  <option key={lang.id} value={lang.id}>
                    {lang.shortLabel}
                  </option>
                ))}
              </select>
            </label>
            {elapsedSecs > 0 && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span className="tabular-nums">{formatDuration(elapsedSecs)}</span>
              </>
            )}
            {speakers.length > 0 && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span>
                  {speakers.map((s) => s.label).slice(0, 4).join(", ")}
                  {speakers.length > 4 ? ` +${speakers.length - 4}` : ""}
                </span>
              </>
            )}
          </div>

          {isRecordingThis && recordingStatus.warning && (
            <div className="mt-4 flex items-center justify-between gap-3 rounded-lg border border-[var(--border)] bg-[var(--bg-sidebar)] px-3.5 py-2.5 text-scale-sm text-[var(--text-secondary)]">
              <span>{recordingStatus.warning}</span>
              <button
                type="button"
                onClick={onOpenSettings}
                className="shrink-0 font-medium text-[var(--accent)] hover:underline cursor-pointer"
              >
                {t.openSettings}
              </button>
            </div>
          )}

          {/* Editor / Enhanced Content Canvas */}
          <div className="mt-6">
            {viewMode === "raw" && (
              <textarea
                value={meeting.rawNotes}
                onChange={(e) => onUpdateField({ rawNotes: e.target.value })}
                onKeyDown={handleNotesKeyDown}
                placeholder={t.rawNotesPlaceholder}
                className="min-h-[420px] w-full resize-none border-none bg-transparent text-scale-body text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
            )}

            {viewMode === "enhanced" && (
              <div>
                {meeting.enhancedNotes.trim().length === 0 ? (
                  <div className="rounded-xl border border-dashed border-[var(--border-strong)] px-6 py-10 text-center">
                    <p className="text-scale-body font-medium text-[var(--text-primary)]">
                      {t.noEnhancedTitle}
                    </p>
                    <p className="mx-auto mt-1.5 max-w-[46ch] text-scale-sm text-[var(--text-secondary)]">
                      {t.noEnhancedBody}
                    </p>
                    <button
                      type="button"
                      disabled={isEnhancing}
                      onClick={handleRunEnhance}
                      className="cn-transition mt-4 inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-4 py-2 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
                    >
                      {isEnhancing ? (
                        <Loader2 className="h-4 w-4 animate-spin" />
                      ) : (
                        <Sparkles className="h-4 w-4" />
                      )}
                      <span>{t.generateEnhanced}</span>
                    </button>
                  </div>
                ) : (
                  <div>
                    <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                      <span className="text-scale-sm text-[var(--text-muted)]">
                        {t.synthesisSummary(segments.length)}
                      </span>
                      <button
                        type="button"
                        onClick={() => setEditingEnhanced((v) => !v)}
                        className="cn-transition whitespace-nowrap text-scale-sm font-medium text-[var(--accent)] hover:underline cursor-pointer"
                      >
                        {editingEnhanced ? t.viewFormatted : t.editMarkdown}
                      </button>
                    </div>

                    {editingEnhanced ? (
                      <textarea
                        value={meeting.enhancedNotes}
                        onChange={(e) =>
                          onUpdateField({ enhancedNotes: e.target.value })
                        }
                        className="min-h-[420px] w-full resize-none rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] p-4 text-scale-body text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                      />
                    ) : (
                      <MarkdownView
                        content={meeting.enhancedNotes}
                        onToggleCheckbox={handleToggleEnhancedCheckbox}
                      />
                    )}
                  </div>
                )}
              </div>
            )}

            {viewMode === "split" && (
              <div className="grid grid-cols-1 gap-8 md:grid-cols-2">
                <section className="flex flex-col">
                  <h2 className="mb-3 text-scale-sm font-semibold text-[var(--text-secondary)]">
                    {t.splitRawHeading}
                  </h2>
                  <textarea
                    value={meeting.rawNotes}
                    onChange={(e) => onUpdateField({ rawNotes: e.target.value })}
                    onKeyDown={handleNotesKeyDown}
                    placeholder={t.splitRawPlaceholder}
                    className="min-h-[420px] w-full flex-1 resize-none border-none bg-transparent text-scale-body text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
                  />
                </section>

                <section className="border-t border-[var(--border)] pt-6 md:border-l md:border-t-0 md:pl-8 md:pt-0">
                  <h2 className="mb-3 text-scale-sm font-semibold text-[var(--text-secondary)]">
                    {t.splitEnhancedHeading}
                  </h2>
                  {meeting.enhancedNotes.trim().length > 0 ? (
                    <MarkdownView
                      content={meeting.enhancedNotes}
                      onToggleCheckbox={handleToggleEnhancedCheckbox}
                    />
                  ) : (
                    <p className="text-scale-sm text-[var(--text-muted)]">
                      {t.splitEnhancedEmpty}
                    </p>
                  )}
                </section>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Soft bottom fade + Floating Dock */}
      <div
        className="pointer-events-none absolute inset-x-0 bottom-0 flex justify-center px-3 pb-4 pt-8"
        style={{
          background:
            "linear-gradient(to top, var(--bg-canvas) 62%, transparent 100%)",
        }}
      >
        <div
          className="pointer-events-auto flex max-w-full items-center justify-between gap-2 rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-2 sm:px-3"
          style={{ boxShadow: "var(--shadow-float)" }}
        >
          <div className="flex items-center gap-1.5 sm:gap-2">
            {!isRecordingThis ? (
              <button
                type="button"
                onClick={onStartRecording}
                className="cn-transition flex items-center gap-2 whitespace-nowrap rounded-xl bg-[var(--bg-subtle)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
              >
                <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--recording)]" />
                <span>{t.recordCall}</span>
              </button>
            ) : (
              <>
                <button
                  type="button"
                  onClick={onStopRecording}
                  title={t.stopRecording}
                  className="cn-transition flex items-center gap-1.5 whitespace-nowrap rounded-xl bg-[var(--recording)] px-3 py-1.5 text-scale-sm font-medium text-white hover:opacity-90 cursor-pointer"
                >
                  <Square className="h-3 w-3 fill-current" />
                  <span className="tabular-nums">{formatDuration(elapsedSecs)}</span>
                </button>

                <button
                  type="button"
                  onClick={onTogglePause}
                  aria-label={recordingStatus.isPaused ? t.resume : t.pause}
                  title={recordingStatus.isPaused ? t.resume : t.pause}
                  className="cn-transition rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                >
                  {recordingStatus.isPaused ? (
                    <Play className="h-4 w-4" />
                  ) : (
                    <Pause className="h-4 w-4" />
                  )}
                </button>

                <div
                  className="hidden sm:flex items-center gap-2.5 border-l border-[var(--border)] pl-2.5 text-scale-sm text-[var(--text-muted)]"
                  title={t.audioLevelsTitle}
                >
                  <div className="flex items-center gap-1">
                    <Mic className="h-3.5 w-3.5 text-[var(--accent)]" />
                    <div className="h-1.5 w-9 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                      <div
                        className="h-full rounded-full bg-[var(--accent)]"
                        style={{
                          width: `${Math.max(8, Math.round(micLevel * 100))}%`,
                        }}
                      />
                    </div>
                  </div>
                  <div className="flex items-center gap-1">
                    <Volume2 className="h-3.5 w-3.5 text-[#2563EB]" />
                    <div className="h-1.5 w-9 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                      <div
                        className="h-full rounded-full bg-[#2563EB]"
                        style={{
                          width: `${Math.max(8, Math.round(sysLevel * 100))}%`,
                        }}
                      />
                    </div>
                  </div>
                </div>
              </>
            )}
          </div>

          <div className="hidden h-5 w-px bg-[var(--border)] sm:block" />

          <div className="flex items-center gap-2">
            <select
              aria-label={t.templateAria}
              value={meeting.templateId || "executive_summary"}
              onChange={(e) => onUpdateField({ templateId: e.target.value })}
              className="cn-transition cn-select-compact hidden sm:block max-w-[175px] rounded-lg border border-transparent bg-[var(--bg-subtle)] text-scale-sm text-[var(--text-primary)] hover:border-[var(--border-strong)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
            >
              {templates.map((tpl) => (
                <option key={tpl.id} value={tpl.id}>
                  {t.templates[tpl.id] ?? tpl.name}
                </option>
              ))}
            </select>

            <button
              type="button"
              disabled={isEnhancing}
              onClick={handleRunEnhance}
              className="cn-transition flex items-center gap-1.5 whitespace-nowrap rounded-xl bg-[var(--accent)] px-3 sm:px-3.5 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
            >
              {isEnhancing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              <span>{isEnhancing ? t.enhancing : t.enhanceNotes}</span>
            </button>
          </div>
        </div>
      </div>
    </main>
  );
};
