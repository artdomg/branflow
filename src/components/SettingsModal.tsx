import React, { useEffect, useState } from "react";
import { Check, Download, Loader2, Plug, X } from "lucide-react";
import { api } from "../lib/api";
import type {
  AppSettings,
  AudioDeviceInfo,
  ModelDownloadProgress,
  ProviderConfig,
  ProviderConnectionInfo,
  ProviderMetadata,
  ProviderTarget,
  SystemDiagnostics,
  WhisperModelInfo,
} from "../types";
import { useI18n, type UiLocale } from "../lib/i18n";

export type SettingsTab = "general" | "audio" | "whisper" | "ai" | "integrations";

interface SettingsModalProps {
  open: boolean;
  initialTab?: SettingsTab;
  settings: AppSettings;
  audioDevices: AudioDeviceInfo[];
  models: WhisperModelInfo[];
  downloadProgress: Record<string, ModelDownloadProgress>;
  diagnostics: SystemDiagnostics | null;
  providers: ProviderMetadata[];
  providerConfigs: ProviderConfig[];
  onClose: () => void;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onSaveProviderConfigs: (configs: ProviderConfig[]) => Promise<void>;
  onChangeUiLanguage: (lang: UiLocale) => Promise<void>;
  onChangeTheme: (theme: "light" | "dark") => Promise<void>;
  onDownloadModel: (modelId: string) => Promise<void>;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialTab = "general",
  settings,
  audioDevices,
  models,
  downloadProgress,
  diagnostics,
  providers,
  providerConfigs,
  onClose,
  onSaveSettings,
  onSaveProviderConfigs,
  onChangeUiLanguage,
  onChangeTheme,
  onDownloadModel,
}) => {
  const { locale, t } = useI18n();
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);

  // Per-provider integration drafts & live test states
  const [cfgDrafts, setCfgDrafts] = useState<Record<string, ProviderConfig>>({});
  const [testingId, setTestingId] = useState<string | null>(null);
  const [connInfo, setConnInfo] = useState<
    Record<string, { ok?: ProviderConnectionInfo; err?: string }>
  >({});
  const [targetsMap, setTargetsMap] = useState<Record<string, ProviderTarget[]>>(
    {}
  );

  useEffect(() => {
    if (open) {
      setTab(initialTab);
      setDraft(settings);
      const map: Record<string, ProviderConfig> = {};
      for (const p of providers) {
        const existing = providerConfigs.find((c) => c.providerId === p.id);
        map[p.id] = existing
          ? structuredClone(existing)
          : {
              providerId: p.id,
              enabled: false,
              credentials: {},
              defaultTargetId: "",
              defaultTargetName: "",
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

  const updateProviderDraft = (
    pid: string,
    updater: (prev: ProviderConfig) => ProviderConfig
  ) => {
    setCfgDrafts((prev) => {
      const current = prev[pid] ?? {
        providerId: pid,
        enabled: false,
        credentials: {},
        defaultTargetId: "",
        defaultTargetName: "",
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
      // Auto-enable on successful connection and load destinations (repos / teams)
      updateProviderDraft(pid, (c) => ({ ...c, enabled: true }));
      const list = await api.listProviderTargets(pid, cfg);
      setTargetsMap((prev) => ({ ...prev, [pid]: list }));
      if (!cfg.defaultTargetId && list.length > 0) {
        updateProviderDraft(pid, (c) => ({
          ...c,
          enabled: true,
          defaultTargetId: list[0].id,
          defaultTargetName: list[0].name,
        }));
      }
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

              <div className="space-y-2.5">
                <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.whisperModelsLabel}
                </div>
                <div className="divide-y divide-[var(--border)] rounded-xl border border-[var(--border)]">
                  {models.map((m) => {
                    const prog = downloadProgress[m.id];
                    const isDownloading = prog && !prog.done && !prog.error;
                    const isSelected = draft.whisperModel === m.id;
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
                            <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                              {localized?.name ?? m.name}{" "}
                              <span className="font-normal text-[var(--text-muted)] tabular-nums">
                                ({m.sizeMb} MB)
                              </span>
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
            <div className="space-y-4">
              <div>
                <div className="text-scale-sm font-medium text-[var(--text-primary)]">
                  {t.aiEngineLabel}
                </div>
                <div className="mt-2 inline-flex rounded-lg bg-[var(--bg-subtle)] p-0.5 text-scale-sm">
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
                <p className="mt-2 text-scale-sm text-[var(--text-secondary)]">
                  {draft.llmProvider === "local_builtin"
                    ? t.aiLocalBuiltinDesc
                    : t.aiExternalDesc}
                </p>
              </div>

              {draft.llmProvider !== "local_builtin" && (
                <div className="space-y-3 border-t border-[var(--border)] pt-4">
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
                    credentials: {},
                    defaultTargetId: "",
                    defaultTargetName: "",
                    defaultLabels: [],
                  };
                  const status = connInfo[provider.id];
                  const loadedTargets = targetsMap[provider.id] ?? [];
                  const targetLabel =
                    locale === "en"
                      ? provider.targetLabelEn
                      : provider.targetLabelEs;
                  const description =
                    locale === "en"
                      ? provider.descriptionEn
                      : provider.descriptionEs;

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

                      {/* Schema-driven fields for any provider */}
                      <div className="space-y-3">
                        {provider.fields.map((field) => (
                          <div key={field.key}>
                            <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                              {locale === "en" ? field.labelEn : field.labelEs}
                            </label>
                            <input
                              type={field.secret ? "password" : "text"}
                              value={cfg.credentials[field.key] ?? ""}
                              onChange={(e) =>
                                updateProviderDraft(provider.id, (c) => ({
                                  ...c,
                                  credentials: {
                                    ...c.credentials,
                                    [field.key]: e.target.value,
                                  },
                                }))
                              }
                              placeholder={field.placeholder}
                              className="mt-1 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                            />
                            <p className="mt-1 text-scale-sm text-[var(--text-muted)]">
                              {locale === "en" ? field.helpEn : field.helpEs}
                            </p>
                          </div>
                        ))}
                      </div>

                      {/* Test connection + live target list */}
                      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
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

                      {/* Default target (repo / team) & default labels */}
                      <div className="grid grid-cols-1 gap-3 border-t border-[var(--border)] pt-3 sm:grid-cols-2">
                        <div>
                          <label className="block text-scale-sm font-medium text-[var(--text-primary)]">
                            {targetLabel}
                          </label>
                          {loadedTargets.length > 0 ? (
                            <select
                              value={cfg.defaultTargetId}
                              onChange={(e) => {
                                const chosen = loadedTargets.find(
                                  (tg) => tg.id === e.target.value
                                );
                                updateProviderDraft(provider.id, (c) => ({
                                  ...c,
                                  defaultTargetId: e.target.value,
                                  defaultTargetName:
                                    chosen?.name ?? e.target.value,
                                }));
                              }}
                              className="cn-select-field mt-1 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none cursor-pointer"
                            >
                              <option value="">
                                {t.integrationsSelectTarget}
                              </option>
                              {loadedTargets.map((tg) => (
                                <option key={tg.id} value={tg.id}>
                                  {tg.name}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <input
                              type="text"
                              value={cfg.defaultTargetId}
                              onChange={(e) =>
                                updateProviderDraft(provider.id, (c) => ({
                                  ...c,
                                  defaultTargetId: e.target.value,
                                  defaultTargetName: e.target.value,
                                }))
                              }
                              placeholder={provider.targetPlaceholder}
                              className="mt-1 min-h-10 w-full rounded-lg border border-[var(--border)] bg-[var(--bg-surface)] px-3 py-2 text-scale-sm text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
                            />
                          )}
                        </div>

                        {provider.supportsLabels && (
                          <div>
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
                      </div>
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
