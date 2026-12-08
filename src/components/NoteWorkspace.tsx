import React, { useEffect, useState } from "react";
import {
  Check,
  Copy,
  Download,
  FolderGit2,
  Globe,
  ListChecks,
  Loader2,
  Menu,
  Mic,
  MicOff,
  PanelRight,
  Pause,
  Play,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
  Volume2,
  Wand2,
  X,
} from "lucide-react";
import type {
  ActionItem,
  AiCliProviderInfo,
  AudioLevelsEvent,
  BulkUpdateActionItemsPayload,
  MeetingDetail,
  NoteTemplate,
  RecordingStatus,
  SystemDiagnostics,
  UpdateActionItemPayload,
} from "../types";
import {
  formatDuration,
  formatMeetingDate,
  getPlatforms,
  languageShortLabel,
} from "../lib/format";
import { isTauriRuntime } from "../lib/api";
import { formatRecordingWarning, useI18n } from "../lib/i18n";
import { MarkdownView } from "./MarkdownView";
import { ActionItemsView } from "./ActionItemsView";

export type NoteViewMode = "raw" | "enhanced" | "actions" | "split";

interface NoteWorkspaceProps {
  detail: MeetingDetail | null;
  viewMode: NoteViewMode;
  onChangeViewMode: (mode: NoteViewMode) => void;
  templates: NoteTemplate[];
  defaultLanguage: string;
  defaultActionContext: string;
  activeAiEngine: string;
  diagnostics: SystemDiagnostics | null;
  aiCliProviders: AiCliProviderInfo[];
  recordingStatus: RecordingStatus;
  audioLevels: AudioLevelsEvent | null;
  isStoppingRecording: boolean;
  isEnhancing: boolean;
  isCleaningTranscript: boolean;
  canUndoCleanup: boolean;
  isExtractingActions: boolean;
  showPostRecordingBanner: boolean;
  saveState: "saved" | "saving";
  drawerOpen: boolean;
  onDismissPostRecordingBanner: () => void;
  onCleanupTranscript: () => Promise<void>;
  onUndoTranscriptCleanup: () => Promise<void>;
  onChangeAiEngine: (engine: string) => void;
  onUpdateField: (patch: {
    title?: string;
    rawNotes?: string;
    enhancedNotes?: string;
    platform?: string;
    folder?: string;
    language?: string;
    projectProvider?: string;
    projectTargetId?: string;
    projectTargetName?: string;
    templateId?: string;
  }) => void;
  onOpenProjectPicker: () => void;
  onDeleteMeeting: () => void;
  onStartRecording: () => void;
  onTogglePause: () => void;
  onToggleMicMute: () => void;
  onStopRecording: () => void;
  onEnhanceNotes: (templateId: string) => void;
  onExtractActions: (
    engineOverride?: string,
    languageOverride?: string,
    contextOverride?: string
  ) => Promise<void>;
  onAddManualAction: () => Promise<void>;
  onUpdateActionItem: (payload: UpdateActionItemPayload) => Promise<void>;
  onBulkUpdateActionItems: (
    payload: BulkUpdateActionItemsPayload
  ) => Promise<void>;
  onBulkDeleteActionItems: (ids: string[]) => Promise<void>;
  onSplitActionItem: (id: string) => Promise<void>;
  onMergeActionItems: (ids: string[]) => Promise<void>;
  onDeleteActionItem: (id: string) => Promise<void>;
  onOpenTicketModal: (items: ActionItem[]) => void;
  onOpenTicketUrl: (url: string) => void;
  onJumpToSegment: (segmentId: string) => void;
  onExportMarkdown: () => Promise<string>;
  onToggleDrawer: () => void;
  onOpenMobileSidebar: () => void;
  onOpenSettings: () => void;
  onCreateMeeting: () => void;
}

export const NoteWorkspace: React.FC<NoteWorkspaceProps> = ({
  detail,
  viewMode,
  onChangeViewMode,
  templates,
  defaultLanguage,
  defaultActionContext,
  activeAiEngine,
  diagnostics,
  aiCliProviders,
  recordingStatus,
  audioLevels,
  isStoppingRecording,
  isEnhancing,
  isCleaningTranscript,
  canUndoCleanup,
  isExtractingActions,
  showPostRecordingBanner,
  saveState,
  drawerOpen,
  onDismissPostRecordingBanner,
  onCleanupTranscript,
  onUndoTranscriptCleanup,
  onChangeAiEngine,
  onUpdateField,
  onOpenProjectPicker,
  onDeleteMeeting,
  onStartRecording,
  onTogglePause,
  onToggleMicMute,
  onStopRecording,
  onEnhanceNotes,
  onExtractActions,
  onAddManualAction,
  onUpdateActionItem,
  onBulkUpdateActionItems,
  onBulkDeleteActionItems,
  onSplitActionItem,
  onMergeActionItems,
  onDeleteActionItem,
  onOpenTicketModal,
  onOpenTicketUrl,
  onJumpToSegment,
  onExportMarkdown,
  onToggleDrawer,
  onOpenMobileSidebar,
  onOpenSettings,
  onCreateMeeting,
}) => {
  const { locale, t } = useI18n();
  const [editingEnhanced, setEditingEnhanced] = useState(false);
  const [copied, setCopied] = useState(false);
  const [actionLanguage, setActionLanguage] = useState<string>("transcript");
  const [actionContext, setActionContext] = useState<string>("");

  const currentMeetingId = detail?.meeting.id ?? null;
  useEffect(() => {
    setActionLanguage("transcript");
    setActionContext("");
  }, [currentMeetingId]);

  if (!detail) {
    return (
      <main className="relative flex flex-1 flex-col items-center justify-center bg-[var(--bg-canvas)] px-6 text-center">
        <div
          data-tauri-drag-region
          className="absolute inset-x-0 top-0 h-12"
        />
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

  const { meeting, speakers, segments, actionItems } = detail;
  const platforms = getPlatforms(locale);
  const isRecordingThis =
    recordingStatus.isRecording && recordingStatus.meetingId === meeting.id;
  const elapsedSecs = isRecordingThis
    ? audioLevels?.elapsedSecs ?? recordingStatus.elapsedSecs
    : meeting.durationSecs;

  const micLevel = isRecordingThis ? audioLevels?.micLevel ?? 0 : 0;
  const sysLevel = isRecordingThis ? audioLevels?.systemLevel ?? 0 : 0;
  const isMicMuted = isRecordingThis
    ? Boolean(audioLevels?.micMuted ?? recordingStatus.micMuted)
    : false;
  const filteredMicCount = isRecordingThis
    ? audioLevels?.filteredMicCount ?? recordingStatus.filteredMicCount ?? 0
    : 0;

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
    onChangeViewMode("enhanced");
    setEditingEnhanced(false);
  };

  const handleDockExtractActions = () => {
    onChangeViewMode("actions");
    void onExtractActions(activeAiEngine, actionLanguage, actionContext);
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

          {/* Primary Segmented View Switcher: My notes | Enhanced | Action Items (N) | Split */}
          <div
            role="tablist"
            aria-label={t.notesViewAria}
            className="inline-flex min-w-0 overflow-x-auto rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm"
          >
            {(
              [
                ["raw", t.tabRaw],
                ["enhanced", t.tabEnhanced],
                ["actions", t.tabActions(actionItems.length)],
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
                  onClick={() => onChangeViewMode(mode)}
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
            <span className="hidden 2xl:inline">
              {copied ? t.copied : t.copy}
            </span>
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
            <span className="hidden xl:inline tabular-nums">
              {t.transcriptCount(segments.length)}
            </span>
          </button>
        </div>
      </header>

      {/* Scrollable Document Sheet */}
      <div className="flex-1 overflow-y-auto overflow-x-hidden px-4 pb-36 pt-6 sm:px-9 sm:pt-8">
        <div
          className={`mx-auto w-full ${
            viewMode === "split"
              ? "max-w-[1040px]"
              : viewMode === "actions"
              ? "max-w-[78ch]"
              : "max-w-[65ch]"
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

          {/* Metadata Row */}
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
              size={Math.max(
                (meeting.folder || t.folderPlaceholder).length + 1,
                7
              )}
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
                className="bg-transparent py-0.5 pl-0 pr-6 font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] focus:outline-none cursor-pointer"
              >
                <option value="">
                  {t.defaultLangBadge(
                    languageShortLabel(defaultLanguage, locale)
                  )}
                </option>
                {t.languages.map((lang) => (
                  <option key={lang.id} value={lang.id}>
                    {lang.shortLabel}
                  </option>
                ))}
              </select>
            </label>
            <span className="text-[var(--border-strong)]">·</span>
            <button
              type="button"
              onClick={onOpenProjectPicker}
              title={t.linkProjectTitle}
              className={`cn-transition inline-flex items-center gap-1.5 rounded-md px-1.5 py-0.5 font-medium cursor-pointer ${
                meeting.projectTargetId
                  ? "text-[var(--accent)] hover:bg-[var(--accent-soft)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]"
              }`}
            >
              <FolderGit2 className="h-3.5 w-3.5 shrink-0" />
              <span className="max-w-[210px] truncate">
                {meeting.projectTargetId
                  ? `${
                      meeting.projectProvider === "github"
                        ? "GitHub"
                        : meeting.projectProvider === "linear"
                        ? "Linear"
                        : meeting.projectProvider
                    } · ${meeting.projectTargetName || meeting.projectTargetId}`
                  : t.linkProjectAction}
              </span>
            </button>
            {elapsedSecs > 0 && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span className="tabular-nums">
                  {formatDuration(elapsedSecs)}
                </span>
              </>
            )}
            {speakers.length > 0 && (
              <>
                <span className="text-[var(--border-strong)]">·</span>
                <span>
                  {speakers
                    .map((s) => s.label)
                    .slice(0, 4)
                    .join(", ")}
                  {speakers.length > 4 ? ` +${speakers.length - 4}` : ""}
                </span>
              </>
            )}
          </div>

          {/* Post-recording next steps bar (Clean transcript | Enhance notes | Extract actions) */}
          {showPostRecordingBanner &&
            !isRecordingThis &&
            segments.length > 0 && (
              <div className="mt-4 space-y-2.5 rounded-xl border border-[var(--accent)]/35 bg-[var(--bg-surface)] px-4 py-3 text-scale-sm shadow-[0_1px_4px_rgba(0,0,0,0.04)]">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <span className="font-semibold text-[var(--text-primary)]">
                      {t.postRecordingTitle}
                    </span>
                    <span className="text-[var(--text-muted)]">·</span>
                    <span className="text-[var(--text-secondary)]">
                      {t.postRecordingMeta(segments.length)}
                    </span>
                  </div>
                  <button
                    type="button"
                    aria-label={t.dismissBanner}
                    onClick={onDismissPostRecordingBanner}
                    className="cn-transition rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {/* 1. Clean up transcript with AI */}
                  <div className="inline-flex items-center gap-1">
                    <button
                      type="button"
                      disabled={isCleaningTranscript}
                      onClick={() => void onCleanupTranscript()}
                      title={t.cleanupTranscriptTitle}
                      className={`cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg border px-3 py-1.5 font-medium disabled:opacity-60 cursor-pointer ${
                        canUndoCleanup
                          ? "border-[var(--accent)]/40 bg-[var(--accent-soft)] text-[var(--accent)]"
                          : "border-[var(--border)] bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)]"
                      }`}
                    >
                      {isCleaningTranscript ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : canUndoCleanup ? (
                        <Check className="h-3.5 w-3.5" />
                      ) : (
                        <Wand2 className="h-3.5 w-3.5 text-[var(--accent)]" />
                      )}
                      <span>
                        {isCleaningTranscript
                          ? t.cleaningTranscript
                          : canUndoCleanup
                          ? t.postRecCleanedDone
                          : t.postRecCleanTranscript}
                      </span>
                    </button>
                    {canUndoCleanup && !isCleaningTranscript && (
                      <button
                        type="button"
                        onClick={() => void onUndoTranscriptCleanup()}
                        title={t.cleanupUndoBtn}
                        className="cn-transition inline-flex items-center gap-1 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2 py-1.5 text-[0.75rem] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
                      >
                        <RotateCcw className="h-3 w-3" />
                        <span>{t.cleanupUndoBtn}</span>
                      </button>
                    )}
                  </div>

                  {/* 2. Enhance notes */}
                  <button
                    type="button"
                    disabled={isEnhancing}
                    onClick={handleRunEnhance}
                    className={`cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg border px-3 py-1.5 font-medium disabled:opacity-60 cursor-pointer ${
                      meeting.enhancedNotes.trim().length > 0
                        ? "border-[var(--accent)]/40 bg-[var(--accent-soft)] text-[var(--accent)]"
                        : "border-[var(--border)] bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)]"
                    }`}
                  >
                    {isEnhancing ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : meeting.enhancedNotes.trim().length > 0 ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Sparkles className="h-3.5 w-3.5 text-[var(--accent)]" />
                    )}
                    <span>
                      {isEnhancing
                        ? t.enhancing
                        : meeting.enhancedNotes.trim().length > 0
                        ? t.postRecEnhancedDone
                        : t.postRecEnhanceNotes}
                    </span>
                  </button>

                  {/* 3. Extract action items */}
                  <button
                    type="button"
                    disabled={isExtractingActions}
                    onClick={handleDockExtractActions}
                    className="cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg bg-[var(--accent)] px-3 py-1.5 font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
                  >
                    {isExtractingActions ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <ListChecks className="h-3.5 w-3.5" />
                    )}
                    <span>
                      {isExtractingActions
                        ? t.extractingActions
                        : actionItems.length > 0
                        ? t.postRecExtractedDone(actionItems.length)
                        : t.postRecExtractActions}
                    </span>
                  </button>
                </div>
              </div>
            )}

          {isRecordingThis && recordingStatus.warning && (
            <div className="mt-4 flex items-center justify-between gap-3 rounded-lg border border-[var(--border)] bg-[var(--bg-sidebar)] px-3.5 py-2.5 text-scale-sm text-[var(--text-secondary)]">
              <span>
                {formatRecordingWarning(recordingStatus.warning, t)}
              </span>
              <button
                type="button"
                onClick={onOpenSettings}
                className="shrink-0 font-medium text-[var(--accent)] hover:underline cursor-pointer"
              >
                {t.openSettings}
              </button>
            </div>
          )}

          {/* Main Content Area */}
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

            {viewMode === "actions" && (
              <ActionItemsView
                detail={detail}
                activeEngine={activeAiEngine}
                actionLanguage={actionLanguage}
                actionContext={actionContext}
                defaultActionContext={defaultActionContext}
                diagnostics={diagnostics}
                aiCliProviders={aiCliProviders}
                isExtracting={isExtractingActions}
                onChangeEngine={onChangeAiEngine}
                onChangeActionLanguage={setActionLanguage}
                onChangeActionContext={setActionContext}
                onExtractActions={onExtractActions}
                onAddManualAction={onAddManualAction}
                onUpdateActionItem={onUpdateActionItem}
                onBulkUpdateActionItems={onBulkUpdateActionItems}
                onBulkDeleteActionItems={onBulkDeleteActionItems}
                onSplitActionItem={onSplitActionItem}
                onMergeActionItems={onMergeActionItems}
                onDeleteActionItem={onDeleteActionItem}
                onOpenTicketModal={onOpenTicketModal}
                onOpenTicketUrl={onOpenTicketUrl}
                onOpenProjectPicker={onOpenProjectPicker}
                onJumpToSegment={onJumpToSegment}
              />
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

      {/* Soft bottom fade + Floating Dock (Record | Extract Actions | Enhance Notes) */}
      <div
        className="@container pointer-events-none absolute inset-x-0 bottom-0 flex justify-center px-3 pb-4 pt-8"
        style={{
          background:
            "linear-gradient(to top, var(--bg-canvas) 62%, transparent 100%)",
        }}
      >
        <div
          className="pointer-events-auto flex max-w-full flex-wrap items-center justify-center gap-1.5 @[560px]:gap-2 rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-2"
          style={{ boxShadow: "var(--shadow-float)" }}
        >
          <div className="flex shrink-0 items-center gap-1.5">
            {!isRecordingThis ? (
              <button
                type="button"
                onClick={onStartRecording}
                className="cn-transition flex items-center gap-2 whitespace-nowrap rounded-xl bg-[var(--bg-subtle)] px-2.5 @[520px]:px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
              >
                <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--recording)]" />
                <span>{t.recordCall}</span>
              </button>
            ) : (
              <>
                <button
                  type="button"
                  disabled={isStoppingRecording}
                  onClick={onStopRecording}
                  title={isStoppingRecording ? t.stoppingRecording : t.stopRecording}
                  className="cn-transition flex items-center gap-1.5 whitespace-nowrap rounded-xl bg-[var(--recording)] px-2.5 @[520px]:px-3 py-1.5 text-scale-sm font-medium text-white hover:opacity-90 disabled:opacity-70 cursor-pointer"
                >
                  {isStoppingRecording ? (
                    <Loader2 className="h-3 w-3 animate-spin" />
                  ) : (
                    <Square className="h-3 w-3 fill-current" />
                  )}
                  <span className="tabular-nums">
                    {isStoppingRecording
                      ? t.stoppingRecording
                      : formatDuration(elapsedSecs)}
                  </span>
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

                <button
                  type="button"
                  onClick={onToggleMicMute}
                  aria-label={isMicMuted ? t.unmuteMicTitle : t.muteMicTitle}
                  title={isMicMuted ? t.unmuteMicTitle : t.muteMicTitle}
                  className={`cn-transition flex items-center gap-1.5 rounded-lg p-1.5 text-scale-sm font-medium cursor-pointer ${
                    isMicMuted
                      ? "bg-[var(--recording-soft)] text-[var(--recording)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {isMicMuted ? (
                    <MicOff className="h-4 w-4 shrink-0" />
                  ) : (
                    <Mic className="h-4 w-4 shrink-0" />
                  )}
                </button>

                <div
                  className="hidden @[520px]:flex items-center gap-2 border-l border-[var(--border)] pl-2 text-scale-sm text-[var(--text-muted)]"
                  title={t.audioLevelsTitle}
                >
                  {!isMicMuted && (
                    <div className="flex items-center gap-1">
                      <div className="h-1.5 w-7 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                        <div
                          className="h-full rounded-full bg-[var(--accent)]"
                          style={{
                            width: `${Math.max(8, Math.round(micLevel * 100))}%`,
                          }}
                        />
                      </div>
                    </div>
                  )}
                  <div className="flex items-center gap-1">
                    <Volume2 className="h-3.5 w-3.5 text-[#2563EB]" />
                    <div className="h-1.5 w-7 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                      <div
                        className="h-full rounded-full bg-[#2563EB]"
                        style={{
                          width: `${Math.max(8, Math.round(sysLevel * 100))}%`,
                        }}
                      />
                    </div>
                  </div>
                  {filteredMicCount > 0 && (
                    <span
                      title={t.filteredMicTooltip(filteredMicCount)}
                      className="inline-flex items-center gap-0.5 text-[0.75rem] font-medium text-[var(--accent)] tabular-nums"
                    >
                      <ShieldCheck className="h-3.5 w-3.5" />
                      <span>{filteredMicCount}</span>
                    </span>
                  )}
                </div>
              </>
            )}
          </div>

          <div className="hidden h-5 w-px bg-[var(--border)] @[480px]:block" />

          {/* Prominent Extract Action Items CTA */}
          <button
            type="button"
            disabled={isExtractingActions}
            onClick={handleDockExtractActions}
            title={t.extractActionsDock}
            className="cn-transition flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 @[520px]:px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] disabled:opacity-60 cursor-pointer"
          >
            {isExtractingActions ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <ListChecks className="h-3.5 w-3.5" />
            )}
            <span>
              {isExtractingActions
                ? t.extractingActions
                : t.extractActionsDock}
            </span>
          </button>

          <div className="hidden h-5 w-px bg-[var(--border)] @[640px]:block" />

          {/* Template Picker + Enhance Notes CTA */}
          <div className="flex shrink-0 items-center gap-1.5 @[560px]:gap-2">
            {!isRecordingThis && (
              <select
                aria-label={t.templateAria}
                value={meeting.templateId || "executive_summary"}
                onChange={(e) => onUpdateField({ templateId: e.target.value })}
                className="cn-transition cn-select-compact hidden @[640px]:block max-w-[156px] rounded-lg border border-transparent bg-[var(--bg-subtle)] text-scale-sm text-[var(--text-primary)] hover:border-[var(--border-strong)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
              >
                {templates.map((tpl) => (
                  <option key={tpl.id} value={tpl.id}>
                    {t.templates[tpl.id] ?? tpl.name}
                  </option>
                ))}
              </select>
            )}

            <button
              type="button"
              disabled={isEnhancing}
              onClick={handleRunEnhance}
              className="cn-transition flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-xl bg-[var(--accent)] px-2.5 @[520px]:px-3.5 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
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
