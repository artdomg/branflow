import React, { useEffect, useMemo, useState } from "react";
import { Loader2, RefreshCw, Settings, X } from "lucide-react";
import { api } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type {
  ActionItem,
  CreateTicketRequest,
  Meeting,
  ProviderConfig,
  ProviderMetadata,
  ProviderTarget,
} from "../types";

interface TicketCreateModalProps {
  items: ActionItem[];
  meeting: Meeting | null;
  providers: ProviderMetadata[];
  providerConfigs: ProviderConfig[];
  onClose: () => void;
  onOpenIntegrations: () => void;
  onBindMeetingProject: (binding: {
    projectProvider: string;
    projectTargetId: string;
    projectTargetName: string;
  }) => void;
  onCreateTickets: (requests: CreateTicketRequest[]) => Promise<void>;
}

export const TicketCreateModal: React.FC<TicketCreateModalProps> = ({
  items,
  meeting,
  providers,
  providerConfigs,
  onClose,
  onOpenIntegrations,
  onBindMeetingProject,
  onCreateTickets,
}) => {
  const { locale, t } = useI18n();
  const isBatch = items.length > 1;
  const single = items.length === 1 ? items[0] : null;

  // Prefer the conversation's linked provider first, then first enabled provider
  const initialProviderId = useMemo(() => {
    if (meeting?.projectProvider) return meeting.projectProvider;
    const enabled = providers.find((p) =>
      providerConfigs.some((c) => c.providerId === p.id && c.enabled)
    );
    return enabled?.id ?? providers[0]?.id ?? "github";
  }, [meeting?.projectProvider, providers, providerConfigs]);

  const [providerId, setProviderId] = useState(initialProviderId);
  const [targets, setTargets] = useState<ProviderTarget[]>([]);
  const [loadingTargets, setLoadingTargets] = useState(false);
  const [targetError, setTargetError] = useState<string | null>(null);
  const [targetId, setTargetId] = useState("");
  const [alsoBindToMeeting, setAlsoBindToMeeting] = useState(true);

  const [title, setTitle] = useState(single?.title ?? "");
  const [description, setDescription] = useState(single?.description ?? "");
  const [priority, setPriority] = useState(single?.priority ?? "medium");
  const [labelsInput, setLabelsInput] = useState(
    (single?.labels ?? []).join(", ")
  );

  const [submitting, setSubmitting] = useState(false);
  const [submitError, setSubmitError] = useState<string | null>(null);

  const activeProvider = useMemo(
    () => providers.find((p) => p.id === providerId) ?? null,
    [providers, providerId]
  );

  const activeConfig = useMemo(
    () => providerConfigs.find((c) => c.providerId === providerId) ?? null,
    [providerConfigs, providerId]
  );

  useEffect(() => {
    if (items.length > 0) {
      setProviderId(initialProviderId);
      setSubmitError(null);
      setAlsoBindToMeeting(!meeting?.projectTargetId);
    }
  }, [items.length, initialProviderId, meeting?.projectTargetId]);

  useEffect(() => {
    if (single) {
      setTitle(single.title);
      setDescription(single.description);
      setPriority(single.priority || "medium");
      const defaultLabels =
        single.labels.length > 0
          ? single.labels
          : activeConfig?.defaultLabels ?? [];
      setLabelsInput(defaultLabels.join(", "));
    } else if (activeConfig?.defaultLabels?.length) {
      setLabelsInput(activeConfig.defaultLabels.join(", "));
    }
  }, [single?.id, activeConfig]);

  const fetchTargets = async (pid: string) => {
    const linkedMatch =
      meeting?.projectProvider === pid && meeting.projectTargetId
        ? meeting.projectTargetId
        : "";
    setTargetId(linkedMatch);
    setTargets([]);
    setTargetError(null);
    setLoadingTargets(true);
    try {
      const list = await api.listProviderTargets(pid);
      setTargets(list);
      if (!linkedMatch && list.length > 0) {
        setTargetId(list[0].id);
      }
    } catch (err) {
      setTargetError(String(err));
    } finally {
      setLoadingTargets(false);
    }
  };

  useEffect(() => {
    if (items.length === 0) return;
    void fetchTargets(providerId);
  }, [providerId, items.length]);

  if (items.length === 0) return null;

  const parsedLabels = labelsInput
    .split(",")
    .map((l) => l.trim())
    .filter(Boolean);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!targetId.trim() || submitting) return;
    setSubmitting(true);
    setSubmitError(null);
    try {
      const chosenTarget = targets.find((tg) => tg.id === targetId.trim());
      const cleanName = (chosenTarget?.name ?? targetId.trim()).replace(
        /\s+\(private\)$/i,
        ""
      );

      // Optionally link this repository/project to the conversation
      if (
        alsoBindToMeeting &&
        (meeting?.projectProvider !== providerId ||
          meeting?.projectTargetId !== targetId.trim())
      ) {
        onBindMeetingProject({
          projectProvider: providerId,
          projectTargetId: targetId.trim(),
          projectTargetName: cleanName,
        });
      }

      const requests: CreateTicketRequest[] = isBatch
        ? items.map((it) => ({
            actionItemId: it.id,
            providerId,
            targetId: targetId.trim(),
            labels:
              it.labels.length > 0
                ? it.labels
                : parsedLabels.length > 0
                ? parsedLabels
                : undefined,
          }))
        : [
            {
              actionItemId: single!.id,
              providerId,
              targetId: targetId.trim(),
              title: title.trim(),
              description: description.trim(),
              priority,
              labels: parsedLabels,
            },
          ];

      await onCreateTickets(requests);
      onClose();
    } catch (err) {
      setSubmitError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const targetLabel =
    locale === "en"
      ? activeProvider?.targetLabelEn ?? t.ticketDestinationLabel
      : activeProvider?.targetLabelEs ?? t.ticketDestinationLabel;

  const transportTag =
    activeConfig?.transport === "mcp"
      ? "MCP"
      : activeConfig?.transport === "cli"
      ? "CLI"
      : activeProvider?.defaultTransport.toUpperCase() ?? "";

  const needsBindingOption =
    meeting?.projectProvider !== providerId ||
    meeting?.projectTargetId !== targetId.trim();

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]"
      onClick={(e) => {
        if (e.target === e.currentTarget && !submitting) onClose();
      }}
    >
      <form
        onSubmit={handleSubmit}
        className="flex max-h-[86vh] w-full max-w-[560px] flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[var(--border)] px-5 py-4">
          <h2 className="text-scale-heading font-semibold text-[var(--text-primary)]">
            {isBatch
              ? t.ticketModalTitleBatch(items.length)
              : t.ticketModalTitleSingle}
          </h2>
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            aria-label={t.closePanel}
            className="cn-transition rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto px-5 py-4 space-y-4">
          {/* Provider Selector */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                {t.ticketProviderLabel}
              </label>
              <div className="mt-1.5 inline-flex flex-wrap rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                {providers.map((p) => {
                  const active = p.id === providerId;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => setProviderId(p.id)}
                      className={`cn-transition rounded-md px-3 py-1.5 font-medium cursor-pointer ${
                        active
                          ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                          : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {p.name}
                    </button>
                  );
                })}
              </div>
            </div>

            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenIntegrations();
              }}
              className="cn-transition inline-flex items-center gap-1 text-scale-sm text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              <Settings className="h-3.5 w-3.5" />
              <span>
                {transportTag} · {t.linkProjectConfigureProvider}
              </span>
            </button>
          </div>

          {/* Target selector (GitHub repo / Linear team or project) */}
          <div>
            <div className="flex items-center justify-between">
              <label className="text-scale-sm font-medium text-[var(--text-primary)]">
                {targetLabel}
              </label>
              <button
                type="button"
                disabled={loadingTargets}
                onClick={() => void fetchTargets(providerId)}
                className="cn-transition inline-flex items-center gap-1 text-scale-sm text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                <RefreshCw
                  className={`h-3 w-3 ${loadingTargets ? "animate-spin" : ""}`}
                />
                <span>{t.ticketRefreshTargets}</span>
              </button>
            </div>

            {targets.length > 0 ? (
              <select
                value={targetId}
                onChange={(e) => setTargetId(e.target.value)}
                required
                className="cn-select-field mt-1.5 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
              >
                <option value="" disabled>
                  {t.integrationsSelectTarget}
                </option>
                {targets.map((tg) => (
                  <option key={tg.id} value={tg.id}>
                    {tg.name}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                required
                value={targetId}
                onChange={(e) => setTargetId(e.target.value)}
                placeholder={
                  loadingTargets
                    ? t.ticketLoadingTargets
                    : activeProvider?.targetPlaceholder ||
                      t.ticketManualTargetPlaceholder
                }
                className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
              />
            )}

            {needsBindingOption && targetId.trim() && (
              <label className="mt-2 inline-flex items-center gap-2 text-scale-sm text-[var(--text-secondary)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={alsoBindToMeeting}
                  onChange={(e) => setAlsoBindToMeeting(e.target.checked)}
                  className="h-3.5 w-3.5 accent-[var(--accent)] cursor-pointer"
                />
                <span>{t.linkProjectAlsoBind}</span>
              </label>
            )}

            {targetError && (
              <div className="mt-2 rounded-lg border border-[var(--border)] bg-[var(--recording-soft)] px-3 py-2 text-scale-sm text-[var(--recording)]">
                {targetError}
              </div>
            )}
          </div>

          {/* Single ticket detailed review */}
          {single ? (
            <>
              <div>
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.ticketTitleLabel}
                </label>
                <input
                  type="text"
                  required
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {activeProvider?.supportsPriority && (
                  <div>
                    <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                      {t.ticketPriorityLabel}
                    </label>
                    <select
                      value={priority}
                      onChange={(e) => setPriority(e.target.value)}
                      className="cn-select-field mt-1.5 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                    >
                      <option value="urgent">{t.actionPriorityUrgent}</option>
                      <option value="high">{t.actionPriorityHigh}</option>
                      <option value="medium">{t.actionPriorityMedium}</option>
                      <option value="low">{t.actionPriorityLow}</option>
                    </select>
                  </div>
                )}

                {activeProvider?.supportsLabels && (
                  <div
                    className={
                      activeProvider?.supportsPriority ? "" : "sm:col-span-2"
                    }
                  >
                    <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                      {t.ticketLabelsLabel}
                    </label>
                    <input
                      type="text"
                      value={labelsInput}
                      onChange={(e) => setLabelsInput(e.target.value)}
                      placeholder={t.integrationsDefaultLabelsPlaceholder}
                      className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                    />
                  </div>
                )}
              </div>

              <div>
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.ticketDescriptionLabel}
                </label>
                <textarea
                  rows={5}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  className="mt-1.5 w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] p-3 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>
            </>
          ) : (
            <>
              {activeProvider?.supportsLabels && (
                <div>
                  <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.ticketLabelsLabel}
                  </label>
                  <input
                    type="text"
                    value={labelsInput}
                    onChange={(e) => setLabelsInput(e.target.value)}
                    placeholder={t.integrationsDefaultLabelsPlaceholder}
                    className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                  />
                </div>
              )}

              <div>
                <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.ticketItemsToCreate}
                </div>
                <ul className="mt-2 divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)]">
                  {items.map((it) => (
                    <li key={it.id} className="px-3.5 py-2.5 text-scale-sm">
                      <div className="font-medium text-[var(--text-primary)]">
                        {it.title}
                      </div>
                      {it.assignee && (
                        <div className="text-[var(--text-muted)]">
                          {it.assignee}
                        </div>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            </>
          )}

          {submitError && (
            <div className="rounded-lg border border-[var(--border)] bg-[var(--recording-soft)] px-3.5 py-2.5 text-scale-sm text-[var(--recording)]">
              {submitError}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-2 border-t border-[var(--border)] px-5 py-3.5">
          <button
            type="button"
            disabled={submitting}
            onClick={onClose}
            className="cn-transition rounded-lg px-3.5 py-1.5 text-scale-sm font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {t.cancel}
          </button>
          <button
            type="submit"
            disabled={!targetId.trim() || submitting}
            className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-4 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-50 cursor-pointer"
          >
            {submitting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            <span>
              {submitting
                ? t.ticketCreating
                : isBatch
                ? t.ticketCreateBatchConfirm(items.length)
                : t.ticketCreateConfirm}
            </span>
          </button>
        </div>
      </form>
    </div>
  );
};
