import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Circle,
  ExternalLink,
  FolderGit2,
  GitMerge,
  Loader2,
  Minus,
  Plus,
  Quote,
  Scissors,
  SlidersHorizontal,
  Sparkles,
  Tag,
  Ticket,
  Trash2,
  X,
} from "lucide-react";
import { useI18n } from "../lib/i18n";
import type {
  ActionItem,
  AiCliProviderInfo,
  BulkUpdateActionItemsPayload,
  MeetingDetail,
  SystemDiagnostics,
  UpdateActionItemPayload,
} from "../types";

type ActionFilter = "all" | "pending" | "approved" | "ticket_created";

interface ActionItemsViewProps {
  detail: MeetingDetail;
  activeEngine: string;
  actionLanguage: string;
  actionContext: string;
  defaultActionContext: string;
  diagnostics: SystemDiagnostics | null;
  aiCliProviders: AiCliProviderInfo[];
  isExtracting: boolean;
  onChangeEngine: (engine: string) => void;
  onChangeActionLanguage: (lang: string) => void;
  onChangeActionContext: (ctx: string) => void;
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
  onOpenProjectPicker: () => void;
  onJumpToSegment: (segmentId: string) => void;
}

export const ActionItemsView: React.FC<ActionItemsViewProps> = ({
  detail,
  activeEngine,
  actionLanguage,
  actionContext,
  defaultActionContext,
  diagnostics,
  aiCliProviders,
  isExtracting,
  onChangeEngine,
  onChangeActionLanguage,
  onChangeActionContext,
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
  onOpenProjectPicker,
  onJumpToSegment,
}) => {
  const { t } = useI18n();
  const [filter, setFilter] = useState<ActionFilter>("all");
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [bulkBusy, setBulkBusy] = useState(false);
  const [bulkLabelInput, setBulkLabelInput] = useState("");
  const [drafts, setDrafts] = useState<
    Record<string, { title: string; description: string; labels: string }>
  >({});

  const { meeting, speakers, actionItems } = detail;
  const syncedServerRef = useRef<Record<string, string>>({});
  const lastClickedIdRef = useRef<string | null>(null);

  // Clear selection when switching meetings
  useEffect(() => {
    setSelectedIds(new Set());
    lastClickedIdRef.current = null;
  }, [meeting.id]);

  // Prune selection when items are deleted or merged
  useEffect(() => {
    const valid = new Set(actionItems.map((a) => a.id));
    setSelectedIds((prev) => {
      if (prev.size === 0) return prev;
      let changed = false;
      const next = new Set<string>();
      for (const id of prev) {
        if (valid.has(id)) next.add(id);
        else changed = true;
      }
      return changed ? next : prev;
    });
  }, [actionItems]);

  // Esc clears bulk selection cleanly
  useEffect(() => {
    if (selectedIds.size === 0) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSelectedIds(new Set());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selectedIds.size]);

  useEffect(() => {
    setDrafts((prev) => {
      const next: Record<
        string,
        { title: string; description: string; labels: string }
      > = {};
      const nextSigs: Record<string, string> = {};
      for (const a of actionItems) {
        const labelsStr = a.labels.join(", ");
        const sig = `${a.title}\0${a.description}\0${labelsStr}`;
        nextSigs[a.id] = sig;
        if (!prev[a.id] || syncedServerRef.current[a.id] !== sig) {
          next[a.id] = {
            title: a.title,
            description: a.description,
            labels: labelsStr,
          };
        } else {
          next[a.id] = prev[a.id];
        }
      }
      syncedServerRef.current = nextSigs;
      return next;
    });
  }, [actionItems]);

  const filteredItems = useMemo(() => {
    if (filter === "all") return actionItems;
    return actionItems.filter((a) => a.status === filter);
  }, [actionItems, filter]);

  const approvedUncreated = useMemo(
    () =>
      actionItems.filter((a) => a.status === "approved" && !a.ticketExternalId),
    [actionItems]
  );

  const selectedItems = useMemo(
    () => actionItems.filter((a) => selectedIds.has(a.id)),
    [actionItems, selectedIds]
  );

  const selectedUncreated = useMemo(
    () =>
      selectedItems.filter(
        (a) => a.status !== "ticket_created" && !a.ticketExternalId
      ),
    [selectedItems]
  );

  const visibleSelectedCount = useMemo(
    () => filteredItems.filter((a) => selectedIds.has(a.id)).length,
    [filteredItems, selectedIds]
  );

  const allVisibleSelected =
    filteredItems.length > 0 && visibleSelectedCount === filteredItems.length;
  const someVisibleSelected =
    visibleSelectedCount > 0 && visibleSelectedCount < filteredItems.length;

  const toggleSelectAllVisible = () => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (allVisibleSelected) {
        for (const item of filteredItems) next.delete(item.id);
      } else {
        for (const item of filteredItems) next.add(item.id);
      }
      return next;
    });
  };

  const toggleSelectItem = (
    itemId: string,
    e: React.MouseEvent<HTMLButtonElement>
  ) => {
    const isShift = e.shiftKey;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (isShift && lastClickedIdRef.current) {
        const ids = filteredItems.map((a) => a.id);
        const aIdx = ids.indexOf(lastClickedIdRef.current);
        const bIdx = ids.indexOf(itemId);
        if (aIdx >= 0 && bIdx >= 0) {
          const [start, end] = aIdx < bIdx ? [aIdx, bIdx] : [bIdx, aIdx];
          const shouldSelect = !prev.has(itemId);
          for (let i = start; i <= end; i++) {
            if (shouldSelect) next.add(ids[i]);
            else next.delete(ids[i]);
          }
          return next;
        }
      }
      if (next.has(itemId)) next.delete(itemId);
      else next.add(itemId);
      return next;
    });
    lastClickedIdRef.current = itemId;
  };

  const commitDraft = async (item: ActionItem) => {
    const draft = drafts[item.id];
    if (!draft) return;
    const parsedLabels = draft.labels
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const titleChanged =
      draft.title.trim().length > 0 && draft.title.trim() !== item.title;
    const descChanged = draft.description !== item.description;
    const labelsChanged = parsedLabels.join(",") !== item.labels.join(",");

    if (titleChanged || descChanged || labelsChanged) {
      await onUpdateActionItem({
        id: item.id,
        ...(titleChanged ? { title: draft.title.trim() } : {}),
        ...(descChanged ? { description: draft.description } : {}),
        ...(labelsChanged ? { labels: parsedLabels } : {}),
      });
    }
  };

  const runBulkUpdate = async (
    patch: Omit<BulkUpdateActionItemsPayload, "meetingId" | "ids">
  ) => {
    if (selectedUncreated.length === 0 || bulkBusy) return;
    setBulkBusy(true);
    try {
      await onBulkUpdateActionItems({
        meetingId: meeting.id,
        ids: selectedUncreated.map((a) => a.id),
        ...patch,
      });
    } finally {
      setBulkBusy(false);
    }
  };

  const handleBulkAddLabels = async () => {
    const labels = bulkLabelInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    if (labels.length === 0 || selectedUncreated.length === 0) return;
    setBulkLabelInput("");
    await runBulkUpdate({ addLabels: labels });
  };

  const handleBulkMerge = async () => {
    if (selectedUncreated.length < 2 || bulkBusy) return;
    setBulkBusy(true);
    try {
      for (const item of selectedUncreated) {
        await commitDraft(item);
      }
      await onMergeActionItems(selectedUncreated.map((a) => a.id));
      setSelectedIds(new Set());
    } finally {
      setBulkBusy(false);
    }
  };

  const handleBulkDelete = async () => {
    if (selectedItems.length === 0 || bulkBusy) return;
    setBulkBusy(true);
    try {
      await onBulkDeleteActionItems(selectedItems.map((a) => a.id));
      setSelectedIds(new Set());
    } finally {
      setBulkBusy(false);
    }
  };

  const handleBulkCreateTickets = async () => {
    if (selectedUncreated.length === 0) return;
    const prepared: ActionItem[] = [];
    for (const item of selectedUncreated) {
      await commitDraft(item);
      const draft = drafts[item.id];
      prepared.push(
        draft
          ? {
              ...item,
              title: draft.title.trim() || item.title,
              description: draft.description,
              labels: draft.labels
                .split(",")
                .map((s) => s.trim())
                .filter(Boolean),
            }
          : item
      );
    }
    onOpenTicketModal(prepared);
  };

  const providerLabel = (providerId: string | null) => {
    if (providerId === "github") return "GitHub";
    if (providerId === "linear") return "Linear";
    return providerId ?? "Ticket";
  };

  return (
    <div className="space-y-4">
      {/* Triage Toolbar: Destination + Engine + Language + Extract + Focus Context */}
      <div className="space-y-2.5 rounded-xl border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onOpenProjectPicker}
              className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] cursor-pointer"
            >
              <FolderGit2
                className={`h-3.5 w-3.5 shrink-0 ${
                  meeting.projectTargetId
                    ? "text-[var(--accent)]"
                    : "text-[var(--text-muted)]"
                }`}
              />
              <span className="max-w-[155px] truncate">
                {meeting.projectTargetId
                  ? `${providerLabel(meeting.projectProvider)} · ${
                      meeting.projectTargetName || meeting.projectTargetId
                    }`
                  : t.linkProjectAction}
              </span>
            </button>

            <select
              aria-label={t.actionEngineLabel}
              value={activeEngine}
              onChange={(e) => onChangeEngine(e.target.value)}
              className="cn-select-compact max-w-[162px] rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
            >
              {aiCliProviders.length > 0 ? (
                aiCliProviders.map((cli) => (
                  <option key={cli.id} value={cli.id}>
                    {cli.name}
                    {cli.installed ? " ✓" : ""}
                  </option>
                ))
              ) : (
                <>
                  <option value="claude_cli">
                    {t.aiClaudeCli}
                    {diagnostics?.claudeCliAvailable ? " ✓" : ""}
                  </option>
                  <option value="codex_cli">
                    {t.aiCodexCli}
                    {diagnostics?.codexCliAvailable ? " ✓" : ""}
                  </option>
                  <option value="agy_cli">{t.aiAgyCli}</option>
                  <option value="opencode_cli">{t.aiOpencodeCli}</option>
                  <option value="gemini_cli">{t.aiGeminiCli}</option>
                </>
              )}
              <option value="local_builtin">{t.aiLocalBuiltin}</option>
              <option value="ollama">{t.aiOllama}</option>
              <option value="openai_compatible">{t.aiOpenaiCompatible}</option>
            </select>

            <select
              aria-label={t.actionLangLabel}
              title={t.actionLangLabel}
              value={actionLanguage}
              onChange={(e) => onChangeActionLanguage(e.target.value)}
              className="cn-select-compact max-w-[172px] rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
            >
              <option value="transcript">{t.actionLangTranscript}</option>
              {t.languages
                .filter((lang) => lang.id !== "auto")
                .map((lang) => (
                  <option key={lang.id} value={lang.id}>
                    {lang.shortLabel}
                  </option>
                ))}
            </select>
          </div>

          <div className="ml-auto flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void onAddManualAction()}
              className="cn-transition inline-flex items-center gap-1 whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5" />
              <span>{t.newManualAction}</span>
            </button>

            <button
              type="button"
              disabled={isExtracting}
              onClick={() =>
                void onExtractActions(
                  activeEngine,
                  actionLanguage,
                  actionContext
                )
              }
              className="cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
            >
              {isExtracting ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              <span>
                {isExtracting ? t.extractingActions : t.extractActions}
              </span>
            </button>
          </div>
        </div>

        {/* Inline Relevance / Focus Context Input */}
        <div className="flex items-center gap-2 border-t border-[var(--border)] pt-2">
          <SlidersHorizontal className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
          <input
            type="text"
            aria-label={t.actionContextLabel}
            value={actionContext}
            onChange={(e) => onChangeActionContext(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !isExtracting) {
                e.preventDefault();
                void onExtractActions(
                  activeEngine,
                  actionLanguage,
                  actionContext
                );
              }
            }}
            placeholder={
              defaultActionContext.trim().length > 0
                ? t.actionContextDefaultHint
                : t.actionContextPlaceholder
            }
            className="min-w-0 flex-1 bg-transparent py-0.5 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          {actionContext.trim().length > 0 && (
            <button
              type="button"
              aria-label={t.actionContextClear}
              onClick={() => onChangeActionContext("")}
              className="cn-transition shrink-0 rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Filter Row + Master Select-All Checkbox */}
      {actionItems.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={toggleSelectAllVisible}
              disabled={filteredItems.length === 0}
              className="cn-transition inline-flex items-center gap-2 rounded-md py-1 text-scale-sm font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:opacity-50 cursor-pointer"
            >
              <span
                className="flex h-[18px] w-[18px] items-center justify-center rounded border"
                style={{
                  borderColor:
                    allVisibleSelected || someVisibleSelected
                      ? "var(--accent)"
                      : "var(--border-strong)",
                  backgroundColor:
                    allVisibleSelected || someVisibleSelected
                      ? "var(--accent)"
                      : "transparent",
                  color:
                    allVisibleSelected || someVisibleSelected
                      ? "var(--accent-ink)"
                      : "transparent",
                }}
              >
                {someVisibleSelected ? (
                  <Minus className="h-3 w-3 stroke-[2.75]" />
                ) : (
                  <Check className="h-3 w-3 stroke-[2.75]" />
                )}
              </span>
              <span className="whitespace-nowrap">{t.bulkSelectAll}</span>
            </button>

            <div className="inline-flex rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
              {(
                [
                  ["all", `${t.actionsFilterAll} (${actionItems.length})`],
                  [
                    "pending",
                    `${t.actionsFilterPending} (${
                      actionItems.filter((a) => a.status === "pending").length
                    })`,
                  ],
                  [
                    "approved",
                    `${t.actionsFilterApproved} (${approvedUncreated.length})`,
                  ],
                  [
                    "ticket_created",
                    `${t.actionsFilterCreated} (${
                      actionItems.filter((a) => a.status === "ticket_created")
                        .length
                    })`,
                  ],
                ] as [ActionFilter, string][]
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => setFilter(key)}
                  className={`cn-transition whitespace-nowrap rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                    filter === key
                      ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                      : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {selectedIds.size === 0 && approvedUncreated.length > 0 && (
            <button
              type="button"
              onClick={() => onOpenTicketModal(approvedUncreated)}
              className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer"
            >
              <Ticket className="h-3.5 w-3.5" />
              <span>{t.actionBatchCreate(approvedUncreated.length)}</span>
            </button>
          )}
        </div>
      )}

      {/* Contextual Bulk Actions Bar (shown when 1+ items are selected) */}
      {selectedIds.size > 0 && (
        <div
          className="space-y-2.5 rounded-xl border border-[var(--accent)]/40 bg-[var(--bg-surface)] px-3.5 py-3"
          style={{ boxShadow: "0 2px 10px rgba(0, 0, 0, 0.05)" }}
        >
          {/* Row 1: Count + Primary Bulk Operations (Create tickets, Merge, Delete) */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="text-scale-sm font-semibold text-[var(--accent)] tabular-nums">
                {t.bulkSelectedCount(selectedIds.size)}
              </span>
              <button
                type="button"
                onClick={() => setSelectedIds(new Set())}
                className="cn-transition inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-scale-sm text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                <X className="h-3 w-3" />
                <span>{t.bulkClearSelection}</span>
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              {selectedUncreated.length > 0 && (
                <button
                  type="button"
                  disabled={bulkBusy}
                  onClick={() => void handleBulkCreateTickets()}
                  className="cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
                >
                  <Ticket className="h-3.5 w-3.5" />
                  <span>{t.actionBatchCreate(selectedUncreated.length)}</span>
                </button>
              )}

              {selectedUncreated.length >= 2 && (
                <button
                  type="button"
                  disabled={bulkBusy}
                  title={t.actionMergeTitle}
                  onClick={() => void handleBulkMerge()}
                  className="cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] disabled:opacity-60 cursor-pointer"
                >
                  <GitMerge className="h-3.5 w-3.5" />
                  <span>{t.actionMergeSelected(selectedUncreated.length)}</span>
                </button>
              )}

              <button
                type="button"
                disabled={bulkBusy}
                onClick={() => void handleBulkDelete()}
                className="cn-transition inline-flex items-center gap-1.5 whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--recording)] hover:border-[var(--recording)]/40 hover:bg-[var(--recording-soft)] disabled:opacity-60 cursor-pointer"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>{t.bulkDelete(selectedItems.length)}</span>
              </button>
            </div>
          </div>

          {/* Row 2: Bulk Field Updates (Status, Assignee, Priority, Labels) */}
          {selectedUncreated.length > 0 && (
            <div className="flex flex-wrap items-center gap-2 border-t border-[var(--border)] pt-2.5">
              <div className="inline-flex rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] p-0.5 text-scale-sm">
                <button
                  type="button"
                  disabled={bulkBusy}
                  onClick={() => void runBulkUpdate({ status: "approved" })}
                  className="cn-transition inline-flex items-center gap-1 whitespace-nowrap rounded-md px-2 py-1 font-medium text-[var(--text-secondary)] hover:bg-[var(--accent-soft)] hover:text-[var(--accent)] disabled:opacity-60 cursor-pointer"
                >
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  <span>{t.bulkApprove}</span>
                </button>
                <button
                  type="button"
                  disabled={bulkBusy}
                  onClick={() => void runBulkUpdate({ status: "pending" })}
                  className="cn-transition inline-flex items-center gap-1 whitespace-nowrap rounded-md px-2 py-1 font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] disabled:opacity-60 cursor-pointer"
                >
                  <Circle className="h-3.5 w-3.5" />
                  <span>{t.bulkMarkPending}</span>
                </button>
              </div>

              <select
                aria-label={t.bulkAssignPlaceholder}
                disabled={bulkBusy}
                value=""
                onChange={(e) => {
                  const val = e.target.value;
                  if (val === "__clear__") {
                    void runBulkUpdate({ assignee: "" });
                  } else if (val) {
                    void runBulkUpdate({ assignee: val });
                  }
                }}
                className="cn-select-compact max-w-[148px] rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer disabled:opacity-60"
              >
                <option value="" disabled>
                  {t.bulkAssignPlaceholder}
                </option>
                <option value="__clear__">{t.actionUnassigned}</option>
                {speakers.map((s) => (
                  <option key={s.id} value={s.label}>
                    {s.label}
                  </option>
                ))}
              </select>

              <select
                aria-label={t.bulkPriorityPlaceholder}
                disabled={bulkBusy}
                value=""
                onChange={(e) => {
                  if (e.target.value) {
                    void runBulkUpdate({ priority: e.target.value });
                  }
                }}
                className="cn-select-compact max-w-[132px] rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer disabled:opacity-60"
              >
                <option value="" disabled>
                  {t.bulkPriorityPlaceholder}
                </option>
                <option value="urgent">{t.actionPriorityUrgent}</option>
                <option value="high">{t.actionPriorityHigh}</option>
                <option value="medium">{t.actionPriorityMedium}</option>
                <option value="low">{t.actionPriorityLow}</option>
              </select>

              <form
                className="flex items-center gap-1"
                onSubmit={(e) => {
                  e.preventDefault();
                  void handleBulkAddLabels();
                }}
              >
                <div className="relative flex items-center">
                  <Tag className="pointer-events-none absolute left-2 h-3.5 w-3.5 text-[var(--text-muted)]" />
                  <input
                    type="text"
                    disabled={bulkBusy}
                    value={bulkLabelInput}
                    onChange={(e) => setBulkLabelInput(e.target.value)}
                    placeholder={t.bulkAddLabelPlaceholder}
                    className="h-8 w-[124px] rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] pl-7 pr-2 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>
                {bulkLabelInput.trim().length > 0 && (
                  <button
                    type="submit"
                    disabled={bulkBusy}
                    className="cn-transition h-8 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2 text-scale-sm font-medium text-[var(--accent)] hover:border-[var(--accent)] cursor-pointer"
                  >
                    {t.bulkAddLabelBtn}
                  </button>
                )}
              </form>
            </div>
          )}
        </div>
      )}

      {/* Action Items Triage List */}
      {actionItems.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-strong)] px-6 py-12 text-center">
          <p className="text-scale-body font-medium text-[var(--text-primary)]">
            {t.actionsEmptyTitle}
          </p>
          <p className="mx-auto mt-1.5 max-w-[50ch] text-scale-sm text-[var(--text-secondary)]">
            {t.actionsEmptyBody}
          </p>
          <button
            type="button"
            disabled={isExtracting}
            onClick={() =>
              void onExtractActions(activeEngine, actionLanguage, actionContext)
            }
            className="cn-transition mt-5 inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-4 py-2 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
          >
            {isExtracting ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : (
              <Sparkles className="h-4 w-4" />
            )}
            <span>{isExtracting ? t.extractingActions : t.extractActions}</span>
          </button>
        </div>
      ) : (
        <div className="divide-y divide-[var(--border)] border-t border-[var(--border)]">
          {filteredItems.map((item) => {
            const isCreated = item.status === "ticket_created";
            const isApproved = item.status === "approved";
            const isSelected = selectedIds.has(item.id);
            const expanded = Boolean(expandedIds[item.id]);
            const draft = drafts[item.id] ?? {
              title: item.title,
              description: item.description,
              labels: item.labels.join(", "),
            };

            return (
              <article
                key={item.id}
                className={`cn-transition -mx-2 rounded-lg px-2 py-4 space-y-2.5 ${
                  isSelected ? "bg-[var(--accent-soft)]/55" : ""
                }`}
              >
                {/* Title + Multi-Select Checkbox */}
                <div className="flex items-start gap-3">
                  <button
                    type="button"
                    aria-label={t.bulkSelectItemAria}
                    aria-pressed={isSelected}
                    onClick={(e) => toggleSelectItem(item.id, e)}
                    className="cn-transition mt-1 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded border cursor-pointer"
                    style={{
                      borderColor: isSelected
                        ? "var(--accent)"
                        : "var(--border-strong)",
                      backgroundColor: isSelected
                        ? "var(--accent)"
                        : "transparent",
                      color: isSelected ? "var(--accent-ink)" : "transparent",
                    }}
                  >
                    <Check className="h-3 w-3 stroke-[2.75]" />
                  </button>

                  <textarea
                    rows={draft.title.length > 68 ? 2 : 1}
                    disabled={isCreated}
                    value={draft.title}
                    placeholder={t.actionTitlePlaceholder}
                    onChange={(e) => {
                      e.currentTarget.style.height = "auto";
                      e.currentTarget.style.height = `${e.currentTarget.scrollHeight}px`;
                      setDrafts((prev) => ({
                        ...prev,
                        [item.id]: { ...draft, title: e.target.value },
                      }));
                    }}
                    onBlur={() => void commitDraft(item)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        e.currentTarget.blur();
                      }
                    }}
                    className={`min-w-0 flex-1 resize-none overflow-hidden rounded bg-transparent text-scale-body font-medium leading-snug focus:bg-[var(--bg-surface)] focus:outline-none ${
                      isCreated
                        ? "text-[var(--text-secondary)]"
                        : "text-[var(--text-primary)]"
                    }`}
                  />
                </div>

                {/* Source Quote (click jumps directly to the turn in adjacent Transcript panel) */}
                {item.sourceQuote && (
                  <div className="pl-7">
                    <button
                      type="button"
                      disabled={!item.sourceSegmentId}
                      onClick={() => {
                        if (item.sourceSegmentId) {
                          onJumpToSegment(item.sourceSegmentId);
                        }
                      }}
                      title={
                        item.sourceSegmentId ? t.actionJumpToQuote : undefined
                      }
                      className={`cn-transition flex items-start gap-2 border-l-2 border-[var(--border-strong)] pl-2.5 text-left text-scale-sm text-[var(--text-secondary)] ${
                        item.sourceSegmentId
                          ? "hover:border-[var(--accent)] hover:text-[var(--text-primary)] cursor-pointer"
                          : "cursor-default"
                      }`}
                    >
                      <Quote className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
                      <span className="line-clamp-2 whitespace-pre-line">
                        {item.sourceQuote}
                      </span>
                    </button>
                  </div>
                )}

                {/* Inline Labels Preview (when collapsed and labels exist) */}
                {!expanded && item.labels.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5 pl-7">
                    {item.labels.map((lbl) => (
                      <span
                        key={lbl}
                        className="rounded-md bg-[var(--bg-subtle)] px-2 py-0.5 text-[0.75rem] font-medium text-[var(--text-secondary)]"
                      >
                        {lbl}
                      </span>
                    ))}
                  </div>
                )}

                {/* Controls Row: Approval Status + Assignee + Priority + Split + Details + Create Ticket */}
                <div className="flex flex-wrap items-center justify-between gap-2 pl-7">
                  <div className="flex flex-wrap items-center gap-2">
                    {!isCreated && (
                      <button
                        type="button"
                        aria-label={t.actionApproveAria}
                        onClick={() =>
                          void onUpdateActionItem({
                            id: item.id,
                            status: isApproved ? "pending" : "approved",
                          })
                        }
                        className={`cn-transition inline-flex items-center gap-1 rounded-md border px-2 py-1 text-scale-sm font-medium cursor-pointer ${
                          isApproved
                            ? "border-[var(--accent)]/40 bg-[var(--accent-soft)] text-[var(--accent)]"
                            : "border-[var(--border)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
                        }`}
                      >
                        {isApproved ? (
                          <CheckCircle2 className="h-3.5 w-3.5" />
                        ) : (
                          <Circle className="h-3.5 w-3.5" />
                        )}
                        <span>
                          {isApproved
                            ? t.actionStatusApproved
                            : t.actionStatusPending}
                        </span>
                      </button>
                    )}

                    <select
                      aria-label="Assignee"
                      disabled={isCreated}
                      value={item.assignee}
                      onChange={(e) =>
                        void onUpdateActionItem({
                          id: item.id,
                          assignee: e.target.value,
                        })
                      }
                      className="cn-select-compact max-w-[140px] rounded-md border border-[var(--border)] bg-[var(--bg-surface)] text-scale-sm text-[var(--text-secondary)] cursor-pointer disabled:opacity-60"
                    >
                      <option value="">{t.actionUnassigned}</option>
                      {speakers.map((s) => (
                        <option key={s.id} value={s.label}>
                          {s.label}
                        </option>
                      ))}
                      {item.assignee &&
                        !speakers.some((s) => s.label === item.assignee) && (
                          <option value={item.assignee}>{item.assignee}</option>
                        )}
                    </select>

                    <select
                      aria-label="Priority"
                      disabled={isCreated}
                      value={item.priority || "medium"}
                      onChange={(e) =>
                        void onUpdateActionItem({
                          id: item.id,
                          priority: e.target.value,
                        })
                      }
                      className="cn-select-compact rounded-md border border-[var(--border)] bg-[var(--bg-surface)] text-scale-sm text-[var(--text-secondary)] cursor-pointer disabled:opacity-60"
                    >
                      <option value="urgent">{t.actionPriorityUrgent}</option>
                      <option value="high">{t.actionPriorityHigh}</option>
                      <option value="medium">{t.actionPriorityMedium}</option>
                      <option value="low">{t.actionPriorityLow}</option>
                    </select>

                    {!isCreated && (
                      <button
                        type="button"
                        title={t.actionSplitTitle}
                        onClick={async () => {
                          await commitDraft(item);
                          await onSplitActionItem(item.id);
                        }}
                        className="cn-transition inline-flex items-center gap-1 rounded-md px-2 py-1 text-scale-sm text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                      >
                        <Scissors className="h-3.5 w-3.5" />
                        <span>{t.actionSplit}</span>
                      </button>
                    )}

                    <button
                      type="button"
                      onClick={() =>
                        setExpandedIds((prev) => ({
                          ...prev,
                          [item.id]: !prev[item.id],
                        }))
                      }
                      className="cn-transition inline-flex items-center gap-0.5 rounded-md px-2 py-1 text-scale-sm text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                    >
                      <span>
                        {expanded ? t.actionHideDetails : t.actionShowDetails}
                      </span>
                      {expanded ? (
                        <ChevronUp className="h-3.5 w-3.5" />
                      ) : (
                        <ChevronDown className="h-3.5 w-3.5" />
                      )}
                    </button>
                  </div>

                  <div className="flex items-center gap-2">
                    {isCreated && item.ticketUrl ? (
                      <button
                        type="button"
                        onClick={() => onOpenTicketUrl(item.ticketUrl!)}
                        className="cn-transition inline-flex items-center gap-1.5 text-scale-sm font-medium text-[var(--accent)] hover:underline cursor-pointer"
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                        <span>
                          {providerLabel(item.ticketProvider)}{" "}
                          {item.ticketExternalId}
                        </span>
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={async () => {
                          await commitDraft(item);
                          onOpenTicketModal([
                            {
                              ...item,
                              title: draft.title.trim() || item.title,
                              description: draft.description,
                              labels: draft.labels
                                .split(",")
                                .map((s) => s.trim())
                                .filter(Boolean),
                            },
                          ]);
                        }}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-1 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                      >
                        <Ticket className="h-3.5 w-3.5" />
                        <span>{t.actionCreateTicket}</span>
                      </button>
                    )}

                    <button
                      type="button"
                      aria-label={t.actionDeleteAria}
                      onClick={() => void onDeleteActionItem(item.id)}
                      className="cn-transition rounded p-1 text-[var(--text-muted)] hover:bg-[var(--recording-soft)] hover:text-[var(--recording)] cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {/* Expandable Description & Labels Editor */}
                {expanded && (
                  <div className="space-y-2.5 pl-7 pt-1">
                    <textarea
                      rows={4}
                      disabled={isCreated}
                      value={draft.description}
                      placeholder={t.actionDescriptionPlaceholder}
                      onChange={(e) =>
                        setDrafts((prev) => ({
                          ...prev,
                          [item.id]: { ...draft, description: e.target.value },
                        }))
                      }
                      onBlur={() => void commitDraft(item)}
                      className="w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] p-3 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none disabled:opacity-70"
                    />
                    <input
                      type="text"
                      disabled={isCreated}
                      value={draft.labels}
                      placeholder={t.actionLabelsPlaceholder}
                      onChange={(e) =>
                        setDrafts((prev) => ({
                          ...prev,
                          [item.id]: { ...draft, labels: e.target.value },
                        }))
                      }
                      onBlur={() => void commitDraft(item)}
                      className="w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none disabled:opacity-70"
                    />
                  </div>
                )}
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
};
