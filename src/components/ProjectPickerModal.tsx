import React, { useEffect, useMemo, useState } from "react";
import {
  Check,
  FolderGit2,
  GitBranch,
  Layers,
  Loader2,
  RefreshCw,
  Search,
  Settings,
  Unlink,
  Users,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type {
  Meeting,
  ProviderConfig,
  ProviderMetadata,
  ProviderTarget,
} from "../types";

interface ProjectPickerModalProps {
  open: boolean;
  meeting: Meeting | null;
  providers: ProviderMetadata[];
  providerConfigs: ProviderConfig[];
  onClose: () => void;
  onSelectProject: (binding: {
    projectProvider: string;
    projectTargetId: string;
    projectTargetName: string;
  }) => void;
  onOpenIntegrations: () => void;
}

export const ProjectPickerModal: React.FC<ProjectPickerModalProps> = ({
  open,
  meeting,
  providers,
  providerConfigs,
  onClose,
  onSelectProject,
  onOpenIntegrations,
}) => {
  const { locale, t } = useI18n();

  const defaultProviderId = useMemo(() => {
    if (meeting?.projectProvider) return meeting.projectProvider;
    const enabled = providers.find((p) =>
      providerConfigs.some((c) => c.providerId === p.id && c.enabled)
    );
    return enabled?.id ?? providers[0]?.id ?? "github";
  }, [meeting?.projectProvider, providers, providerConfigs]);

  const [providerId, setProviderId] = useState(defaultProviderId);
  const [targets, setTargets] = useState<ProviderTarget[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [manualTarget, setManualTarget] = useState("");

  useEffect(() => {
    if (open) {
      setProviderId(defaultProviderId);
      setQuery("");
      setManualTarget("");
    }
  }, [open, defaultProviderId]);

  const loadTargets = async (pid: string) => {
    setLoading(true);
    setError(null);
    setTargets([]);
    try {
      const list = await api.listProviderTargets(pid);
      setTargets(list);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!open || !providerId) return;
    void loadTargets(providerId);
  }, [open, providerId]);

  const filteredTargets = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return targets;
    return targets.filter(
      (item) =>
        item.name.toLowerCase().includes(q) ||
        item.id.toLowerCase().includes(q) ||
        (item.group ?? "").toLowerCase().includes(q)
    );
  }, [targets, query]);

  if (!open || !meeting) return null;

  const activeProvider = providers.find((p) => p.id === providerId) ?? null;
  const activeConfig =
    providerConfigs.find((c) => c.providerId === providerId) ?? null;

  const targetKindLabel = (kind: string) => {
    if (kind === "project") return t.targetKindProject;
    if (kind === "team") return t.targetKindTeam;
    return t.targetKindRepo;
  };

  const renderKindIcon = (kind: string) => {
    if (kind === "project") {
      return <Layers className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />;
    }
    if (kind === "team") {
      return <Users className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />;
    }
    return <GitBranch className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />;
  };

  const handleChoose = (target: ProviderTarget) => {
    const cleanDisplay = target.name.replace(/\s+\(private\)$/i, "");
    onSelectProject({
      projectProvider: providerId,
      projectTargetId: target.id,
      projectTargetName: cleanDisplay,
    });
    onClose();
  };

  const handleManualSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const val = manualTarget.trim();
    if (!val) return;
    onSelectProject({
      projectProvider: providerId,
      projectTargetId: val,
      projectTargetName: val,
    });
    onClose();
  };

  const handleUnlink = () => {
    onSelectProject({
      projectProvider: "",
      projectTargetId: "",
      projectTargetName: "",
    });
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="flex max-h-[82vh] w-full max-w-[540px] flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] shadow-2xl">
        {/* Header */}
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border)] px-5 py-4">
          <div>
            <h2 className="text-scale-heading font-semibold text-[var(--text-primary)]">
              {t.linkProjectTitle}
            </h2>
            <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
              {t.linkProjectSubtitle}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t.closePanel}
            className="cn-transition rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Provider switch + Search */}
        <div className="space-y-3 border-b border-[var(--border)] px-5 py-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
              {providers.map((p) => {
                const active = p.id === providerId;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => setProviderId(p.id)}
                    className={`cn-transition rounded-md px-3 py-1 font-medium cursor-pointer ${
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

            <div className="flex items-center gap-2 text-scale-sm">
              <button
                type="button"
                disabled={loading}
                onClick={() => void loadTargets(providerId)}
                className="cn-transition inline-flex items-center gap-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
                />
                <span>{t.ticketRefreshTargets}</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onOpenIntegrations();
                }}
                className="cn-transition inline-flex items-center gap-1 text-[var(--accent)] hover:underline cursor-pointer"
              >
                <Settings className="h-3.5 w-3.5" />
                <span>{t.linkProjectConfigureProvider}</span>
              </button>
            </div>
          </div>

          <div className="relative flex items-center">
            <Search className="pointer-events-none absolute left-3 h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t.linkProjectSearchPlaceholder}
              className="cn-transition w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] py-2 pl-9 pr-3 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
            />
          </div>
        </div>

        {/* Targets list */}
        <div className="flex-1 overflow-y-auto px-3 py-2 min-h-[220px]">
          {loading ? (
            <div className="flex items-center justify-center gap-2 py-12 text-scale-sm text-[var(--text-muted)]">
              <Loader2 className="h-4 w-4 animate-spin" />
              <span>{t.ticketLoadingTargets}</span>
            </div>
          ) : error ? (
            <div className="m-2 rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] p-4 space-y-2.5 text-scale-sm">
              <p className="text-[var(--recording)]">{error}</p>
              <p className="text-[var(--text-secondary)]">
                {activeConfig?.transport === "mcp"
                  ? activeProvider?.transports.find((tr) => tr.id === "mcp")?.[
                      locale === "en" ? "descriptionEn" : "descriptionEs"
                    ]
                  : activeProvider?.transports.find((tr) => tr.id === "cli")?.[
                      locale === "en" ? "detectedHintEn" : "detectedHintEs"
                    ]}
              </p>
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onOpenIntegrations();
                }}
                className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer"
              >
                <Settings className="h-3.5 w-3.5" />
                <span>{t.ticketConfigureNow}</span>
              </button>
            </div>
          ) : filteredTargets.length === 0 ? (
            <div className="py-10 text-center text-scale-sm text-[var(--text-muted)]">
              {t.linkProjectEmpty}
            </div>
          ) : (
            <div className="space-y-0.5">
              {filteredTargets.map((item) => {
                const isSelected =
                  meeting.projectProvider === providerId &&
                  meeting.projectTargetId === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => handleChoose(item)}
                    className={`cn-transition flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-scale-sm cursor-pointer ${
                      isSelected
                        ? "bg-[var(--accent-soft)] text-[var(--text-primary)]"
                        : "text-[var(--text-primary)] hover:bg-[var(--bg-subtle)]"
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      {renderKindIcon(item.kind)}
                      <span className="truncate font-medium">{item.name}</span>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      <span className="text-[var(--text-muted)]">
                        {targetKindLabel(item.kind)}
                      </span>
                      {isSelected && (
                        <Check className="h-4 w-4 text-[var(--accent)]" />
                      )}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Manual target input + Unlink footer */}
        <div className="border-t border-[var(--border)] bg-[var(--bg-canvas)] px-5 py-3 space-y-2.5">
          <form onSubmit={handleManualSubmit} className="flex items-center gap-2">
            <FolderGit2 className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
            <input
              type="text"
              value={manualTarget}
              onChange={(e) => setManualTarget(e.target.value)}
              placeholder={`${t.linkProjectManualHint} (${activeProvider?.targetPlaceholder ?? "owner/repo"})`}
              className="flex-1 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-1.5 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
            />
            <button
              type="submit"
              disabled={!manualTarget.trim()}
              className="cn-transition rounded-lg bg-[var(--bg-subtle)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-40 cursor-pointer"
            >
              {t.save}
            </button>
          </form>

          {meeting.projectTargetId && (
            <div className="flex justify-end">
              <button
                type="button"
                onClick={handleUnlink}
                className="cn-transition inline-flex items-center gap-1 text-scale-sm text-[var(--text-muted)] hover:text-[var(--recording)] cursor-pointer"
              >
                <Unlink className="h-3.5 w-3.5" />
                <span>{t.linkProjectUnlink}</span>
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
