import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  FileAudio,
  ListTodo,
  Loader2,
  Mic,
  Plus,
  Search,
  Send,
  Sparkles,
  Ticket,
  Trash2,
  Users,
  Volume2,
  X,
} from "lucide-react";
import type {
  ActionItem,
  ChatMessage,
  MeetingDetail,
  Speaker,
  TranscriptSegment,
  UpdateActionItemPayload,
} from "../types";
import {
  formatDurationShort,
  formatTimestampMs,
  getInitials,
  SPEAKER_SWATCHES,
} from "../lib/format";
import { useI18n } from "../lib/i18n";

type DrawerTab = "transcript" | "actions" | "speakers" | "ask";

interface TranscriptDrawerProps {
  detail: MeetingDetail | null;
  isRecordingThis: boolean;
  isImportingAudio: boolean;
  isExtractingActions: boolean;
  onClose: () => void;
  onRenameSpeaker: (
    speakerId: string,
    newLabel: string,
    newColor?: string
  ) => Promise<void>;
  onMergeSpeakers: (
    sourceSpeakerId: string,
    targetSpeakerId: string
  ) => Promise<void>;
  onReassignSegment: (
    segmentId: string,
    newSpeakerId: string
  ) => Promise<void>;
  onUpdateSegmentText: (segmentId: string, newText: string) => Promise<void>;
  onCiteSegment: (seg: TranscriptSegment) => void;
  onCreateActionFromSegment: (seg: TranscriptSegment) => Promise<void>;
  onExtractActions: () => Promise<void>;
  onAddManualAction: () => Promise<void>;
  onUpdateActionItem: (payload: UpdateActionItemPayload) => Promise<void>;
  onDeleteActionItem: (id: string) => Promise<void>;
  onOpenTicketModal: (items: ActionItem[]) => void;
  onOpenTicketUrl: (url: string) => void;
  onImportAudio: () => void;
  onAskQuestion: (
    question: string,
    history: ChatMessage[]
  ) => Promise<string>;
}

export const TranscriptDrawer: React.FC<TranscriptDrawerProps> = ({
  detail,
  isRecordingThis,
  isImportingAudio,
  isExtractingActions,
  onClose,
  onRenameSpeaker,
  onMergeSpeakers,
  onReassignSegment,
  onUpdateSegmentText,
  onCiteSegment,
  onCreateActionFromSegment,
  onExtractActions,
  onAddManualAction,
  onUpdateActionItem,
  onDeleteActionItem,
  onOpenTicketModal,
  onOpenTicketUrl,
  onImportAudio,
  onAskQuestion,
}) => {
  const { t } = useI18n();
  const [activeTab, setActiveTab] = useState<DrawerTab>("transcript");
  const [filterText, setFilterText] = useState("");
  const [filterSpeakerId, setFilterSpeakerId] = useState("all");
  const [openPopoverSegId, setOpenPopoverSegId] = useState<string | null>(null);
  const [editingSegId, setEditingSegId] = useState<string | null>(null);
  const [editingSegText, setEditingSegText] = useState("");
  const [speakerDrafts, setSpeakerDrafts] = useState<Record<string, string>>({});

  // Action items inline edit drafts & expanded details
  const [expandedActionIds, setExpandedActionIds] = useState<
    Record<string, boolean>
  >({});
  const [actionDrafts, setActionDrafts] = useState<
    Record<string, { title: string; description: string; labels: string }>
  >({});

  const [chatHistory, setChatHistory] = useState<ChatMessage[]>([]);
  const [chatInput, setChatInput] = useState("");
  const [asking, setAsking] = useState(false);

  const listEndRef = useRef<HTMLDivElement | null>(null);
  const lastMeetingIdRef = useRef<string | null>(null);

  useEffect(() => {
    if (!detail) return;
    if (lastMeetingIdRef.current !== detail.meeting.id) {
      lastMeetingIdRef.current = detail.meeting.id;
      setFilterText("");
      setFilterSpeakerId("all");
      setOpenPopoverSegId(null);
      setEditingSegId(null);
      setExpandedActionIds({});
      setChatHistory([]);
    }

    const drafts: Record<string, string> = {};
    for (const s of detail.speakers) {
      drafts[s.id] = s.label;
    }
    setSpeakerDrafts(drafts);

    setActionDrafts((prev) => {
      const next: Record<
        string,
        { title: string; description: string; labels: string }
      > = {};
      for (const a of detail.actionItems) {
        next[a.id] = prev[a.id] ?? {
          title: a.title,
          description: a.description,
          labels: a.labels.join(", "),
        };
      }
      return next;
    });
  }, [detail]);

  useEffect(() => {
    if (isRecordingThis && activeTab === "transcript") {
      listEndRef.current?.scrollIntoView({ behavior: "smooth" });
    }
  }, [detail?.segments.length, isRecordingThis, activeTab]);

  const filteredSegments = useMemo(() => {
    if (!detail) return [];
    const q = filterText.trim().toLowerCase();
    return detail.segments.filter((seg) => {
      if (filterSpeakerId !== "all" && seg.speakerId !== filterSpeakerId) {
        return false;
      }
      if (!q) return true;
      return (
        seg.text.toLowerCase().includes(q) ||
        seg.speakerLabel.toLowerCase().includes(q)
      );
    });
  }, [detail, filterText, filterSpeakerId]);

  const totalTalkSecs = useMemo(() => {
    if (!detail) return 0;
    return detail.speakers.reduce(
      (acc, s) => acc + Math.max(0, s.totalTalkSecs),
      0
    );
  }, [detail]);

  if (!detail) return null;

  const { speakers, actionItems } = detail;
  const approvedForBatch = actionItems.filter(
    (a) => a.status === "approved" && !a.ticketExternalId
  );

  const submitQuestion = async (question: string) => {
    const trimmed = question.trim();
    if (!trimmed || asking) return;
    const nextHistory: ChatMessage[] = [
      ...chatHistory,
      { role: "user", content: trimmed },
    ];
    setChatHistory(nextHistory);
    setChatInput("");
    setAsking(true);
    try {
      const answer = await onAskQuestion(trimmed, nextHistory);
      setChatHistory([...nextHistory, { role: "assistant", content: answer }]);
    } catch (err) {
      setChatHistory([
        ...nextHistory,
        {
          role: "assistant",
          content: `${t.askErrorPrefix} ${String(err)}`,
        },
      ]);
    } finally {
      setAsking(false);
    }
  };

  const commitActionDraft = async (item: ActionItem) => {
    const draft = actionDrafts[item.id];
    if (!draft) return;
    const parsedLabels = draft.labels
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const titleChanged = draft.title.trim() && draft.title.trim() !== item.title;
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

  const providerBadgeLabel = (providerId: string | null) => {
    if (providerId === "github") return "GitHub";
    if (providerId === "linear") return "Linear";
    return providerId ?? "Ticket";
  };

  return (
    <aside className="flex h-full w-full flex-col border-l border-[var(--border)] bg-[var(--bg-surface)]">
      {/* Drawer Header + Connected Tabs */}
      <div className="flex items-center justify-between gap-1.5 border-b border-[var(--border)] px-3 py-2.5">
        <div
          role="tablist"
          aria-label={t.drawerAria}
          className="inline-flex min-w-0 overflow-x-auto rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm"
        >
          {(
            [
              ["transcript", t.drawerTranscript],
              ["actions", t.drawerActions(actionItems.length)],
              ["speakers", t.drawerSpeakers(speakers.length)],
              ["ask", t.drawerAsk],
            ] as [DrawerTab, string][]
          ).map(([tab, label]) => {
            const active = activeTab === tab;
            return (
              <button
                key={tab}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setActiveTab(tab)}
                className={`cn-transition whitespace-nowrap rounded-md px-2 py-1 font-medium cursor-pointer ${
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

        <button
          type="button"
          onClick={onClose}
          aria-label={t.closePanel}
          className="cn-transition shrink-0 rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* TAB 1: LIVE TRANSCRIPT */}
      {activeTab === "transcript" && (
        <div className="flex flex-1 flex-col min-h-0">
          <div className="flex items-center gap-2 border-b border-[var(--border)] px-3.5 py-2.5">
            <div className="relative flex-1">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
              <input
                type="text"
                value={filterText}
                onChange={(e) => setFilterText(e.target.value)}
                placeholder={t.filterDialoguePlaceholder}
                className="cn-transition w-full rounded-md border border-[var(--border)] bg-[var(--bg-canvas)] py-1 pl-8 pr-2 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
              />
            </div>

            <select
              aria-label={t.filterSpeakerAria}
              value={filterSpeakerId}
              onChange={(e) => setFilterSpeakerId(e.target.value)}
              className="cn-transition cn-select-compact max-w-[120px] rounded-md border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
            >
              <option value="all">{t.allSpeakers}</option>
              {speakers.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.label}
                </option>
              ))}
            </select>

            <button
              type="button"
              disabled={isImportingAudio}
              onClick={onImportAudio}
              title={t.importAudioTitle}
              className="cn-transition flex shrink-0 items-center gap-1 rounded-md border border-[var(--border)] bg-[var(--bg-canvas)] px-2 py-1.5 text-scale-sm text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] disabled:opacity-50 cursor-pointer"
            >
              {isImportingAudio ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <FileAudio className="h-3.5 w-3.5" />
              )}
            </button>
          </div>

          <div className="flex-1 overflow-y-auto px-4 py-3">
            {filteredSegments.length === 0 ? (
              <div className="py-12 text-center">
                <p className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {detail.segments.length === 0
                    ? t.waitingAudioTitle
                    : t.noMatchingSegmentsTitle}
                </p>
                <p className="mx-auto mt-1.5 max-w-[30ch] text-scale-sm text-[var(--text-muted)]">
                  {detail.segments.length === 0
                    ? t.waitingAudioBody
                    : t.noMatchingSegmentsBody}
                </p>
              </div>
            ) : (
              <div className="space-y-4">
                {filteredSegments.map((seg) => {
                  const isEditing = editingSegId === seg.id;
                  const popoverOpen = openPopoverSegId === seg.id;

                  return (
                    <div key={seg.id} className="group relative">
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2 min-w-0">
                          <span
                            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold text-white"
                            style={{ backgroundColor: seg.speakerColor }}
                          >
                            {getInitials(seg.speakerLabel)}
                          </span>

                          <button
                            type="button"
                            onClick={() =>
                              setOpenPopoverSegId(popoverOpen ? null : seg.id)
                            }
                            className="cn-transition truncate text-scale-sm font-semibold text-[var(--text-primary)] hover:underline cursor-pointer"
                            title={t.changeSpeakerTitle}
                          >
                            {seg.speakerLabel}
                          </button>

                          <span
                            className="flex items-center gap-1 text-scale-sm text-[var(--text-muted)] tabular-nums"
                            title={
                              seg.source === "mic"
                                ? t.sourceMicTitle
                                : t.sourceSystemTitle
                            }
                          >
                            {seg.source === "mic" ? (
                              <Mic className="h-3 w-3" />
                            ) : (
                              <Volume2 className="h-3 w-3" />
                            )}
                            {formatTimestampMs(seg.startMs)}
                          </span>
                        </div>

                        <div className="cn-transition flex items-center gap-0.5 opacity-0 group-hover:opacity-100 focus-within:opacity-100">
                          <button
                            type="button"
                            onClick={() => onCiteSegment(seg)}
                            title={t.citeTitle}
                            className="flex items-center gap-0.5 rounded px-1.5 py-0.5 text-scale-sm text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                          >
                            <Plus className="h-3 w-3" />
                            <span>{t.cite}</span>
                          </button>
                          <button
                            type="button"
                            onClick={async () => {
                              await onCreateActionFromSegment(seg);
                              setActiveTab("actions");
                            }}
                            title={t.addActionTitle}
                            className="flex items-center gap-0.5 rounded px-1.5 py-0.5 text-scale-sm text-[var(--accent)] hover:bg-[var(--accent-soft)] cursor-pointer"
                          >
                            <ListTodo className="h-3 w-3" />
                            <span>{t.addActionShort}</span>
                          </button>
                        </div>
                      </div>

                      {popoverOpen && (
                        <div className="mt-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] p-2.5 text-scale-sm">
                          <div className="mb-1.5 font-medium text-[var(--text-secondary)]">
                            {t.assignTurnTo}
                          </div>
                          <div className="flex flex-wrap gap-1.5">
                            {speakers.map((s) => (
                              <button
                                key={s.id}
                                type="button"
                                onClick={async () => {
                                  await onReassignSegment(seg.id, s.id);
                                  setOpenPopoverSegId(null);
                                }}
                                className={`cn-transition flex items-center gap-1.5 rounded-md border px-2 py-1 cursor-pointer ${
                                  s.id === seg.speakerId
                                    ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--text-primary)]"
                                    : "border-[var(--border)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                                }`}
                              >
                                <span
                                  className="h-2 w-2 rounded-full"
                                  style={{ backgroundColor: s.color }}
                                />
                                <span>{s.label}</span>
                              </button>
                            ))}
                          </div>
                        </div>
                      )}

                      <div className="mt-1 pl-8">
                        {isEditing ? (
                          <div className="space-y-1.5">
                            <textarea
                              value={editingSegText}
                              onChange={(e) => setEditingSegText(e.target.value)}
                              rows={3}
                              className="w-full rounded-md border border-[var(--accent)] bg-[var(--bg-canvas)] p-2 text-scale-sm text-[var(--text-primary)] focus:outline-none"
                            />
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={async () => {
                                  await onUpdateSegmentText(
                                    seg.id,
                                    editingSegText
                                  );
                                  setEditingSegId(null);
                                }}
                                className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-scale-sm font-medium text-[var(--accent-ink)] cursor-pointer"
                              >
                                {t.save}
                              </button>
                              <button
                                type="button"
                                onClick={() => setEditingSegId(null)}
                                className="text-scale-sm text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                              >
                                {t.cancel}
                              </button>
                            </div>
                          </div>
                        ) : (
                          <p
                            onDoubleClick={() => {
                              setEditingSegId(seg.id);
                              setEditingSegText(seg.text);
                            }}
                            title={t.doubleClickToEdit}
                            className="text-scale-body text-[var(--text-primary)]"
                          >
                            {seg.text}
                          </p>
                        )}
                      </div>
                    </div>
                  );
                })}
                <div ref={listEndRef} />
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 2: ACTION ITEMS REVIEW & TICKET CREATION */}
      {activeTab === "actions" && (
        <div className="flex flex-1 flex-col min-h-0">
          {/* Action bar */}
          <div className="flex items-center justify-between gap-2 border-b border-[var(--border)] px-3.5 py-2.5">
            <button
              type="button"
              disabled={isExtractingActions}
              onClick={() => void onExtractActions()}
              className="cn-transition inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
            >
              {isExtractingActions ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              <span>
                {isExtractingActions
                  ? t.extractingActions
                  : t.extractActions}
              </span>
            </button>

            <button
              type="button"
              onClick={() => void onAddManualAction()}
              className="cn-transition inline-flex shrink-0 items-center gap-1 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5" />
              <span>{t.newManualAction}</span>
            </button>
          </div>

          {/* Action Items List */}
          <div className="flex-1 overflow-y-auto px-3.5 py-3">
            {actionItems.length === 0 ? (
              <div className="py-12 text-center">
                <p className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.actionsEmptyTitle}
                </p>
                <p className="mx-auto mt-1.5 max-w-[32ch] text-scale-sm text-[var(--text-muted)]">
                  {t.actionsEmptyBody}
                </p>
              </div>
            ) : (
              <div className="divide-y divide-[var(--border)]">
                {actionItems.map((item) => {
                  const isCreated = item.status === "ticket_created";
                  const isApproved = item.status === "approved";
                  const expanded = Boolean(expandedActionIds[item.id]);
                  const draft = actionDrafts[item.id] ?? {
                    title: item.title,
                    description: item.description,
                    labels: item.labels.join(", "),
                  };

                  return (
                    <div key={item.id} className="py-3.5 first:pt-0 space-y-2">
                      {/* Top row: Approve toggle + editable title */}
                      <div className="flex items-start gap-2">
                        <button
                          type="button"
                          disabled={isCreated}
                          aria-label={t.actionApproveAria}
                          onClick={() =>
                            void onUpdateActionItem({
                              id: item.id,
                              status: isApproved ? "pending" : "approved",
                            })
                          }
                          className="cn-transition mt-1 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded border cursor-pointer disabled:cursor-default"
                          style={{
                            borderColor:
                              isApproved || isCreated
                                ? "var(--accent)"
                                : "var(--border-strong)",
                            backgroundColor:
                              isApproved || isCreated
                                ? "var(--accent)"
                                : "transparent",
                            color:
                              isApproved || isCreated
                                ? "var(--accent-ink)"
                                : "transparent",
                          }}
                        >
                          <Check className="h-3 w-3 stroke-[2.5]" />
                        </button>

                        <input
                          type="text"
                          value={draft.title}
                          disabled={isCreated}
                          placeholder={t.actionTitlePlaceholder}
                          onChange={(e) =>
                            setActionDrafts((prev) => ({
                              ...prev,
                              [item.id]: { ...draft, title: e.target.value },
                            }))
                          }
                          onBlur={() => void commitActionDraft(item)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") {
                              e.currentTarget.blur();
                            }
                          }}
                          className={`min-w-0 flex-1 rounded bg-transparent text-scale-sm font-medium focus:bg-[var(--bg-canvas)] focus:outline-none ${
                            isCreated
                              ? "text-[var(--text-secondary)]"
                              : "text-[var(--text-primary)]"
                          }`}
                        />
                      </div>

                      {/* Metadata row: Assignee + Priority + Details toggle */}
                      <div className="flex flex-wrap items-center justify-between gap-2 pl-6">
                        <div className="flex items-center gap-1.5">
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
                            className="cn-select-compact max-w-[120px] rounded border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] cursor-pointer disabled:opacity-60"
                          >
                            <option value="">{t.actionUnassigned}</option>
                            {speakers.map((s) => (
                              <option key={s.id} value={s.label}>
                                {s.label}
                              </option>
                            ))}
                            {item.assignee &&
                              !speakers.some((s) => s.label === item.assignee) && (
                                <option value={item.assignee}>
                                  {item.assignee}
                                </option>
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
                            className="cn-select-compact rounded border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] cursor-pointer disabled:opacity-60"
                          >
                            <option value="urgent">
                              {t.actionPriorityUrgent}
                            </option>
                            <option value="high">{t.actionPriorityHigh}</option>
                            <option value="medium">
                              {t.actionPriorityMedium}
                            </option>
                            <option value="low">{t.actionPriorityLow}</option>
                          </select>
                        </div>

                        <button
                          type="button"
                          onClick={() =>
                            setExpandedActionIds((prev) => ({
                              ...prev,
                              [item.id]: !prev[item.id],
                            }))
                          }
                          className="cn-transition inline-flex items-center gap-0.5 text-scale-sm text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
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

                      {/* Expandable Review Details (Description, Labels, Source Quote) */}
                      {expanded && (
                        <div className="space-y-2.5 pl-6 pt-1">
                          <textarea
                            rows={3}
                            disabled={isCreated}
                            value={draft.description}
                            placeholder={t.actionDescriptionPlaceholder}
                            onChange={(e) =>
                              setActionDrafts((prev) => ({
                                ...prev,
                                [item.id]: {
                                  ...draft,
                                  description: e.target.value,
                                },
                              }))
                            }
                            onBlur={() => void commitActionDraft(item)}
                            className="w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] p-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none disabled:opacity-70"
                          />

                          <input
                            type="text"
                            disabled={isCreated}
                            value={draft.labels}
                            placeholder={t.actionLabelsPlaceholder}
                            onChange={(e) =>
                              setActionDrafts((prev) => ({
                                ...prev,
                                [item.id]: { ...draft, labels: e.target.value },
                              }))
                            }
                            onBlur={() => void commitActionDraft(item)}
                            className="w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none disabled:opacity-70"
                          />

                          {item.sourceQuote && (
                            <div className="border-l-2 border-[var(--border-strong)] pl-2.5 text-scale-sm text-[var(--text-muted)]">
                              <div className="font-medium text-[var(--text-secondary)]">
                                {t.actionSourceQuoteLabel}
                              </div>
                              <p className="mt-0.5 italic">{item.sourceQuote}</p>
                            </div>
                          )}
                        </div>
                      )}

                      {/* Footer: Created Ticket Link OR Create Ticket CTA + Delete */}
                      <div className="flex items-center justify-between gap-2 pl-6 pt-0.5">
                        {isCreated && item.ticketUrl ? (
                          <button
                            type="button"
                            onClick={() => onOpenTicketUrl(item.ticketUrl!)}
                            className="cn-transition inline-flex items-center gap-1.5 text-scale-sm font-medium text-[var(--accent)] hover:underline cursor-pointer"
                          >
                            <ExternalLink className="h-3.5 w-3.5" />
                            <span>
                              {providerBadgeLabel(item.ticketProvider)}{" "}
                              {item.ticketExternalId}
                            </span>
                          </button>
                        ) : (
                          <button
                            type="button"
                            onClick={async () => {
                              await commitActionDraft(item);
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
                            className="cn-transition inline-flex items-center gap-1.5 rounded-md border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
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
                  );
                })}
              </div>
            )}
          </div>

          {/* Sticky Batch Create Bar for approved items */}
          {approvedForBatch.length > 0 && (
            <div className="flex items-center justify-between gap-2 border-t border-[var(--border)] bg-[var(--bg-canvas)] px-3.5 py-2.5">
              <span className="text-scale-sm font-medium text-[var(--text-secondary)] tabular-nums">
                {t.actionBatchSelected(approvedForBatch.length)}
              </span>
              <button
                type="button"
                onClick={() => onOpenTicketModal(approvedForBatch)}
                className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer"
              >
                <Ticket className="h-3.5 w-3.5" />
                <span>{t.actionBatchCreate(approvedForBatch.length)}</span>
              </button>
            </div>
          )}
        </div>
      )}

      {/* TAB 3: SPEAKERS & VOICE PROFILES */}
      {activeTab === "speakers" && (
        <div className="flex-1 overflow-y-auto px-4 py-4">
          <p className="text-scale-sm text-[var(--text-secondary)]">
            {t.speakersIntro}
          </p>

          <div className="mt-4 divide-y divide-[var(--border)]">
            {speakers.map((spk: Speaker) => {
              const pct =
                totalTalkSecs > 0
                  ? Math.round((spk.totalTalkSecs / totalTalkSecs) * 100)
                  : 0;
              const draft = speakerDrafts[spk.id] ?? spk.label;
              const dirty = draft.trim() !== spk.label && draft.trim().length > 0;
              const mergeTargets = speakers.filter(
                (other) => other.id !== spk.id && !spk.isLocalUser
              );

              return (
                <div key={spk.id} className="py-3.5 first:pt-0">
                  <div className="flex items-center gap-2">
                    <span
                      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold text-white"
                      style={{ backgroundColor: spk.color }}
                    >
                      {getInitials(spk.label)}
                    </span>

                    <input
                      type="text"
                      value={draft}
                      onChange={(e) =>
                        setSpeakerDrafts((prev) => ({
                          ...prev,
                          [spk.id]: e.target.value,
                        }))
                      }
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && dirty) {
                          onRenameSpeaker(spk.id, draft);
                        }
                      }}
                      className="cn-transition min-w-0 flex-1 rounded-md border border-transparent bg-transparent px-1.5 py-0.5 text-scale-body font-medium text-[var(--text-primary)] hover:border-[var(--border)] focus:border-[var(--accent)] focus:bg-[var(--bg-canvas)] focus:outline-none"
                    />

                    {dirty && (
                      <button
                        type="button"
                        onClick={() => onRenameSpeaker(spk.id, draft)}
                        aria-label={t.saveNameAria}
                        className="rounded-md bg-[var(--accent)] p-1 text-[var(--accent-ink)] cursor-pointer"
                      >
                        <Check className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>

                  <div className="mt-2 pl-9">
                    <div className="flex items-center justify-between text-scale-sm text-[var(--text-muted)] tabular-nums">
                      <span>
                        {spk.isLocalUser ? t.localMicrophone : t.systemAudio}
                        {spk.avgPitchHz > 50
                          ? ` · ${Math.round(spk.avgPitchHz)} Hz`
                          : ""}
                      </span>
                      <span>
                        {formatDurationShort(spk.totalTalkSecs)} ({pct}%)
                      </span>
                    </div>
                    <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                      <div
                        className="h-full rounded-full"
                        style={{
                          width: `${Math.max(pct, spk.segmentCount > 0 ? 4 : 0)}%`,
                          backgroundColor: spk.color,
                        }}
                      />
                    </div>

                    <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        {SPEAKER_SWATCHES.map((hex) => (
                          <button
                            key={hex}
                            type="button"
                            aria-label={`Color ${hex}`}
                            onClick={() => onRenameSpeaker(spk.id, spk.label, hex)}
                            className="h-3.5 w-3.5 rounded-full cursor-pointer"
                            style={{
                              backgroundColor: hex,
                              outline:
                                spk.color === hex
                                  ? "2px solid var(--text-primary)"
                                  : "none",
                              outlineOffset: "1px",
                            }}
                          />
                        ))}
                      </div>

                      {mergeTargets.length > 0 && (
                        <select
                          aria-label={t.mergeAria(spk.label)}
                          defaultValue=""
                          onChange={(e) => {
                            if (e.target.value) {
                              onMergeSpeakers(spk.id, e.target.value);
                              e.target.value = "";
                            }
                          }}
                          className="cn-select-compact rounded border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-secondary)] cursor-pointer"
                        >
                          <option value="" disabled>
                            {t.mergeWith}
                          </option>
                          {mergeTargets.map((target) => (
                            <option key={target.id} value={target.id}>
                              {target.label}
                            </option>
                          ))}
                        </select>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* TAB 4: ASK THIS CALL */}
      {activeTab === "ask" && (
        <div className="flex flex-1 flex-col min-h-0">
          <div className="flex-1 overflow-y-auto px-4 py-4 space-y-3.5">
            {chatHistory.length === 0 ? (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-scale-sm font-medium text-[var(--text-primary)]">
                  <Users className="h-4 w-4 text-[var(--accent)]" />
                  <span>{t.askHeading}</span>
                </div>
                <p className="text-scale-sm text-[var(--text-secondary)]">
                  {t.askIntro}
                </p>
                <div className="space-y-1.5 pt-1">
                  {t.suggestedQuestions.map((q) => (
                    <button
                      key={q}
                      type="button"
                      onClick={() => submitQuestion(q)}
                      className="cn-transition block w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-left text-scale-sm text-[var(--text-primary)] hover:border-[var(--accent)] cursor-pointer"
                    >
                      {q}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              chatHistory.map((msg, idx) => (
                <div
                  key={idx}
                  className={
                    msg.role === "user"
                      ? "ml-6 rounded-xl bg-[var(--bg-subtle)] px-3.5 py-2.5 text-scale-sm text-[var(--text-primary)]"
                      : "mr-2 border-l-2 border-[var(--accent)] pl-3 text-scale-sm text-[var(--text-primary)] whitespace-pre-wrap"
                  }
                >
                  {msg.content}
                </div>
              ))
            )}
            {asking && (
              <div className="flex items-center gap-2 text-scale-sm text-[var(--text-muted)]">
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                <span>{t.analyzingTranscript}</span>
              </div>
            )}
          </div>

          <form
            onSubmit={(e) => {
              e.preventDefault();
              submitQuestion(chatInput);
            }}
            className="flex items-center gap-2 border-t border-[var(--border)] p-3"
          >
            <input
              type="text"
              value={chatInput}
              onChange={(e) => setChatInput(e.target.value)}
              placeholder={t.askPlaceholder}
              className="cn-transition flex-1 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-1.5 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
            />
            <button
              type="submit"
              disabled={!chatInput.trim() || asking}
              aria-label={t.sendQuestionAria}
              className="cn-transition rounded-lg bg-[var(--accent)] p-2 text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-50 cursor-pointer"
            >
              <Send className="h-3.5 w-3.5" />
            </button>
          </form>
        </div>
      )}
    </aside>
  );
};
