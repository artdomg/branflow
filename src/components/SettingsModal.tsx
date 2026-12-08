import React, { useEffect, useState } from "react";
import {
  AlertCircle,
  Bell,
  Calendar,
  Check,
  ChevronDown,
  ChevronUp,
  Download,
  ExternalLink,
  Loader2,
  Mic,
  Plug,
  RefreshCw,
  ShieldCheck,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import type { AppUpdateInfo } from "../lib/updater";
import type {
  AiCliConfig,
  AiCliProviderInfo,
  AiCliVerifyResult,
  AppSettings,
  AudioDeviceInfo,
  CalendarStatus,
  ModelDownloadProgress,
  ProviderConfig,
  ProviderConnectionInfo,
  ProviderMetadata,
  SystemDiagnostics,
  UserVoiceProfileSummary,
  VoiceprintEnrollProgress,
  WhisperModelInfo,
} from "../types";
import { useI18n, type UiLocale } from "../lib/i18n";

export type SettingsTab =
  | "general"
  | "calendar"
  | "audio"
  | "whisper"
  | "ai"
  | "integrations";

interface SettingsModalProps {
  open: boolean;
  initialTab?: SettingsTab;
  settings: AppSettings;
  audioDevices: AudioDeviceInfo[];
  models: WhisperModelInfo[];
  downloadProgress: Record<string, ModelDownloadProgress>;
  diagnostics: SystemDiagnostics | null;
  calendarStatus: CalendarStatus | null;
  aiCliProviders: AiCliProviderInfo[];
  voiceProfile: UserVoiceProfileSummary | null;
  voiceprintProgress: VoiceprintEnrollProgress | null;
  providers: ProviderMetadata[];
  providerConfigs: ProviderConfig[];
  appVersion: string;
  updateState:
    | "idle"
    | "checking"
    | "up-to-date"
    | "available"
    | "downloading"
    | "installing"
    | "error";
  updateInfo: AppUpdateInfo | null;
  updateProgressPct: number | null;
  updateError: string | null;
  onCheckForUpdates: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  onClose: () => void;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onSaveProviderConfigs: (configs: ProviderConfig[]) => Promise<void>;
  onChangeUiLanguage: (lang: UiLocale) => Promise<void>;
  onChangeTheme: (theme: "light" | "dark") => Promise<void>;
  onDownloadModel: (modelId: string) => Promise<void>;
  onRequestCalendarPermission: () => Promise<void>;
  onSyncCalendarNow: () => Promise<void>;
  onTriggerTestPrompt: () => Promise<void>;
  onRefreshAiCliProviders: (draft?: AppSettings) => Promise<void>;
  onEnrollVoiceprint: () => Promise<void>;
  onClearVoiceprint: () => Promise<void>;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialTab = "general",
  settings,
  audioDevices,
  models,
  downloadProgress,
  diagnostics,
  calendarStatus,
  aiCliProviders,
  voiceProfile,
  voiceprintProgress,
  providers,
  providerConfigs,
  appVersion,
  updateState,
  updateInfo,
  updateProgressPct,
  updateError,
  onCheckForUpdates,
  onInstallUpdate,
  onClose,
  onSaveSettings,
  onSaveProviderConfigs,
  onChangeUiLanguage,
  onChangeTheme,
  onDownloadModel,
  onRequestCalendarPermission,
  onSyncCalendarNow,
  onTriggerTestPrompt,
  onRefreshAiCliProviders,
  onEnrollVoiceprint,
  onClearVoiceprint,
}) => {
  const { locale, t } = useI18n();
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);
  const [calendarBusy, setCalendarBusy] = useState(false);
  const [enrollingVoice, setEnrollingVoice] = useState(false);
  const [voiceEnrollError, setVoiceEnrollError] = useState<string | null>(null);

  // Per-CLI configuration & live verification states
  const [expandedCliId, setExpandedCliId] = useState<string | null>(null);
  const [verifyingCliId, setVerifyingCliId] = useState<string | null>(null);
  const [rescanningClis, setRescanningClis] = useState(false);
  const [cliVerifyResults, setCliVerifyResults] = useState<
    Record<string, AiCliVerifyResult>
  >({});

  // Per-provider integration drafts & live test states
  const [cfgDrafts, setCfgDrafts] = useState<Record<string, ProviderConfig>>({});
  const [testingId, setTestingId] = useState<string | null>(null);
  const [connInfo, setConnInfo] = useState<
    Record<string, { ok?: ProviderConnectionInfo; err?: string }>
  >({});

  useEffect(() => {
    if (open) {
      setTab(initialTab);
      setDraft(settings);
      const map: Record<string, ProviderConfig> = {};
      for (const p of providers) {
        const existing = providerConfigs.find((c) => c.providerId === p.id);
        const cliDef = p.transports.find((tr) => tr.id === "cli");
        const mcpDef = p.transports.find((tr) => tr.id === "mcp");
        map[p.id] = existing
          ? structuredClone(existing)
          : {
              providerId: p.id,
              enabled: false,
              transport: p.defaultTransport,
              cliCommand: cliDef?.defaultCommand ?? "",
              mcpCommand: mcpDef?.defaultCommand ?? "",
              defaultLabels: [],
            };
      }
      setCfgDrafts(map);
    }
  }, [settings, open, initialTab, providers, providerConfigs]);

  if (!open) return null;

  const update = <K extends keyof AppSettings>(key: K, val: AppSettings[K]) => {
    setDraft((prev) => ({ ...prev, [key]: val }));
  };

  const getCliConfig = (cliId: string): AiCliConfig => {
    return (
      draft.aiCliConfigs?.[cliId] ?? {
        command: "",
        model: "",
        extraArgs: "",
      }
    );
  };

  const updateCliConfig = (
    cliId: string,
    field: keyof AiCliConfig,
    val: string
  ) => {
    setDraft((prev) => {
      const current = prev.aiCliConfigs?.[cliId] ?? {
        command: "",
        model: "",
        extraArgs: "",
      };
      return {
        ...prev,
        aiCliConfigs: {
          ...(prev.aiCliConfigs ?? {}),
          [cliId]: { ...current, [field]: val },
        },
      };
    });
  };

  const handleVerifyAiCli = async (cliId: string) => {
    setVerifyingCliId(cliId);
    try {
      const cfg = getCliConfig(cliId);
      const res = await api.verifyAiCli(cliId, cfg);
      setCliVerifyResults((prev) => ({ ...prev, [cliId]: res }));
    } catch (err) {
      setCliVerifyResults((prev) => ({
        ...prev,
        [cliId]: {
          ok: false,
          providerId: cliId,
          resolvedPath: null,
          version: null,
          latencyMs: 0,
          sampleReply: "",
          error: String(err),
        },
      }));
    } finally {
      setVerifyingCliId(null);
    }
  };

  const updateProviderDraft = (
    pid: string,
    updater: (prev: ProviderConfig) => ProviderConfig
  ) => {
    setCfgDrafts((prev) => {
      const current = prev[pid] ?? {
        providerId: pid,
        enabled: false,
        transport: "cli",
        cliCommand: "",
        mcpCommand: "",
        defaultLabels: [],
      };
      return { ...prev, [pid]: updater(current) };
    });
  };

  const handleTestProvider = async (pid: string) => {
    const cfg = cfgDrafts[pid];
    if (!cfg) return;
    setTestingId(pid);
    setConnInfo((prev) => ({ ...prev, [pid]: {} }));
    try {
      const info = await api.testProviderConnection(cfg);
      setConnInfo((prev) => ({ ...prev, [pid]: { ok: info } }));
      updateProviderDraft(pid, (c) => ({ ...c, enabled: true }));
    } catch (err) {
      setConnInfo((prev) => ({ ...prev, [pid]: { err: String(err) } }));
    } finally {
      setTestingId(null);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSaveSettings(draft);
      const updatedConfigs = Object.values(cfgDrafts);
      if (updatedConfigs.length > 0) {
        await onSaveProviderConfigs(updatedConfigs);
      }
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[2px]"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="flex max-h-[86vh] w-full max-w-[680px] flex-col overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[var(--border)] px-5 py-4">
          <h2 className="text-scale-heading font-semibold text-[var(--text-primary)]">
            {t.settingsTitle}
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label={t.closeSettingsAria}
            className="cn-transition rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Navigation Tabs */}
        <div className="border-b border-[var(--border)] px-5 py-2.5 overflow-x-auto">
          <div className="inline-flex rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
            {(
              [
                ["general", t.settingsTabGeneral],
                ["calendar", t.settingsTabCalendar],
                ["audio", t.settingsTabAudio],
                ["whisper", t.settingsTabWhisper],
                ["ai", t.settingsTabAi],
                ["integrations", t.settingsTabIntegrations],
              ] as [SettingsTab, string][]
            ).map(([tabId, label]) => (
              <button
                key={tabId}
                type="button"
                onClick={() => setTab(tabId)}
                className={`cn-transition whitespace-nowrap rounded-md px-3 py-1 font-medium cursor-pointer ${
                  tab === tabId
                    ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto px-5 py-5 space-y-5">
          {tab === "general" && (
            <>
              <div className="flex items-start justify-between gap-4">
                <div>
                  <div className="text-scale-body font-medium text-[var(--text-primary)]">
                    {t.uiLanguageLabel}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.uiLanguageHelp}
                  </p>
                </div>
                <div className="inline-flex shrink-0 rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                  {(
                    [
                      ["es", "Español"],
                      ["en", "English"],
                    ] as [UiLocale, string][]
                  ).map(([code, label]) => (
                    <button
                      key={code}
                      type="button"
                      onClick={() => {
                        update("uiLanguage", code);
                        void onChangeUiLanguage(code);
                      }}
                      className={`cn-transition rounded-md px-3 py-1 font-medium cursor-pointer ${
                        (draft.uiLanguage || "es") === code
                          ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                          : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4">
                <div className="text-scale-body font-medium text-[var(--text-primary)]">
                  {t.appearanceLabel}
                </div>
                <div className="inline-flex shrink-0 rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                  {(
                    [
                      ["light", t.themeLight],
                      ["dark", t.themeDark],
                    ] as ["light" | "dark", string][]
                  ).map(([mode, label]) => (
                    <button
                      key={mode}
                      type="button"
                      onClick={() => {
                        update("theme", mode);
                        void onChangeTheme(mode);
                      }}
                      className={`cn-transition rounded-md px-3 py-1 font-medium cursor-pointer ${
                        draft.theme === mode
                          ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                          : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="border-t border-[var(--border)] pt-4">
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.userNameLabel}
                </label>
                <input
                  type="text"
                  value={draft.userDisplayName}
                  onChange={(e) => update("userDisplayName", e.target.value)}
                  placeholder={t.userNamePlaceholder}
                  className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>

              <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4 cursor-pointer">
                <div>
                  <div className="text-scale-body font-medium text-[var(--text-primary)]">
                    {t.closeToTrayTitle}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.closeToTrayBody}
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={draft.closeToTray}
                  onChange={(e) => update("closeToTray", e.target.checked)}
                  className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                />
              </label>

              {/* App Updates Card */}
              <div className="border-t border-[var(--border)] pt-4">
                <div className="rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] p-4">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div className="text-scale-body font-medium text-[var(--text-primary)]">
                        {t.updatesSectionTitle}
                      </div>
                      <p className="text-scale-sm text-[var(--text-secondary)]">
                        {t.updatesCurrentVersion(appVersion)}
                      </p>
                    </div>

                    {updateState === "available" && updateInfo ? (
                      <button
                        type="button"
                        onClick={() => void onInstallUpdate()}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:opacity-90 cursor-pointer"
                      >
                        <Download className="h-3.5 w-3.5" />
                        <span>{t.updatesInstallBtn}</span>
                      </button>
                    ) : (
                      <button
                        type="button"
                        disabled={
                          updateState === "checking" ||
                          updateState === "downloading" ||
                          updateState === "installing"
                        }
                        onClick={() => void onCheckForUpdates()}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] cursor-pointer disabled:opacity-60"
                      >
                        {updateState === "checking" ||
                        updateState === "downloading" ||
                        updateState === "installing" ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <RefreshCw className="h-3.5 w-3.5" />
                        )}
                        <span>
                          {updateState === "checking"
                            ? t.updatesChecking
                            : updateState === "downloading"
                            ? t.updatesDownloading(updateProgressPct)
                            : updateState === "installing"
                            ? t.updatesInstalling
                            : t.updatesCheckBtn}
                        </span>
                      </button>
                    )}
                  </div>

                  {updateState === "up-to-date" && (
                    <p className="mt-2.5 inline-flex items-center gap-1.5 text-scale-sm text-[var(--accent)]">
                      <Check className="h-3.5 w-3.5" />
                      <span>{t.updatesUpToDate}</span>
                    </p>
                  )}

                  {updateState === "available" && updateInfo && (
                    <p className="mt-2.5 text-scale-sm font-medium text-[var(--accent)]">
                      {t.updatesAvailable(updateInfo.version)}
                    </p>
                  )}

                  {(updateState === "downloading" ||
                    updateState === "installing") && (
                    <div className="mt-3 space-y-1.5">
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                        <div
                          className="h-full bg-[var(--accent)] transition-[width] duration-200"
                          style={{
                            width: `${
                              updateState === "installing"
                                ? 100
                                : updateProgressPct ?? 35
                            }%`,
                          }}
                        />
                      </div>
                      <p className="text-scale-sm text-[var(--text-secondary)]">
                        {updateState === "installing"
                          ? t.updatesInstalling
                          : t.updatesDownloading(updateProgressPct)}
                      </p>
                    </div>
                  )}

                  {updateState === "error" && updateError && (
                    <p className="mt-2.5 inline-flex items-center gap-1.5 text-scale-sm text-[var(--recording)]">
                      <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                      <span>{updateError}</span>
                    </p>
                  )}
                </div>
              </div>
            </>
          )}

          {tab === "calendar" && (
            <>
              <p className="text-scale-sm text-[var(--text-secondary)]">
                {t.calendarIntro}
              </p>

              {/* macOS Calendar Permission & Sync Card */}
              <div className="rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5 min-w-0">
                    <Calendar className="h-4 w-4 shrink-0 text-[var(--accent)]" />
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 text-scale-body font-medium text-[var(--text-primary)]">
                        <span>{t.calendarPermissionLabel}</span>
                        <span
                          className={`text-scale-sm font-medium ${
                            calendarStatus?.permission === "authorized"
                              ? "text-[var(--accent)]"
                              : calendarStatus?.permission === "denied"
                              ? "text-[var(--recording)]"
                              : "text-[var(--text-muted)]"
                          }`}
                        >
                          ·{" "}
                          {calendarStatus?.permission === "authorized"
                            ? t.calendarPermAuthorized
                            : calendarStatus?.permission === "denied" ||
                              calendarStatus?.permission === "restricted"
                            ? t.calendarPermDenied
                            : calendarStatus?.permission === "unsupported"
                            ? t.calendarPermUnsupported
                            : t.calendarPermNotDetermined}
                        </span>
                      </div>
                      <p className="text-scale-sm text-[var(--text-secondary)]">
                        {t.calendarUpcomingCount(
                          calendarStatus?.upcomingCount ?? 0
                        )}
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    {calendarStatus?.permission === "authorized" ? (
                      <button
                        type="button"
                        disabled={calendarBusy}
                        onClick={async () => {
                          setCalendarBusy(true);
                          try {
                            await onSyncCalendarNow();
                          } finally {
                            setCalendarBusy(false);
                          }
                        }}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] cursor-pointer disabled:opacity-60"
                      >
                        <RefreshCw
                          className={`h-3.5 w-3.5 ${
                            calendarBusy ? "animate-spin" : ""
                          }`}
                        />
                        <span>{t.calendarSyncNow}</span>
                      </button>
                    ) : calendarStatus?.permission === "denied" ||
                      calendarStatus?.permission === "restricted" ? (
                      <button
                        type="button"
                        onClick={() => void api.openCalendarPrivacySettings()}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] cursor-pointer"
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                        <span>{t.calendarOpenMacPrivacy}</span>
                      </button>
                    ) : (
                      <button
                        type="button"
                        disabled={calendarBusy}
                        onClick={async () => {
                          setCalendarBusy(true);
                          try {
                            await onRequestCalendarPermission();
                          } finally {
                            setCalendarBusy(false);
                          }
                        }}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] cursor-pointer disabled:opacity-60"
                      >
                        {calendarBusy ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Calendar className="h-3.5 w-3.5" />
                        )}
                        <span>{t.calendarRequestPermission}</span>
                      </button>
                    )}
                  </div>
                </div>
                {calendarStatus?.lastError && (
                  <p className="mt-2 text-scale-sm text-[var(--recording)]">
                    {calendarStatus.lastError}
                  </p>
                )}
              </div>

              {/* Enable Detection Toggle */}
              <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4 cursor-pointer">
                <div>
                  <div className="text-scale-body font-medium text-[var(--text-primary)]">
                    {t.calendarEnableTitle}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.calendarEnableBody}
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={draft.calendarEnabled}
                  onChange={(e) => update("calendarEnabled", e.target.checked)}
                  className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                />
              </label>

              {/* Lead Time & Auto-Dismiss Timeout */}
              <div className="grid grid-cols-1 gap-4 border-t border-[var(--border)] pt-4 sm:grid-cols-2">
                <div>
                  <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.calendarLeadTimeLabel}
                  </label>
                  <select
                    value={draft.calendarLeadMins}
                    onChange={(e) =>
                      update("calendarLeadMins", Number(e.target.value))
                    }
                    className="cn-select-field mt-1.5 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                  >
                    {[0, 1, 2, 5, 10].map((m) => (
                      <option key={m} value={m}>
                        {t.calendarLeadOption(m)}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.calendarTimeoutLabel}
                  </label>
                  <select
                    value={draft.calendarPromptTimeoutSecs}
                    onChange={(e) =>
                      update(
                        "calendarPromptTimeoutSecs",
                        Number(e.target.value)
                      )
                    }
                    className="cn-select-field mt-1.5 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                  >
                    {[15, 30, 45, 60].map((s) => (
                      <option key={s} value={s}>
                        {t.calendarTimeoutOption(s)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              {/* Filter Only Video/Attendee Meetings */}
              <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4 cursor-pointer">
                <div>
                  <div className="text-scale-body font-medium text-[var(--text-primary)]">
                    {t.calendarOnlyMeetingsTitle}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.calendarOnlyMeetingsBody}
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={draft.calendarOnlyMeetings}
                  onChange={(e) =>
                    update("calendarOnlyMeetings", e.target.checked)
                  }
                  className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                />
              </label>

              {/* Optional ICS URLs */}
              <div className="border-t border-[var(--border)] pt-4">
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.calendarIcsLabel}
                </label>
                <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
                  {t.calendarIcsHelp}
                </p>
                <textarea
                  rows={2}
                  value={draft.calendarIcsUrls}
                  onChange={(e) => update("calendarIcsUrls", e.target.value)}
                  placeholder={t.calendarIcsPlaceholder}
                  className="mt-2 w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>

              {/* Preview Floating Prompt Button */}
              <div className="flex items-center justify-between gap-3 border-t border-[var(--border)] pt-4">
                <button
                  type="button"
                  onClick={() => void onTriggerTestPrompt()}
                  className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3.5 py-2 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                >
                  <Bell className="h-3.5 w-3.5" />
                  <span>{t.calendarTestPrompt}</span>
                </button>
              </div>
            </>
          )}

          {tab === "audio" && (
            <>
              <div className="space-y-3">
                <label className="flex items-start justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-scale-body font-medium text-[var(--text-primary)]">
                      {t.captureSystemTitle}
                    </div>
                    <p className="text-scale-sm text-[var(--text-secondary)]">
                      {t.captureSystemBody}
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.captureSystemAudio}
                    onChange={(e) =>
                      update("captureSystemAudio", e.target.checked)
                    }
                    className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                  />
                </label>

                <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-3 cursor-pointer">
                  <div>
                    <div className="text-scale-body font-medium text-[var(--text-primary)]">
                      {t.captureMicTitle}
                    </div>
                    <p className="text-scale-sm text-[var(--text-secondary)]">
                      {t.captureMicBody}
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.captureMicrophone}
                    onChange={(e) =>
                      update("captureMicrophone", e.target.checked)
                    }
                    className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                  />
                </label>
              </div>

              <div className="border-t border-[var(--border)] pt-4">
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.micDeviceLabel}
                </label>
                <select
                  value={draft.micDeviceName ?? ""}
                  onChange={(e) =>
                    update(
                      "micDeviceName",
                      e.target.value ? e.target.value : null
                    )
                  }
                  className="cn-select-field mt-1.5 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                >
                  <option value="">{t.systemDefaultDevice}</option>
                  {audioDevices.map((d) => (
                    <option key={d.name} value={d.name}>
                      {d.name} {d.isDefault ? t.defaultSuffix : ""}
                    </option>
                  ))}
                </select>
              </div>

              {/* Personal Voiceprint ("Only my voice") & Room Noise Gate */}
              <div className="space-y-3 border-t border-[var(--border)] pt-4">
                <label className="flex items-start justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="flex items-center gap-1.5 text-scale-body font-medium text-[var(--text-primary)]">
                      <ShieldCheck className="h-4 w-4 shrink-0 text-[var(--accent)]" />
                      <span>{t.voiceFilterTitle}</span>
                    </div>
                    <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
                      {t.voiceFilterBody}
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.voiceFilterEnabled}
                    onChange={(e) =>
                      update("voiceFilterEnabled", e.target.checked)
                    }
                    className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                  />
                </label>

                <div className="rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] p-3.5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2 text-scale-sm">
                      <span
                        className="h-2 w-2 rounded-full"
                        style={{
                          backgroundColor: voiceProfile?.enrolled
                            ? "var(--accent)"
                            : "var(--text-muted)",
                        }}
                      />
                      <span
                        className={
                          voiceProfile?.enrolled
                            ? "font-medium text-[var(--accent)]"
                            : "text-[var(--text-secondary)]"
                        }
                      >
                        {voiceProfile?.enrolled
                          ? t.voiceFilterEnrolled(voiceProfile.sampleSecs)
                          : t.voiceFilterNotEnrolled}
                      </span>
                    </div>

                    <div className="flex items-center gap-2">
                      {voiceProfile?.enrolled && !enrollingVoice && (
                        <button
                          type="button"
                          onClick={() => {
                            setVoiceEnrollError(null);
                            void onClearVoiceprint();
                          }}
                          className="cn-transition inline-flex items-center gap-1 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-secondary)] hover:border-[var(--recording)]/40 hover:text-[var(--recording)] cursor-pointer"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          <span>{t.voiceFilterClearBtn}</span>
                        </button>
                      )}

                      <button
                        type="button"
                        disabled={enrollingVoice}
                        onClick={async () => {
                          setVoiceEnrollError(null);
                          setEnrollingVoice(true);
                          try {
                            await onEnrollVoiceprint();
                          } catch (err) {
                            setVoiceEnrollError(String(err));
                          } finally {
                            setEnrollingVoice(false);
                          }
                        }}
                        className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
                      >
                        {enrollingVoice ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Mic className="h-3.5 w-3.5" />
                        )}
                        <span>
                          {voiceProfile?.enrolled
                            ? t.voiceFilterReenrollBtn
                            : t.voiceFilterEnrollBtn}
                        </span>
                      </button>
                    </div>
                  </div>

                  {enrollingVoice && (
                    <div className="space-y-2 rounded-lg border border-[var(--accent)]/35 bg-[var(--accent-soft)] p-3 text-scale-sm">
                      <p className="text-[var(--text-primary)]">
                        {t.voiceFilterRecordingPrompt}
                      </p>
                      <div className="flex items-center justify-between gap-3">
                        <span className="font-medium text-[var(--accent)] tabular-nums">
                          {t.voiceFilterRecordingProgress(
                            voiceprintProgress?.elapsedSecs ?? 0,
                            voiceprintProgress?.totalSecs ?? 6
                          )}
                        </span>
                        <div className="h-2 w-32 overflow-hidden rounded-full bg-[var(--bg-surface)]">
                          <div
                            className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-75"
                            style={{
                              width: `${Math.max(
                                8,
                                Math.round((voiceprintProgress?.level ?? 0) * 100)
                              )}%`,
                            }}
                          />
                        </div>
                      </div>
                    </div>
                  )}

                  {voiceEnrollError && (
                    <p className="text-scale-sm text-[var(--recording)]">
                      {voiceEnrollError}
                    </p>
                  )}

                  {voiceProfile?.enrolled && draft.voiceFilterEnabled && (
                    <div className="border-t border-[var(--border)] pt-2.5">
                      <div className="flex items-center justify-between">
                        <label className="text-scale-sm font-medium text-[var(--text-primary)]">
                          {t.voiceFilterStrictnessLabel}
                        </label>
                        <span className="text-scale-sm text-[var(--text-muted)] tabular-nums">
                          {Math.round((draft.voiceFilterStrictness ?? 0.72) * 100)}%
                        </span>
                      </div>
                      <input
                        type="range"
                        min={0.58}
                        max={0.86}
                        step={0.02}
                        value={draft.voiceFilterStrictness ?? 0.72}
                        onChange={(e) =>
                          update(
                            "voiceFilterStrictness",
                            parseFloat(e.target.value)
                          )
                        }
                        className="mt-1.5 w-full accent-[var(--accent)]"
                      />
                      <div className="mt-1 flex justify-between text-[0.75rem] text-[var(--text-muted)]">
                        <span>{t.voiceFilterStrictnessRelaxed}</span>
                        <span>{t.voiceFilterStrictnessStrict}</span>
                      </div>
                    </div>
                  )}
                </div>

                {/* Microphone Proximity Gate */}
                <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
                  <label className="text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.micProximityLabel}
                  </label>
                  <div className="inline-flex rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                    {(
                      [
                        [0.0, t.micProximityOff],
                        [0.015, t.micProximityLow],
                        [0.028, t.micProximityMed],
                        [0.045, t.micProximityHigh],
                      ] as [number, string][]
                    ).map(([val, label]) => {
                      const active =
                        Math.abs((draft.micProximityGate ?? 0) - val) < 0.004;
                      return (
                        <button
                          key={val}
                          type="button"
                          onClick={() => update("micProximityGate", val)}
                          className={`cn-transition rounded-md px-2.5 py-1 font-medium cursor-pointer ${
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
                </div>
              </div>

              <div className="border-t border-[var(--border)] pt-4">
                <div className="flex items-center justify-between">
                  <label className="text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.diarizationSensitivityLabel}
                  </label>
                  <span className="text-scale-sm text-[var(--text-muted)] tabular-nums">
                    {Math.round(draft.diarizationSensitivity * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  min={0.62}
                  max={0.9}
                  step={0.02}
                  value={draft.diarizationSensitivity}
                  onChange={(e) =>
                    update("diarizationSensitivity", parseFloat(e.target.value))
                  }
                  className="mt-2 w-full accent-[var(--accent)]"
                />
                <div className="mt-1 flex justify-between text-scale-sm text-[var(--text-muted)]">
                  <span>{t.diarizationGroupMore}</span>
                  <span>{t.diarizationSplitMore}</span>
                </div>
              </div>

              <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4 cursor-pointer">
                <div>
                  <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.saveWavTitle}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.saveWavBody}
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={draft.saveAudioWav}
                  onChange={(e) => update("saveAudioWav", e.target.checked)}
                  className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                />
              </label>

              {diagnostics?.micPermission === "denied" && (
                <div className="rounded-lg border border-[var(--border)] bg-[var(--recording-soft)] px-3.5 py-2.5 text-scale-sm text-[var(--recording)]">
                  {t.micDeniedWarning}
                </div>
              )}
            </>
          )}

          {tab === "whisper" && (
            <>
              <div>
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.defaultTranscriptionLangLabel}
                </label>
                <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
                  {t.defaultTranscriptionLangHelp}
                </p>
                <select
                  value={draft.language}
                  onChange={(e) => update("language", e.target.value)}
                  className="cn-select-field mt-2 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                >
                  {t.languages.map((lang) => (
                    <option key={lang.id} value={lang.id}>
                      {lang.label}
                    </option>
                  ))}
                </select>
              </div>

              {/* Custom Vocabulary / Glossary (improves live Whisper + AI cleanup) */}
              <div className="border-t border-[var(--border)] pt-4">
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.customVocabLabel}
                </label>
                <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
                  {t.customVocabHelp}
                </p>
                <textarea
                  rows={2}
                  value={draft.customVocabulary ?? ""}
                  onChange={(e) => update("customVocabulary", e.target.value)}
                  placeholder={t.customVocabPlaceholder}
                  className="mt-2 w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>

              {/* Optional Auto-Cleanup on Recording Stop */}
              <label className="flex items-start justify-between gap-4 border-t border-[var(--border)] pt-4 cursor-pointer">
                <div>
                  <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.autoCleanupTitle}
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.autoCleanupBody}
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={Boolean(draft.autoCleanupTranscript)}
                  onChange={(e) =>
                    update("autoCleanupTranscript", e.target.checked)
                  }
                  className="mt-1 h-4 w-4 accent-[var(--accent)] cursor-pointer"
                />
              </label>

              <div className="space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                    {t.whisperModelsLabel}
                  </div>
                </div>
                {diagnostics?.chipName &&
                  diagnostics?.totalMemoryGb &&
                  diagnostics?.recommendedModelId && (
                    <div className="rounded-lg border border-[var(--accent)]/25 bg-[var(--accent-soft)] px-3 py-2 text-scale-sm text-[var(--accent)]">
                      {t.whisperHardwareHint(
                        diagnostics.chipName,
                        diagnostics.totalMemoryGb,
                        t.models[diagnostics.recommendedModelId]?.name ??
                          models.find(
                            (m) => m.id === diagnostics.recommendedModelId
                          )?.name ??
                          diagnostics.recommendedModelId
                      )}
                    </div>
                  )}
                <div className="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)]">
                  {models.map((m) => {
                    const prog = downloadProgress[m.id];
                    const isDownloading = prog && !prog.done && !prog.error;
                    const isSelected = draft.whisperModel === m.id;
                    const isRecommended = Boolean(
                      m.recommended ||
                        (diagnostics?.recommendedModelId &&
                          diagnostics.recommendedModelId === m.id)
                    );
                    const localized = t.models[m.id];
                    return (
                      <div
                        key={m.id}
                        className="flex items-center justify-between gap-4 p-3.5"
                      >
                        <label className="flex items-start gap-3 min-w-0 cursor-pointer">
                          <input
                            type="radio"
                            name="whisperModel"
                            checked={isSelected}
                            onChange={() => update("whisperModel", m.id)}
                            className="mt-1 accent-[var(--accent)]"
                          />
                          <div className="min-w-0">
                            <div className="flex flex-wrap items-center gap-1.5 text-scale-sm font-medium text-[var(--text-primary)]">
                              <span>{localized?.name ?? m.name}</span>
                              <span className="font-normal text-[var(--text-muted)] tabular-nums">
                                (
                                {m.sizeMb >= 1024
                                  ? `${(m.sizeMb / 1024).toFixed(1)} GB`
                                  : `${m.sizeMb} MB`}
                                )
                              </span>
                              {isRecommended && (
                                <span className="rounded-full bg-[var(--accent-soft)] px-2 py-0.5 text-[0.7rem] font-semibold text-[var(--accent)]">
                                  {t.whisperRecommendedBadge}
                                </span>
                              )}
                            </div>
                            <p className="text-scale-sm text-[var(--text-secondary)]">
                              {localized?.description ?? m.description}
                            </p>
                            {isDownloading && (
                              <div className="mt-2 h-1.5 w-48 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                                <div
                                  className="h-full bg-[var(--accent)]"
                                  style={{ width: `${prog.percent}%` }}
                                />
                              </div>
                            )}
                          </div>
                        </label>

                        {m.downloaded ? (
                          <span className="flex shrink-0 items-center gap-1 text-scale-sm font-medium text-[var(--accent)]">
                            <Check className="h-4 w-4" />
                            <span>{t.modelReady}</span>
                          </span>
                        ) : (
                          <button
                            type="button"
                            disabled={Boolean(isDownloading)}
                            onClick={() => onDownloadModel(m.id)}
                            className="cn-transition flex shrink-0 items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] disabled:opacity-60 cursor-pointer"
                          >
                            {isDownloading ? (
                              <>
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                                <span className="tabular-nums">
                                  {Math.round(prog.percent)}%
                                </span>
                              </>
                            ) : (
                              <>
                                <Download className="h-3.5 w-3.5" />
                                <span>{t.download}</span>
                              </>
                            )}
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            </>
          )}

          {tab === "ai" && (
            <div className="space-y-5">
              {/* Local AI CLIs section (Claude Code, Codex, Antigravity agy, OpenCode, Gemini CLI) */}
              <div className="space-y-3">
                <div className="space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <div className="text-scale-body font-medium text-[var(--text-primary)]">
                      {t.aiCliSectionTitle}
                    </div>
                    <button
                      type="button"
                      disabled={rescanningClis}
                      onClick={async () => {
                        setRescanningClis(true);
                        try {
                          await onRefreshAiCliProviders(draft);
                        } finally {
                          setRescanningClis(false);
                        }
                      }}
                      className="cn-transition inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1 text-scale-sm font-medium text-[var(--text-secondary)] hover:border-[var(--accent)] hover:text-[var(--text-primary)] cursor-pointer disabled:opacity-60"
                    >
                      <RefreshCw
                        className={`h-3.5 w-3.5 ${
                          rescanningClis ? "animate-spin" : ""
                        }`}
                      />
                      <span>{t.aiCliRefreshList}</span>
                    </button>
                  </div>
                  <p className="text-scale-sm text-[var(--text-secondary)]">
                    {t.aiCliSectionHelp}
                  </p>
                </div>

                <div className="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)]">
                  {aiCliProviders.map((cli) => {
                    const isActive = draft.llmProvider === cli.id;
                    const isExpanded = expandedCliId === cli.id;
                    const isVerifying = verifyingCliId === cli.id;
                    const cfg = getCliConfig(cli.id);
                    const verifyRes = cliVerifyResults[cli.id];
                    const hasCustomCfg = Boolean(
                      cfg.command.trim() ||
                        cfg.model.trim() ||
                        cfg.extraArgs.trim()
                    );

                    return (
                      <div key={cli.id} className="p-3.5 space-y-2.5">
                        <div className="flex flex-wrap items-start justify-between gap-3">
                          <div className="flex items-start gap-2.5 min-w-0 flex-1">
                            <button
                              type="button"
                              onClick={() => update("llmProvider", cli.id)}
                              aria-label={cli.name}
                              className="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded-full border cursor-pointer"
                              style={{
                                borderColor: isActive
                                  ? "var(--accent)"
                                  : "var(--border-strong)",
                              }}
                            >
                              {isActive && (
                                <span className="h-2 w-2 rounded-full bg-[var(--accent)]" />
                              )}
                            </button>

                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-2">
                                <span className="text-scale-sm font-semibold text-[var(--text-primary)]">
                                  {cli.name}
                                </span>
                                <code className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 font-mono text-[0.75rem] text-[var(--text-secondary)]">
                                  {cfg.command.trim() || cli.defaultBinary}
                                </code>
                                <span
                                  className={`inline-flex items-center gap-1 text-[0.75rem] font-medium ${
                                    cli.installed
                                      ? "text-[var(--accent)]"
                                      : "text-[var(--text-muted)]"
                                  }`}
                                >
                                  <span
                                    className="h-1.5 w-1.5 rounded-full"
                                    style={{
                                      backgroundColor: cli.installed
                                        ? "var(--accent)"
                                        : "var(--text-muted)",
                                    }}
                                  />
                                  {cli.installed
                                    ? cli.version || t.aiCliDetected
                                    : t.aiCliNotFound}
                                </span>
                                {isActive && (
                                  <span className="rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[0.75rem] font-medium text-[var(--accent)]">
                                    {t.aiCliActiveBadge}
                                  </span>
                                )}
                              </div>
                              <p className="mt-0.5 text-scale-sm text-[var(--text-secondary)]">
                                {locale === "en"
                                  ? cli.descriptionEn
                                  : cli.descriptionEs}
                              </p>
                              {cli.resolvedPath && (
                                <p className="mt-0.5 truncate font-mono text-[0.72rem] text-[var(--text-muted)]">
                                  {cli.resolvedPath}
                                </p>
                              )}
                            </div>
                          </div>

                          <div className="flex shrink-0 items-center gap-1.5">
                            {!isActive && (
                              <button
                                type="button"
                                onClick={() => update("llmProvider", cli.id)}
                                className="cn-transition rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] cursor-pointer"
                              >
                                {t.aiCliUseEngine}
                              </button>
                            )}

                            <button
                              type="button"
                              disabled={isVerifying}
                              onClick={() => void handleVerifyAiCli(cli.id)}
                              className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] disabled:opacity-60 cursor-pointer"
                            >
                              {isVerifying ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              ) : (
                                <Terminal className="h-3.5 w-3.5" />
                              )}
                              <span>
                                {isVerifying
                                  ? t.aiCliVerifying
                                  : t.aiCliVerify}
                              </span>
                            </button>

                            <button
                              type="button"
                              onClick={() =>
                                setExpandedCliId((prev) =>
                                  prev === cli.id ? null : cli.id
                                )
                              }
                              className={`cn-transition inline-flex items-center gap-1 rounded-lg px-2 py-1.5 text-scale-sm font-medium cursor-pointer ${
                                isExpanded || hasCustomCfg
                                  ? "text-[var(--accent)] hover:bg-[var(--accent-soft)]"
                                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]"
                              }`}
                            >
                              <span>
                                {isExpanded
                                  ? t.aiCliHideConfig
                                  : t.aiCliConfigure}
                              </span>
                              {isExpanded ? (
                                <ChevronUp className="h-3.5 w-3.5" />
                              ) : (
                                <ChevronDown className="h-3.5 w-3.5" />
                              )}
                            </button>
                          </div>
                        </div>

                        {/* Live verification result banner */}
                        {verifyRes && (
                          <div
                            className={`flex items-start gap-2 rounded-lg px-3 py-2 text-scale-sm ${
                              verifyRes.ok
                                ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                                : "bg-[var(--recording-soft)] text-[var(--recording)]"
                            }`}
                          >
                            {verifyRes.ok ? (
                              <Check className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                            ) : (
                              <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                            )}
                            <span className="min-w-0 break-words">
                              {verifyRes.ok
                                ? t.aiCliVerifyOk(
                                    verifyRes.latencyMs,
                                    verifyRes.sampleReply || "OK"
                                  )
                                : verifyRes.error}
                            </span>
                          </div>
                        )}

                        {/* Expandable per-CLI Configuration */}
                        {isExpanded && (
                          <div className="grid grid-cols-1 gap-3 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] p-3 sm:grid-cols-3">
                            <div>
                              <label className="block text-[0.75rem] font-medium text-[var(--text-secondary)]">
                                {t.aiCliBinaryLabel}
                              </label>
                              <input
                                type="text"
                                value={cfg.command}
                                onChange={(e) =>
                                  updateCliConfig(
                                    cli.id,
                                    "command",
                                    e.target.value
                                  )
                                }
                                placeholder={
                                  cli.resolvedPath || cli.defaultBinary
                                }
                                className="mt-1 min-h-9 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 font-mono text-[0.78rem] text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                              />
                            </div>

                            <div>
                              <label className="block text-[0.75rem] font-medium text-[var(--text-secondary)]">
                                {t.aiCliModelLabel}
                              </label>
                              <input
                                type="text"
                                value={cfg.model}
                                onChange={(e) =>
                                  updateCliConfig(
                                    cli.id,
                                    "model",
                                    e.target.value
                                  )
                                }
                                placeholder={cli.modelPlaceholder}
                                className="mt-1 min-h-9 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                              />
                            </div>

                            <div>
                              <label className="block text-[0.75rem] font-medium text-[var(--text-secondary)]">
                                {t.aiCliExtraArgsLabel}
                              </label>
                              <input
                                type="text"
                                value={cfg.extraArgs}
                                onChange={(e) =>
                                  updateCliConfig(
                                    cli.id,
                                    "extraArgs",
                                    e.target.value
                                  )
                                }
                                placeholder={cli.extraArgsPlaceholder || "--flag"}
                                className="mt-1 min-h-9 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-2.5 py-1.5 font-mono text-[0.78rem] text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                              />
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>

              {/* Other Engines: Built-in Local, Ollama, Compatible API */}
              <div className="border-t border-[var(--border)] pt-4 space-y-3">
                <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.aiOtherEnginesTitle}
                </div>
                <div className="inline-flex flex-wrap rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                  {(
                    [
                      ["local_builtin", t.aiLocalBuiltin],
                      ["ollama", t.aiOllama],
                      ["openai_compatible", t.aiOpenaiCompatible],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => update("llmProvider", id)}
                      className={`cn-transition rounded-md px-3 py-1.5 font-medium cursor-pointer ${
                        draft.llmProvider === id
                          ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                          : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                <p className="text-scale-sm text-[var(--text-secondary)]">
                  {draft.llmProvider === "local_builtin"
                    ? t.aiLocalBuiltinDesc
                    : draft.llmProvider === "ollama" ||
                      draft.llmProvider === "openai_compatible"
                    ? t.aiExternalDesc
                    : t.aiCliDesc}
                </p>

                {(draft.llmProvider === "ollama" ||
                  draft.llmProvider === "openai_compatible") && (
                  <div className="space-y-3 pt-2">
                    <div>
                      <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                        {t.baseUrlLabel}
                      </label>
                      <input
                        type="text"
                        value={draft.llmBaseUrl}
                        onChange={(e) => update("llmBaseUrl", e.target.value)}
                        placeholder="http://localhost:11434/v1"
                        className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                      />
                    </div>

                    <div>
                      <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                        {t.modelLabel}
                      </label>
                      <input
                        type="text"
                        value={draft.llmModel}
                        onChange={(e) => update("llmModel", e.target.value)}
                        placeholder="llama3.2"
                        className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                      />
                    </div>

                    {draft.llmProvider === "openai_compatible" && (
                      <div>
                        <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                          {t.apiKeyLabel}
                        </label>
                        <input
                          type="password"
                          value={draft.llmApiKey}
                          onChange={(e) => update("llmApiKey", e.target.value)}
                          placeholder="sk-..."
                          className="mt-1.5 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                        />
                      </div>
                    )}
                  </div>
                )}
              </div>

              {/* Standing Default Focus Context for Action Item Extraction */}
              <div className="border-t border-[var(--border)] pt-4 space-y-1.5">
                <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.settingsActionContextTitle}
                </label>
                <p className="text-scale-sm text-[var(--text-secondary)]">
                  {t.settingsActionContextHelp}
                </p>
                <textarea
                  rows={3}
                  value={draft.actionExtractionContext ?? ""}
                  onChange={(e) =>
                    update("actionExtractionContext", e.target.value)
                  }
                  placeholder={t.settingsActionContextPlaceholder}
                  className="mt-1.5 w-full resize-y rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2 text-scale-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>
            </div>
          )}

          {tab === "integrations" && (
            <div className="space-y-5">
              <p className="text-scale-sm text-[var(--text-secondary)]">
                {t.integrationsIntro}
              </p>

              <div className="space-y-5">
                {providers.map((provider) => {
                  const cfg = cfgDrafts[provider.id] ?? {
                    providerId: provider.id,
                    enabled: false,
                    transport: provider.defaultTransport,
                    cliCommand: "",
                    mcpCommand: "",
                    defaultLabels: [],
                  };
                  const status = connInfo[provider.id];
                  const activeTransport =
                    provider.transports.find((tr) => tr.id === cfg.transport) ??
                    provider.transports[0];
                  const description =
                    locale === "en"
                      ? provider.descriptionEn
                      : provider.descriptionEs;
                  const isMcp = activeTransport?.id === "mcp";

                  return (
                    <section
                      key={provider.id}
                      className="rounded-xl border border-[var(--border)] bg-[var(--bg-canvas)] p-4 space-y-3.5"
                    >
                      <div className="flex items-start justify-between gap-3">
                        <div>
                          <div className="text-scale-body font-semibold text-[var(--text-primary)]">
                            {provider.name}
                          </div>
                          <p className="text-scale-sm text-[var(--text-secondary)]">
                            {description}
                          </p>
                        </div>

                        <label className="inline-flex items-center gap-2 text-scale-sm text-[var(--text-secondary)] cursor-pointer">
                          <span>{t.integrationsEnabledLabel}</span>
                          <input
                            type="checkbox"
                            checked={cfg.enabled}
                            onChange={(e) =>
                              updateProviderDraft(provider.id, (c) => ({
                                ...c,
                                enabled: e.target.checked,
                              }))
                            }
                            className="h-4 w-4 accent-[var(--accent)] cursor-pointer"
                          />
                        </label>
                      </div>

                      {/* Connection mode selector: CLI vs MCP (no access tokens!) */}
                      <div>
                        <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                          {t.integrationsTransportLabel}
                        </div>
                        <div className="mt-1.5 inline-flex flex-wrap rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
                          {provider.transports.map((tr) => {
                            const selected = tr.id === activeTransport?.id;
                            return (
                              <button
                                key={tr.id}
                                type="button"
                                onClick={() =>
                                  updateProviderDraft(provider.id, (c) => ({
                                    ...c,
                                    transport: tr.id,
                                  }))
                                }
                                className={`cn-transition rounded-md px-3 py-1 font-medium cursor-pointer ${
                                  selected
                                    ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.06)]"
                                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                                }`}
                              >
                                {locale === "en" ? tr.labelEn : tr.labelEs}
                              </button>
                            );
                          })}
                        </div>
                        {activeTransport && (
                          <p className="mt-1.5 text-scale-sm text-[var(--text-secondary)]">
                            {locale === "en"
                              ? activeTransport.descriptionEn
                              : activeTransport.descriptionEs}
                          </p>
                        )}
                      </div>

                      {/* Command or MCP URL */}
                      {activeTransport && (
                        <div>
                          <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                            {locale === "en"
                              ? activeTransport.commandLabelEn
                              : activeTransport.commandLabelEs}
                          </label>
                          <input
                            type="text"
                            value={isMcp ? cfg.mcpCommand : cfg.cliCommand}
                            onChange={(e) =>
                              updateProviderDraft(provider.id, (c) =>
                                isMcp
                                  ? { ...c, mcpCommand: e.target.value }
                                  : { ...c, cliCommand: e.target.value }
                              )
                            }
                            placeholder={activeTransport.defaultCommand}
                            className="mt-1 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                          />
                          <p className="mt-1 text-scale-sm text-[var(--text-muted)]">
                            {locale === "en"
                              ? activeTransport.detectedHintEn
                              : activeTransport.detectedHintEs}
                          </p>
                        </div>
                      )}

                      {/* Test connection + live account info */}
                      <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
                        <button
                          type="button"
                          disabled={testingId === provider.id}
                          onClick={() => void handleTestProvider(provider.id)}
                          className="cn-transition inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-1.5 text-scale-sm font-medium text-[var(--text-primary)] hover:border-[var(--accent)] disabled:opacity-60 cursor-pointer"
                        >
                          {testingId === provider.id ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <Plug className="h-3.5 w-3.5" />
                          )}
                          <span>
                            {testingId === provider.id
                              ? t.integrationsTesting
                              : t.integrationsTestConnection}
                          </span>
                        </button>

                        {status?.ok && (
                          <span className="inline-flex items-center gap-1 text-scale-sm font-medium text-[var(--accent)]">
                            <Check className="h-3.5 w-3.5" />
                            <span>
                              {t.integrationsConnectedAs(
                                status.ok.accountName,
                                status.ok.accountDetail
                              )}
                            </span>
                          </span>
                        )}
                      </div>

                      {status?.err && (
                        <p className="text-scale-sm text-[var(--recording)]">
                          {status.err}
                        </p>
                      )}

                      {provider.supportsLabels && (
                        <div className="border-t border-[var(--border)] pt-3">
                          <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                            {t.integrationsDefaultLabels}
                          </label>
                          <input
                            type="text"
                            value={cfg.defaultLabels.join(", ")}
                            onChange={(e) =>
                              updateProviderDraft(provider.id, (c) => ({
                                ...c,
                                defaultLabels: e.target.value
                                  .split(",")
                                  .map((s) => s.trim())
                                  .filter(Boolean),
                              }))
                            }
                            placeholder={t.integrationsDefaultLabelsPlaceholder}
                            className="mt-1 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                          />
                        </div>
                      )}
                    </section>
                  );
                })}
              </div>

              <p className="text-scale-sm text-[var(--text-muted)]">
                {t.integrationsFutureNote}
              </p>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-2 border-t border-[var(--border)] px-5 py-3.5">
          <button
            type="button"
            onClick={onClose}
            className="cn-transition rounded-lg px-3.5 py-1.5 text-scale-sm font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {t.cancel}
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={handleSave}
            className="cn-transition rounded-lg bg-[var(--accent)] px-4 py-1.5 text-scale-sm font-medium text-[var(--accent-ink)] hover:bg-[var(--accent-hover)] disabled:opacity-60 cursor-pointer"
          >
            {saving ? t.saving : t.saveChanges}
          </button>
        </div>
      </div>
    </div>
  );
};
