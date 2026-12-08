import React, { useCallback, useEffect, useRef, useState } from "react";
import { Download, Loader2, Trash2, X } from "lucide-react";
import { api } from "./lib/api";
import {
  checkForAppUpdate,
  getAppVersion,
  installAppUpdate,
  type AppUpdateInfo,
} from "./lib/updater";
import { formatTimestampMs } from "./lib/format";
import {
  formatRecordingWarning,
  I18nProvider,
  MESSAGES,
  normalizeLocale,
  type UiLocale,
} from "./lib/i18n";
import type {
  ActionItem,
  ActiveCallApp,
  AiCliProviderInfo,
  AppSettings,
  AudioDeviceInfo,
  AudioLevelsEvent,
  BulkUpdateActionItemsPayload,
  CalendarEvent,
  CalendarStatus,
  CreateTicketRequest,
  MeetingDetail,
  MeetingSummary,
  ModelDownloadProgress,
  NoteTemplate,
  ProviderConfig,
  ProviderMetadata,
  RecordingStatus,
  SystemDiagnostics,
  TranscriptSegment,
  UpdateActionItemPayload,
  UserVoiceProfileSummary,
  VoiceprintEnrollProgress,
  WhisperModelInfo,
} from "./types";
import { Sidebar } from "./components/Sidebar";
import { NoteWorkspace, type NoteViewMode } from "./components/NoteWorkspace";
import { TranscriptDrawer } from "./components/TranscriptDrawer";
import { SettingsModal, type SettingsTab } from "./components/SettingsModal";
import { TicketCreateModal } from "./components/TicketCreateModal";
import { ProjectPickerModal } from "./components/ProjectPickerModal";

const DEFAULT_SETTINGS: AppSettings = {
  whisperModel: "base",
  customModelPath: null,
  language: "es",
  customVocabulary: "",
  autoCleanupTranscript: false,
  uiLanguage: "es",
  micDeviceName: null,
  captureSystemAudio: true,
  captureMicrophone: true,
  saveAudioWav: false,
  diarizationSensitivity: 0.78,
  voiceFilterEnabled: true,
  voiceFilterStrictness: 0.72,
  micProximityGate: 0.0,
  llmProvider: "local_builtin",
  llmBaseUrl: "http://localhost:11434/v1",
  llmModel: "llama3.2",
  llmApiKey: "",
  aiCliConfigs: {},
  actionExtractionContext: "",
  theme: "light",
  userDisplayName: "Tú",
  closeToTray: true,
  calendarEnabled: true,
  calendarLeadMins: 2,
  calendarPromptTimeoutSecs: 30,
  calendarOnlyMeetings: false,
  calendarIcsUrls: "",
};

const EMPTY_RECORDING: RecordingStatus = {
  isRecording: false,
  isPaused: false,
  meetingId: null,
  elapsedSecs: 0,
  systemAudioActive: false,
  micActive: false,
  whisperReady: true,
  warning: null,
};

export function App() {
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  const [folders, setFolders] = useState<string[]>([]);
  const [selectedMeetingId, setSelectedMeetingId] = useState<string | null>(null);
  const [detail, setDetail] = useState<MeetingDetail | null>(null);
  const [templates, setTemplates] = useState<NoteTemplate[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [audioDevices, setAudioDevices] = useState<AudioDeviceInfo[]>([]);
  const [activeCallApps, setActiveCallApps] = useState<ActiveCallApp[]>([]);
  const [upcomingEvents, setUpcomingEvents] = useState<CalendarEvent[]>([]);
  const [calendarStatus, setCalendarStatus] = useState<CalendarStatus | null>(
    null
  );
  const [models, setModels] = useState<WhisperModelInfo[]>([]);
  const [diagnostics, setDiagnostics] = useState<SystemDiagnostics | null>(null);
  const [aiCliProviders, setAiCliProviders] = useState<AiCliProviderInfo[]>([]);
  const [voiceProfile, setVoiceProfile] =
    useState<UserVoiceProfileSummary | null>(null);
  const [voiceprintProgress, setVoiceprintProgress] =
    useState<VoiceprintEnrollProgress | null>(null);
  const [providers, setProviders] = useState<ProviderMetadata[]>([]);
  const [providerConfigs, setProviderConfigs] = useState<ProviderConfig[]>([]);
  const [downloadProgress, setDownloadProgress] = useState<
    Record<string, ModelDownloadProgress>
  >({});

  const [activeFolder, setActiveFolder] = useState("Todas");
  const [searchQuery, setSearchQuery] = useState("");
  const [recordingStatus, setRecordingStatus] =
    useState<RecordingStatus>(EMPTY_RECORDING);
  const [audioLevels, setAudioLevels] = useState<AudioLevelsEvent | null>(null);

  const [drawerOpen, setDrawerOpen] = useState(true);
  const [viewMode, setViewMode] = useState<NoteViewMode>("raw");
  const [activeAiEngine, setActiveAiEngine] = useState<string>("local_builtin");
  const [highlightedSegmentId, setHighlightedSegmentId] = useState<
    string | null
  >(null);
  const [showPostRecordingBanner, setShowPostRecordingBanner] = useState(false);
  const [mobileSidebarOpen, setMobileSidebarOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsInitialTab, setSettingsInitialTab] =
    useState<SettingsTab>("general");
  const [ticketModalItems, setTicketModalItems] = useState<ActionItem[]>([]);
  const [projectPickerOpen, setProjectPickerOpen] = useState(false);
  const [deleteConfirmMeeting, setDeleteConfirmMeeting] = useState<{
    id: string;
    title: string;
  } | null>(null);
  const [isDeletingMeeting, setIsDeletingMeeting] = useState(false);

  const [isEnhancing, setIsEnhancing] = useState(false);
  const [isStoppingRecording, setIsStoppingRecording] = useState(false);
  const [isImportingAudio, setIsImportingAudio] = useState(false);
  const [isCleaningTranscript, setIsCleaningTranscript] = useState(false);
  const [canUndoCleanup, setCanUndoCleanup] = useState(false);
  const [originalSegments, setOriginalSegments] = useState<TranscriptSegment[]>(
    []
  );
  const [isExtractingActions, setIsExtractingActions] = useState(false);
  const [saveState, setSaveState] = useState<"saved" | "saving">("saved");
  const [toast, setToast] = useState<string | null>(null);

  // Native auto-update state (tauri-plugin-updater)
  const [appVersion, setAppVersion] = useState("0.1.0");
  const [updateState, setUpdateState] = useState<
    | "idle"
    | "checking"
    | "up-to-date"
    | "available"
    | "downloading"
    | "installing"
    | "error"
  >("idle");
  const [updateInfo, setUpdateInfo] = useState<AppUpdateInfo | null>(null);
  const [updateProgressPct, setUpdateProgressPct] = useState<number | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const saveTimerRef = useRef<number | null>(null);
  const pendingPatchRef = useRef<Record<string, string>>({});
  const selectedIdRef = useRef<string | null>(null);
  const recordingStatusRef = useRef<RecordingStatus>(EMPTY_RECORDING);
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);

  const locale: UiLocale = normalizeLocale(settings.uiLanguage);
  const t = MESSAGES[locale];
  const localeRef = useRef<UiLocale>(locale);
  localeRef.current = locale;
  recordingStatusRef.current = recordingStatus;
  settingsRef.current = settings;

  useEffect(() => {
    selectedIdRef.current = selectedMeetingId;
  }, [selectedMeetingId]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((curr) => (curr === msg ? null : curr));
    }, 4200);
  }, []);

  const openSettings = (tab: SettingsTab = "general") => {
    setSettingsInitialTab(tab);
    setSettingsOpen(true);
  };

  const handleCheckForUpdates = useCallback(async (silent = false) => {
    setUpdateState("checking");
    setUpdateError(null);
    try {
      const found = await checkForAppUpdate();
      if (found) {
        setUpdateInfo(found);
        setUpdateState("available");
        setUpdateBannerDismissed(false);
      } else {
        setUpdateInfo(null);
        setUpdateState(silent ? "idle" : "up-to-date");
      }
    } catch (e) {
      if (silent) {
        setUpdateState("idle");
      } else {
        setUpdateState("error");
        setUpdateError(
          MESSAGES[localeRef.current].updatesCheckError(String(e))
        );
      }
    }
  }, []);

  const handleInstallUpdate = useCallback(async () => {
    if (!updateInfo) return;
    if (recordingStatus.isRecording) {
      showToast(MESSAGES[localeRef.current].updatesRecordingBlocked);
      return;
    }
    setUpdateError(null);
    setUpdateState("downloading");
    setUpdateProgressPct(null);
    try {
      await installAppUpdate(updateInfo, (pct, phase) => {
        setUpdateProgressPct(pct);
        setUpdateState(phase);
      });
    } catch (e) {
      setUpdateState("error");
      const msg = MESSAGES[localeRef.current].updatesInstallError(String(e));
      setUpdateError(msg);
      showToast(msg);
    }
  }, [updateInfo, recordingStatus.isRecording, showToast]);

  useEffect(() => {
    void getAppVersion().then(setAppVersion);
    const timer = window.setTimeout(() => {
      void handleCheckForUpdates(true);
    }, 4500);
    return () => window.clearTimeout(timer);
  }, [handleCheckForUpdates]);

  useEffect(() => {
    document.documentElement.setAttribute(
      "data-theme",
      settings.theme === "dark" ? "dark" : "light"
    );
  }, [settings.theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = MESSAGES[locale].appTitle;
  }, [locale]);

  useEffect(() => {
    if (window.innerWidth < 1024) {
      setDrawerOpen(false);
    }
  }, []);

  const refreshMeetingsList = useCallback(
    async (folderOverride?: string, queryOverride?: string) => {
      const f = folderOverride ?? activeFolder;
      const q = queryOverride ?? searchQuery;
      const [list, fl] = await Promise.all([
        api.listMeetings(f, q),
        api.listFolders(),
      ]);
      setMeetings(list);
      setFolders(fl);
      return list;
    },
    [activeFolder, searchQuery]
  );

  const loadMeeting = useCallback(
    async (id: string) => {
      try {
        const [d, origSegs] = await Promise.all([
          api.getMeetingDetail(id),
          api.getOriginalTranscript(id),
        ]);
        setDetail(d);
        setSelectedMeetingId(id);
        setOriginalSegments(origSegs);
        setCanUndoCleanup(origSegs.length > 0);
        setShowPostRecordingBanner(false);
        setHighlightedSegmentId(null);
        if (
          d.meeting.enhancedNotes.trim().length > 0 &&
          d.meeting.status === "completed"
        ) {
          setViewMode("enhanced");
        } else {
          setViewMode("raw");
        }
      } catch (err) {
        showToast(MESSAGES[localeRef.current].toastLoadError(String(err)));
      }
    },
    [showToast]
  );

  // Initial bootstrap
  useEffect(() => {
    let mounted = true;
    (async () => {
      try {
        const [
          loadedSettings,
          loadedTemplates,
          loadedDevices,
          loadedModels,
          loadedDiag,
          loadedRec,
          loadedApps,
          loadedProviders,
          loadedProviderConfigs,
          loadedCalStatus,
          loadedUpcoming,
          loadedAiClis,
          loadedVoiceProfile,
          list,
          fl,
        ] = await Promise.all([
          api.getSettings(),
          api.listTemplates(),
          api.listAudioDevices(),
          api.listWhisperModels(),
          api.getSystemDiagnostics(),
          api.getRecordingStatus(),
          api.listActiveCallApps(),
          api.listTicketProviders(),
          api.listProviderConfigs(),
          api.getCalendarStatus(),
          api.listUpcomingCalendarEvents(false),
          api.listAiCliProviders(),
          api.getUserVoiceProfile(),
          api.listMeetings("Todas", ""),
          api.listFolders(),
        ]);

        if (!mounted) return;
        setSettings({
          ...DEFAULT_SETTINGS,
          ...loadedSettings,
          uiLanguage: normalizeLocale(loadedSettings.uiLanguage),
        });
        const firstInstalledCli = loadedAiClis.find((c) => c.installed)?.id;
        setActiveAiEngine(
          loadedSettings.llmProvider !== "local_builtin"
            ? loadedSettings.llmProvider
            : firstInstalledCli ?? "local_builtin"
        );
        setAiCliProviders(loadedAiClis);
        setVoiceProfile(loadedVoiceProfile);
        setTemplates(loadedTemplates);
        setAudioDevices(loadedDevices);
        setModels(loadedModels);
        setDiagnostics(loadedDiag);
        setRecordingStatus(loadedRec);
        setActiveCallApps(loadedApps);
        setProviders(loadedProviders);
        setProviderConfigs(loadedProviderConfigs);
        setCalendarStatus(loadedCalStatus);
        setUpcomingEvents(loadedUpcoming);
        setMeetings(list);
        setFolders(fl);

        if (list.length > 0) {
          const [firstDetail, firstOriginals] = await Promise.all([
            api.getMeetingDetail(list[0].id),
            api.getOriginalTranscript(list[0].id),
          ]);
          if (mounted) {
            setDetail(firstDetail);
            setSelectedMeetingId(list[0].id);
            setOriginalSegments(firstOriginals);
            setCanUndoCleanup(firstOriginals.length > 0);
            setViewMode(
              firstDetail.meeting.enhancedNotes.trim().length > 0 &&
                firstDetail.meeting.status === "completed"
                ? "enhanced"
                : "raw"
            );
          }
        }
      } catch (err) {
        if (mounted) {
          showToast(MESSAGES[localeRef.current].toastStartError(String(err)));
        }
      }
    })();

    return () => {
      mounted = false;
    };
  }, [showToast]);

  useEffect(() => {
    const timer = window.setInterval(async () => {
      try {
        const apps = await api.listActiveCallApps();
        setActiveCallApps(apps);
      } catch {
        // Ignore transient poll errors
      }
    }, 6000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      refreshMeetingsList(activeFolder, searchQuery);
    }, 120);
    return () => window.clearTimeout(timer);
  }, [activeFolder, searchQuery, refreshMeetingsList]);

  const refreshMeetingsListRef = useRef(refreshMeetingsList);
  refreshMeetingsListRef.current = refreshMeetingsList;
  const showToastRef = useRef(showToast);
  showToastRef.current = showToast;
  const handleCheckForUpdatesRef = useRef(handleCheckForUpdates);
  handleCheckForUpdatesRef.current = handleCheckForUpdates;
  const handleCreateMeetingRef = useRef<
    (title?: string, platform?: string) => Promise<MeetingDetail | null>
  >(async () => null);
  const handleStopRecordingRef = useRef<() => Promise<void>>(async () => {});

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const bind = async (register: () => Promise<() => void>) => {
      try {
        const unlisten = await register();
        if (disposed) {
          unlisten();
        } else {
          unlisteners.push(unlisten);
        }
      } catch {
        // Ignore listener registration errors in non-Tauri environments
      }
    };

    void (async () => {
      await Promise.all([
        bind(() =>
          api.onTranscriptSegment((seg: TranscriptSegment) => {
            setDetail((prev) => {
              if (!prev || prev.meeting.id !== seg.meetingId) return prev;
              if (prev.segments.some((s) => s.id === seg.id)) return prev;
              const nextTalkSecs = Math.max(
                0.3,
                (seg.endMs - seg.startMs) / 1000
              );
              const hasSpeaker = prev.speakers.some(
                (s) => s.id === seg.speakerId
              );
              const updatedSpeakers = hasSpeaker
                ? prev.speakers.map((s) =>
                    s.id === seg.speakerId
                      ? {
                          ...s,
                          totalTalkSecs: s.totalTalkSecs + nextTalkSecs,
                          segmentCount: s.segmentCount + 1,
                        }
                      : s
                  )
                : [
                    ...prev.speakers,
                    {
                      id: seg.speakerId,
                      meetingId: seg.meetingId,
                      label: seg.speakerLabel,
                      isLocalUser: seg.isLocalUser,
                      color: seg.speakerColor,
                      avgPitchHz: 0,
                      totalTalkSecs: nextTalkSecs,
                      segmentCount: 1,
                    },
                  ];
              const last = prev.segments[prev.segments.length - 1];
              const nextSegments =
                !last || seg.startMs >= last.startMs
                  ? [...prev.segments, seg]
                  : [...prev.segments, seg].sort(
                      (a, b) => a.startMs - b.startMs
                    );
              return {
                ...prev,
                speakers: updatedSpeakers,
                segments: nextSegments,
              };
            });
            void refreshMeetingsListRef.current();
          })
        ),

        bind(() =>
          api.onAudioLevels((ev: AudioLevelsEvent) => {
            setAudioLevels(ev);
          })
        ),

        bind(() =>
          api.onSpeakersUpdated((meetingId: string) => {
            if (selectedIdRef.current !== meetingId) return;
            api
              .getMeetingDetail(meetingId)
              .then((fresh) => {
                if (selectedIdRef.current !== meetingId) return;
                setDetail((prev) => {
                  if (!prev || prev.meeting.id !== meetingId) return fresh;
                  // Merge speakers & segments without overwriting unsaved edits or newer live segments
                  const segMap = new Map<string, TranscriptSegment>();
                  for (const s of fresh.segments) segMap.set(s.id, s);
                  for (const s of prev.segments) {
                    if (!segMap.has(s.id)) segMap.set(s.id, s);
                  }
                  const mergedSegs = Array.from(segMap.values()).sort(
                    (a, b) => a.startMs - b.startMs
                  );
                  const pending = pendingPatchRef.current;
                  return {
                    ...fresh,
                    meeting: {
                      ...fresh.meeting,
                      ...pending,
                    },
                    segments: mergedSegs,
                  };
                });
              })
              .catch(() => {});
          })
        ),

        bind(() =>
          api.onModelDownloadProgress((p: ModelDownloadProgress) => {
            setDownloadProgress((prev) => ({ ...prev, [p.modelId]: p }));
            if (p.done) {
              api.listWhisperModels().then(setModels).catch(() => {});
              api.getSystemDiagnostics().then(setDiagnostics).catch(() => {});
              showToastRef.current(MESSAGES[localeRef.current].toastModelReady);
            }
          })
        ),

        bind(() =>
          api.onCalendarEventsUpdated((events) => {
            const now = Math.floor(Date.now() / 1000);
            setUpcomingEvents(
              events.filter((e) => !e.isAllDay && e.endEpoch > now)
            );
            api.getCalendarStatus().then(setCalendarStatus).catch(() => {});
          })
        ),

        bind(() =>
          api.onCalendarMeetingStarted(
            async ({ meetingId, recordingStatus: rec }) => {
              setRecordingStatus(rec);
              setDrawerOpen(true);
              try {
                const loaded = await api.getMeetingDetail(meetingId);
                setDetail(loaded);
                setSelectedMeetingId(meetingId);
                setViewMode("raw");
                await refreshMeetingsListRef.current();
                showToastRef.current(
                  MESSAGES[localeRef.current].toastCalendarStarted(
                    loaded.meeting.title
                  )
                );
              } catch {
                // Ignore transient load error
              }
            }
          )
        ),

        bind(() =>
          api.onTrayNewNote(() => {
            void handleCreateMeetingRef.current();
          })
        ),

        bind(() =>
          api.onTrayToggleRecord(async () => {
            const st = await api.getRecordingStatus();
            if (st.isRecording) {
              await handleStopRecordingRef.current();
            } else if (selectedIdRef.current) {
              const started = await api.startRecording(
                selectedIdRef.current,
                0
              );
              setRecordingStatus(started);
              setDrawerOpen(true);
              await refreshMeetingsListRef.current();
            } else {
              const created = await handleCreateMeetingRef.current();
              if (created) {
                const started = await api.startRecording(created.meeting.id, 0);
                setRecordingStatus(started);
                setDrawerOpen(true);
                await refreshMeetingsListRef.current();
              }
            }
          })
        ),

        bind(() =>
          api.onTrayCheckUpdates(() => {
            setSettingsInitialTab("general");
            setSettingsOpen(true);
            void handleCheckForUpdatesRef.current(false);
          })
        ),

        bind(() =>
          api.onRecordingStatusChanged((st) => {
            setRecordingStatus(st);
          })
        ),

        bind(() =>
          api.onRecordingWarning((msg) => {
            setRecordingStatus((prev) =>
              prev.isRecording ? { ...prev, warning: msg } : prev
            );
            const localized = formatRecordingWarning(
              msg,
              MESSAGES[localeRef.current]
            );
            if (localized) {
              showToastRef.current(localized);
            }
          })
        ),

        bind(() =>
          api.onRecordingStopping(() => {
            setIsStoppingRecording(true);
          })
        ),

        bind(() =>
          api.onVoiceprintProgress((p) => {
            setVoiceprintProgress(p.done ? null : p);
          })
        ),
      ]);
    })();

    return () => {
      disposed = true;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && deleteConfirmMeeting && !isDeletingMeeting) {
        e.preventDefault();
        setDeleteConfirmMeeting(null);
        return;
      }
      if (!(e.metaKey || e.ctrlKey)) return;
      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        handleCreateMeeting();
      } else if (e.key === "\\") {
        e.preventDefault();
        setDrawerOpen((v) => !v);
      } else if (e.key === ",") {
        e.preventDefault();
        openSettings("general");
      } else if (e.shiftKey && e.key.toLowerCase() === "m") {
        if (recordingStatus.isRecording) {
          e.preventDefault();
          void handleToggleMicMute();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const handleCreateMeeting = async (
    title?: string,
    platform?: string
  ): Promise<MeetingDetail | null> => {
    try {
      const folder = activeFolder === "Todas" ? "General" : activeFolder;
      const created = await api.createMeeting(
        title ?? t.newMeetingDefaultTitle,
        platform,
        folder
      );
      setDetail(created);
      setSelectedMeetingId(created.meeting.id);
      await refreshMeetingsList();
      return created;
    } catch (err) {
      showToast(t.toastCreateError(String(err)));
      return null;
    }
  };

  const handleRecordDetectedCall = async (app: ActiveCallApp) => {
    const nowLabel = new Intl.DateTimeFormat(
      locale === "en" ? "en-US" : "es-ES",
      {
        hour: "2-digit",
        minute: "2-digit",
      }
    ).format(new Date());
    const created = await handleCreateMeeting(
      t.detectedCallTitle(app.displayName, nowLabel),
      app.platform
    );
    if (!created) return;
    try {
      const st = await api.startRecording(created.meeting.id, 0);
      setRecordingStatus(st);
      setDrawerOpen(true);
      const warn = formatRecordingWarning(st.warning, MESSAGES[localeRef.current]);
      if (warn) showToast(warn);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleUpdateField = (patch: {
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
  }) => {
    if (!detail) return;
    const meetingId = detail.meeting.id;

    setDetail((prev) =>
      prev
        ? {
            ...prev,
            meeting: {
              ...prev.meeting,
              ...patch,
              updatedAt: new Date().toISOString(),
            },
          }
        : prev
    );

    pendingPatchRef.current = { ...pendingPatchRef.current, ...patch };
    setSaveState("saving");

    if (saveTimerRef.current) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }

    const flush = async () => {
      const payload = { id: meetingId, ...pendingPatchRef.current };
      pendingPatchRef.current = {};
      try {
        await api.updateMeeting(payload);
        setSaveState("saved");
        refreshMeetingsList();
      } catch (err) {
        showToast(MESSAGES[localeRef.current].toastSaveError(String(err)));
      }
    };

    if (
      patch.language !== undefined ||
      patch.platform !== undefined ||
      patch.projectTargetId !== undefined
    ) {
      void flush();
    } else {
      saveTimerRef.current = window.setTimeout(() => {
        saveTimerRef.current = null;
        void flush();
      }, 350);
    }
  };

  const handleRequestDeleteMeeting = () => {
    if (!detail) return;
    setDeleteConfirmMeeting({
      id: detail.meeting.id,
      title: detail.meeting.title.trim() || t.untitled,
    });
  };

  const handleConfirmDeleteMeeting = async () => {
    if (!deleteConfirmMeeting || isDeletingMeeting) return;
    const idToDelete = deleteConfirmMeeting.id;
    setIsDeletingMeeting(true);
    try {
      await api.deleteMeeting(idToDelete);
      setDeleteConfirmMeeting(null);
      const list = await refreshMeetingsList();
      if (list.length > 0) {
        await loadMeeting(list[0].id);
      } else {
        setDetail(null);
        setSelectedMeetingId(null);
      }
    } catch (err) {
      showToast(t.toastDeleteError(String(err)));
    } finally {
      setIsDeletingMeeting(false);
    }
  };

  const handleStartRecording = async () => {
    if (!detail) return;
    try {
      if (Object.keys(pendingPatchRef.current).length > 0) {
        if (saveTimerRef.current) {
          window.clearTimeout(saveTimerRef.current);
          saveTimerRef.current = null;
        }
        const payload = { id: detail.meeting.id, ...pendingPatchRef.current };
        pendingPatchRef.current = {};
        await api.updateMeeting(payload);
        setSaveState("saved");
      }

      const st = await api.startRecording(detail.meeting.id, 0);
      setRecordingStatus(st);
      setDrawerOpen(true);
      const warn = formatRecordingWarning(st.warning, MESSAGES[localeRef.current]);
      if (warn) showToast(warn);
      refreshMeetingsList();
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleTogglePause = async () => {
    try {
      const st = await api.togglePauseRecording();
      setRecordingStatus(st);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleToggleMicMute = async () => {
    try {
      const st = await api.toggleMicMute();
      setRecordingStatus(st);
      showToast(st.micMuted ? t.toastMicMuted : t.toastMicUnmuted);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleEnrollVoiceprint = async () => {
    const summary = await api.enrollUserVoiceprint();
    setVoiceProfile(summary);
    showToast(t.toastVoiceprintSaved);
  };

  const handleClearVoiceprint = async () => {
    const summary = await api.clearUserVoiceProfile();
    setVoiceProfile(summary);
    showToast(t.toastVoiceprintCleared);
  };

  const handleStopRecording = async () => {
    const stoppedMeetingId =
      recordingStatusRef.current.meetingId ?? selectedIdRef.current;
    setIsStoppingRecording(true);
    try {
      const st = await api.stopRecording();
      setRecordingStatus(st);
      setAudioLevels(null);
      if (stoppedMeetingId) {
        const refreshed = await api.getMeetingDetail(stoppedMeetingId);
        if (selectedIdRef.current === stoppedMeetingId) {
          setDetail(refreshed);
          if (refreshed.segments.length > 0) {
            setShowPostRecordingBanner(true);
          }
        }
        if (
          settingsRef.current.autoCleanupTranscript &&
          refreshed.segments.length > 0
        ) {
          void handleCleanupTranscript(refreshed.meeting.id);
        }
      }
      await refreshMeetingsListRef.current();
    } catch (err) {
      showToast(String(err));
    } finally {
      setIsStoppingRecording(false);
    }
  };
  handleCreateMeetingRef.current = handleCreateMeeting;
  handleStopRecordingRef.current = handleStopRecording;

  const handleEnhanceNotes = async (templateId: string) => {
    if (!detail) return;
    setIsEnhancing(true);
    try {
      const updated = await api.enhanceNotes(detail.meeting.id, templateId);
      setDetail((prev) => (prev ? { ...prev, meeting: updated } : prev));
      await refreshMeetingsList();
    } catch (err) {
      showToast(String(err));
    } finally {
      setIsEnhancing(false);
    }
  };

  const handleImportAudio = async () => {
    if (!detail) return;
    setIsImportingAudio(true);
    try {
      const updated = await api.pickAndImportAudio(detail.meeting.id);
      if (updated) {
        setDetail(updated);
        if (updated.segments.length > 0) {
          setShowPostRecordingBanner(true);
        }
        await refreshMeetingsList();
        showToast(
          t.toastImportDone(updated.segments.length, updated.speakers.length)
        );
      }
    } catch (err) {
      showToast(String(err));
    } finally {
      setIsImportingAudio(false);
    }
  };

  const handleRenameSpeaker = async (
    speakerId: string,
    newLabel: string,
    newColor?: string
  ) => {
    await api.renameSpeaker(speakerId, newLabel, newColor);
    if (selectedMeetingId) {
      await loadMeeting(selectedMeetingId);
    }
  };

  const handleMergeSpeakers = async (sourceId: string, targetId: string) => {
    await api.mergeSpeakers(sourceId, targetId);
    if (selectedMeetingId) {
      await loadMeeting(selectedMeetingId);
      await refreshMeetingsList();
    }
  };

  const handleReassignSegment = async (
    segmentId: string,
    newSpeakerId: string
  ) => {
    await api.reassignSegmentSpeaker(segmentId, newSpeakerId);
    if (selectedMeetingId) {
      await loadMeeting(selectedMeetingId);
    }
  };

  const handleUpdateSegmentText = async (
    segmentId: string,
    newText: string
  ) => {
    await api.updateSegmentText(segmentId, newText);
    if (selectedMeetingId) {
      await loadMeeting(selectedMeetingId);
    }
  };

  const handleDeleteSegment = async (segmentId: string) => {
    try {
      await api.deleteTranscriptSegment(segmentId);
      if (selectedMeetingId) {
        const refreshed = await api.getMeetingDetail(selectedMeetingId);
        setDetail(refreshed);
        await refreshMeetingsList();
      }
      showToast(t.toastSegmentDeleted);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleCleanupTranscript = async (meetingIdOverride?: string) => {
    const targetId = meetingIdOverride ?? detail?.meeting.id;
    if (!targetId) return;
    setIsCleaningTranscript(true);
    try {
      const res = await api.cleanupTranscript(targetId, activeAiEngine);
      if (selectedIdRef.current === targetId) {
        setDetail(res.detail);
        setCanUndoCleanup(res.canUndo);
        if (res.canUndo) {
          const origs = await api.getOriginalTranscript(targetId);
          setOriginalSegments(origs);
        }
      }
      await refreshMeetingsList();
      const engineName =
        aiCliProviders.find((c) => c.id === res.engineUsed)?.name ??
        (res.engineUsed === "local_builtin"
          ? t.aiLocalBuiltin
          : res.engineUsed);
      showToast(
        t.toastTranscriptCleaned(res.editedCount, res.deletedCount, engineName)
      );
    } catch (err) {
      showToast(String(err));
    } finally {
      setIsCleaningTranscript(false);
    }
  };

  const handleUndoTranscriptCleanup = async () => {
    if (!detail) return;
    try {
      const restored = await api.undoTranscriptCleanup(detail.meeting.id);
      setDetail(restored);
      setCanUndoCleanup(false);
      setOriginalSegments([]);
      await refreshMeetingsList();
      showToast(t.toastTranscriptUndone);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleRestoreOriginalSegment = async (segmentId: string) => {
    if (!detail) return;
    try {
      const updated = await api.restoreOriginalSegment(
        detail.meeting.id,
        segmentId
      );
      setDetail(updated);
      await refreshMeetingsList();
      showToast(t.toastSegmentRestored);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleCiteSegment = (seg: TranscriptSegment) => {
    if (!detail) return;
    const quoteLine = `- ${seg.speakerLabel}: "${seg.text}"`;
    const nextNotes = detail.meeting.rawNotes.trim()
      ? `${detail.meeting.rawNotes.trimEnd()}\n${quoteLine}`
      : quoteLine;
    handleUpdateField({ rawNotes: nextNotes });
    showToast(t.toastCited(seg.speakerLabel));
  };

  // =========================================================================
  // Action Items & Ticket Creation Handlers
  // =========================================================================

  const handleExtractActions = async (
    engineOverride?: string,
    languageOverride?: string,
    contextOverride?: string
  ) => {
    if (!detail) return;
    setIsExtractingActions(true);
    try {
      const resp = await api.extractActionItems(
        detail.meeting.id,
        engineOverride,
        languageOverride,
        contextOverride
      );
      setDetail((prev) =>
        prev ? { ...prev, actionItems: resp.actionItems } : prev
      );
      const engineName =
        aiCliProviders.find((c) => c.id === resp.engineUsed)?.name ??
        (resp.engineUsed === "claude_cli"
          ? t.aiClaudeCli
          : resp.engineUsed === "codex_cli"
          ? t.aiCodexCli
          : resp.engineUsed === "agy_cli"
          ? t.aiAgyCli
          : resp.engineUsed === "opencode_cli"
          ? t.aiOpencodeCli
          : resp.engineUsed === "gemini_cli"
          ? t.aiGeminiCli
          : resp.engineUsed === "ollama"
          ? t.aiOllama
          : resp.engineUsed === "openai_compatible"
          ? t.aiOpenaiCompatible
          : t.aiLocalBuiltin);
      if (resp.fallbackNotice) {
        showToast(
          `${t.toastExtractedWithEngine(resp.addedCount, engineName)} (${resp.fallbackNotice})`
        );
      } else {
        showToast(t.toastExtractedWithEngine(resp.addedCount, engineName));
      }
    } catch (err) {
      showToast(String(err));
    } finally {
      setIsExtractingActions(false);
    }
  };

  const handleSplitActionItem = async (id: string) => {
    try {
      const updated = await api.splitActionItem(id);
      setDetail((prev) =>
        prev ? { ...prev, actionItems: updated } : prev
      );
      showToast(t.toastActionSplit);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleMergeActionItems = async (ids: string[]) => {
    try {
      const updated = await api.mergeActionItems(ids);
      setDetail((prev) =>
        prev ? { ...prev, actionItems: updated } : prev
      );
      showToast(t.toastActionsMerged);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleJumpToSegment = (segmentId: string) => {
    setDrawerOpen(true);
    setHighlightedSegmentId(segmentId);
    window.setTimeout(() => {
      setHighlightedSegmentId((curr) => (curr === segmentId ? null : curr));
    }, 3200);
  };

  const handleChangeAiEngine = async (engine: string) => {
    setActiveAiEngine(engine);
    const next = { ...settings, llmProvider: engine };
    setSettings(next);
    const saved = await api.saveSettings(next);
    setSettings(saved);
  };

  const handleAddManualAction = async () => {
    if (!detail) return;
    try {
      const created = await api.createActionItem({
        meetingId: detail.meeting.id,
        title:
          locale === "en" ? "New action item" : "Nuevo action item",
        description:
          locale === "en"
            ? `Created from **${detail.meeting.title}**.`
            : `Creado desde **${detail.meeting.title}**.`,
        priority: "medium",
      });
      setDetail((prev) =>
        prev
          ? { ...prev, actionItems: [...prev.actionItems, created] }
          : prev
      );
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleCreateActionFromSegment = async (seg: TranscriptSegment) => {
    if (!detail) return;
    try {
      const ts = formatTimestampMs(seg.startMs);
      const created = await api.createActionItem({
        meetingId: detail.meeting.id,
        title: seg.text.length > 90 ? `${seg.text.slice(0, 87)}...` : seg.text,
        description:
          locale === "en"
            ? `From **${detail.meeting.title}** ([${ts}] ${seg.speakerLabel}):\n\n> "${seg.text}"`
            : `Desde **${detail.meeting.title}** ([${ts}] ${seg.speakerLabel}):\n\n> "${seg.text}"`,
        assignee: seg.speakerLabel,
        priority: "medium",
        sourceSegmentId: seg.id,
        sourceQuote: `[${ts}] ${seg.speakerLabel}: ${seg.text}`,
      });
      setDetail((prev) =>
        prev
          ? { ...prev, actionItems: [...prev.actionItems, created] }
          : prev
      );
      setViewMode("actions");
      showToast(t.toastActionAdded);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleUpdateActionItem = async (payload: UpdateActionItemPayload) => {
    try {
      const updated = await api.updateActionItem(payload);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              actionItems: prev.actionItems.map((a) =>
                a.id === updated.id ? updated : a
              ),
            }
          : prev
      );
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleDeleteActionItem = async (id: string) => {
    try {
      await api.deleteActionItem(id);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              actionItems: prev.actionItems.filter((a) => a.id !== id),
            }
          : prev
      );
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleBulkUpdateActionItems = async (
    payload: BulkUpdateActionItemsPayload
  ) => {
    try {
      const updated = await api.bulkUpdateActionItems(payload);
      setDetail((prev) =>
        prev ? { ...prev, actionItems: updated } : prev
      );
      showToast(t.toastBulkUpdated(payload.ids.length));
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleBulkDeleteActionItems = async (ids: string[]) => {
    if (!detail) return;
    try {
      const remaining = await api.bulkDeleteActionItems(detail.meeting.id, ids);
      setDetail((prev) =>
        prev ? { ...prev, actionItems: remaining } : prev
      );
      showToast(t.toastBulkDeleted(ids.length));
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleCreateTickets = async (requests: CreateTicketRequest[]) => {
    const createdItems: ActionItem[] = [];
    for (const req of requests) {
      const updated = await api.createTicketFromActionItem(req);
      createdItems.push(updated);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              actionItems: prev.actionItems.map((a) =>
                a.id === updated.id ? updated : a
              ),
            }
          : prev
      );
    }
    if (createdItems.length === 1 && createdItems[0].ticketExternalId) {
      showToast(t.toastTicketCreated(createdItems[0].ticketExternalId));
    } else if (createdItems.length > 1) {
      showToast(t.toastBatchCreated(createdItems.length));
    }
  };

  const handleBindMeetingProject = (binding: {
    projectProvider: string;
    projectTargetId: string;
    projectTargetName: string;
  }) => {
    handleUpdateField(binding);
    if (binding.projectTargetId) {
      showToast(
        t.linkProjectLinkedToast(
          binding.projectTargetName || binding.projectTargetId
        )
      );
    } else {
      showToast(t.linkProjectUnlinkedToast);
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await api.saveSettings(next);
    setSettings(saved);
    setActiveAiEngine(saved.llmProvider);
    const [diag, calStatus, calEvents, cliList] = await Promise.all([
      api.getSystemDiagnostics(),
      api.getCalendarStatus(),
      api.listUpcomingCalendarEvents(true),
      api.listAiCliProviders(saved),
    ]);
    setDiagnostics(diag);
    setCalendarStatus(calStatus);
    setUpcomingEvents(calEvents);
    setAiCliProviders(cliList);
  };

  const handleRefreshAiCliProviders = async (draftSettings?: AppSettings) => {
    const list = await api.listAiCliProviders(draftSettings);
    setAiCliProviders(list);
  };

  const handleRequestCalendarPermission = async () => {
    try {
      const status = await api.requestCalendarPermission();
      setCalendarStatus(status);
      const evs = await api.listUpcomingCalendarEvents(true);
      setUpcomingEvents(evs);
      if (status.permission === "authorized") {
        showToast(MESSAGES[localeRef.current].toastCalendarConnected);
      } else if (
        status.permission === "denied" ||
        status.permission === "restricted"
      ) {
        showToast(MESSAGES[localeRef.current].toastCalendarDenied);
        void api.openCalendarPrivacySettings();
      } else {
        openSettings("calendar");
      }
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleSyncCalendarNow = async () => {
    const evs = await api.listUpcomingCalendarEvents(true);
    setUpcomingEvents(evs);
    const status = await api.getCalendarStatus();
    setCalendarStatus(status);
  };

  const handleRecordCalendarEvent = async (ev: CalendarEvent) => {
    try {
      const meetingId = await api.acceptMeetingPrompt(ev);
      const [loaded, rec] = await Promise.all([
        api.getMeetingDetail(meetingId),
        api.getRecordingStatus(),
      ]);
      setDetail(loaded);
      setSelectedMeetingId(meetingId);
      setRecordingStatus(rec);
      setDrawerOpen(true);
      setViewMode("raw");
      await refreshMeetingsList();
      showToast(t.toastCalendarStarted(ev.title));
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleTriggerTestPrompt = async () => {
    try {
      await api.triggerTestMeetingPrompt();
      showToast(t.toastCalendarTestShown);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleSaveProviderConfigs = async (configs: ProviderConfig[]) => {
    const savedList: ProviderConfig[] = [];
    for (const cfg of configs) {
      const saved = await api.saveProviderConfig(cfg);
      savedList.push(saved);
    }
    setProviderConfigs(savedList);
  };

  const handleChangeUiLanguage = async (lang: UiLocale) => {
    const next = { ...settings, uiLanguage: lang };
    setSettings(next);
    const saved = await api.saveSettings(next);
    setSettings(saved);
  };

  const handleChangeTheme = async (theme: "light" | "dark") => {
    const next = { ...settings, theme };
    setSettings(next);
    const saved = await api.saveSettings(next);
    setSettings(saved);
  };

  const handleToggleTheme = async () => {
    await handleChangeTheme(settings.theme === "dark" ? "light" : "dark");
  };

  const handleDownloadModel = async (modelId: string) => {
    setDownloadProgress((prev) => ({
      ...prev,
      [modelId]: {
        modelId,
        downloadedBytes: 0,
        totalBytes: 1,
        percent: 1,
        done: false,
        error: null,
      },
    }));
    try {
      await api.downloadModel(modelId);
      const updated = await api.listWhisperModels();
      setModels(updated);
      const diag = await api.getSystemDiagnostics();
      setDiagnostics(diag);
    } catch (err) {
      setDownloadProgress((prev) => ({
        ...prev,
        [modelId]: {
          modelId,
          downloadedBytes: 0,
          totalBytes: 1,
          percent: 0,
          done: false,
          error: String(err),
        },
      }));
      showToast(t.toastModelError(String(err)));
    }
  };

  const whisperReady =
    diagnostics?.whisperReady ?? models.some((m) => m.downloaded);

  return (
    <I18nProvider locale={locale}>
      <div className="relative flex h-full w-full overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
        {/* Desktop Left Sidebar */}
        <div className="hidden h-full w-[248px] shrink-0 lg:block">
          <Sidebar
            meetings={meetings}
            folders={folders}
            selectedMeetingId={selectedMeetingId}
            activeFolder={activeFolder}
            searchQuery={searchQuery}
            recordingMeetingId={
              recordingStatus.isRecording ? recordingStatus.meetingId : null
            }
            activeCallApps={activeCallApps}
            upcomingEvents={upcomingEvents}
            calendarStatus={calendarStatus}
            whisperReady={whisperReady}
            theme={settings.theme}
            searchInputRef={searchInputRef}
            onSelectMeeting={loadMeeting}
            onCreateMeeting={() => handleCreateMeeting()}
            onRecordDetectedCall={handleRecordDetectedCall}
            onRecordCalendarEvent={(ev) => void handleRecordCalendarEvent(ev)}
            onConnectCalendar={() => void handleRequestCalendarPermission()}
            onChangeFolder={setActiveFolder}
            onChangeSearch={setSearchQuery}
            onOpenSettings={() => openSettings("general")}
            onToggleTheme={handleToggleTheme}
          />
        </div>

        {/* Mobile Sidebar Overlay */}
        {mobileSidebarOpen && (
          <div
            className="fixed inset-0 z-40 flex bg-black/35 lg:hidden"
            onClick={(e) => {
              if (e.target === e.currentTarget) setMobileSidebarOpen(false);
            }}
          >
            <div className="h-full w-[280px] max-w-[85vw]">
              <Sidebar
                meetings={meetings}
                folders={folders}
                selectedMeetingId={selectedMeetingId}
                activeFolder={activeFolder}
                searchQuery={searchQuery}
                recordingMeetingId={
                  recordingStatus.isRecording ? recordingStatus.meetingId : null
                }
                activeCallApps={activeCallApps}
                upcomingEvents={upcomingEvents}
                calendarStatus={calendarStatus}
                whisperReady={whisperReady}
                theme={settings.theme}
                searchInputRef={searchInputRef}
                onSelectMeeting={loadMeeting}
                onCreateMeeting={() => handleCreateMeeting()}
                onRecordDetectedCall={handleRecordDetectedCall}
                onRecordCalendarEvent={(ev) => {
                  setMobileSidebarOpen(false);
                  void handleRecordCalendarEvent(ev);
                }}
                onConnectCalendar={() => void handleRequestCalendarPermission()}
                onChangeFolder={setActiveFolder}
                onChangeSearch={setSearchQuery}
                onOpenSettings={() => {
                  setMobileSidebarOpen(false);
                  openSettings("general");
                }}
                onToggleTheme={handleToggleTheme}
                onCloseMobile={() => setMobileSidebarOpen(false)}
              />
            </div>
          </div>
        )}

        {/* Center Note & Action Items Canvas */}
        <NoteWorkspace
          detail={detail}
          viewMode={viewMode}
          onChangeViewMode={setViewMode}
          templates={templates}
          defaultLanguage={settings.language}
          defaultActionContext={settings.actionExtractionContext}
          activeAiEngine={activeAiEngine}
          diagnostics={diagnostics}
          aiCliProviders={aiCliProviders}
          recordingStatus={recordingStatus}
          audioLevels={audioLevels}
          isStoppingRecording={isStoppingRecording}
          isEnhancing={isEnhancing}
          isCleaningTranscript={isCleaningTranscript}
          canUndoCleanup={canUndoCleanup}
          isExtractingActions={isExtractingActions}
          showPostRecordingBanner={showPostRecordingBanner}
          saveState={saveState}
          drawerOpen={drawerOpen}
          onDismissPostRecordingBanner={() => setShowPostRecordingBanner(false)}
          onCleanupTranscript={() => handleCleanupTranscript()}
          onUndoTranscriptCleanup={handleUndoTranscriptCleanup}
          onChangeAiEngine={(eng) => void handleChangeAiEngine(eng)}
          onUpdateField={handleUpdateField}
          onOpenProjectPicker={() => setProjectPickerOpen(true)}
          onDeleteMeeting={handleRequestDeleteMeeting}
          onStartRecording={handleStartRecording}
          onTogglePause={handleTogglePause}
          onToggleMicMute={() => void handleToggleMicMute()}
          onStopRecording={handleStopRecording}
          onEnhanceNotes={handleEnhanceNotes}
          onExtractActions={handleExtractActions}
          onAddManualAction={handleAddManualAction}
          onUpdateActionItem={handleUpdateActionItem}
          onBulkUpdateActionItems={handleBulkUpdateActionItems}
          onBulkDeleteActionItems={handleBulkDeleteActionItems}
          onSplitActionItem={handleSplitActionItem}
          onMergeActionItems={handleMergeActionItems}
          onDeleteActionItem={handleDeleteActionItem}
          onOpenTicketModal={setTicketModalItems}
          onOpenTicketUrl={(url) => void api.openExternalUrl(url)}
          onJumpToSegment={handleJumpToSegment}
          onExportMarkdown={() =>
            detail
              ? api.exportMeetingMarkdown(detail.meeting.id)
              : Promise.resolve("")
          }
          onToggleDrawer={() => setDrawerOpen((v) => !v)}
          onOpenMobileSidebar={() => setMobileSidebarOpen(true)}
          onOpenSettings={() => openSettings("whisper")}
          onCreateMeeting={() => handleCreateMeeting()}
        />

        {/* Right Collapsible Transcript, Speakers & Ask Drawer */}
        {drawerOpen && detail && (
          <div className="fixed inset-y-0 right-0 z-30 w-[340px] max-w-[94vw] shadow-xl md:static md:z-auto md:w-[308px] lg:w-[324px] xl:w-[356px] md:shrink-0 md:shadow-none">
            <TranscriptDrawer
              detail={detail}
              isRecordingThis={
                recordingStatus.isRecording &&
                recordingStatus.meetingId === detail.meeting.id
              }
              isImportingAudio={isImportingAudio}
              isCleaningTranscript={isCleaningTranscript}
              canUndoCleanup={canUndoCleanup}
              originalSegments={originalSegments}
              highlightedSegmentId={highlightedSegmentId}
              onClose={() => setDrawerOpen(false)}
              onRenameSpeaker={handleRenameSpeaker}
              onMergeSpeakers={handleMergeSpeakers}
              onReassignSegment={handleReassignSegment}
              onUpdateSegmentText={handleUpdateSegmentText}
              onDeleteSegment={handleDeleteSegment}
              onCiteSegment={handleCiteSegment}
              onCreateActionFromSegment={handleCreateActionFromSegment}
              onImportAudio={handleImportAudio}
              onCleanupTranscript={() => handleCleanupTranscript()}
              onUndoTranscriptCleanup={handleUndoTranscriptCleanup}
              onRestoreOriginalSegment={handleRestoreOriginalSegment}
              onAskQuestion={(q, history) =>
                api.askMeeting(detail.meeting.id, q, history)
              }
            />
          </div>
        )}

        {/* Per-Conversation Repository / Project Picker */}
        <ProjectPickerModal
          open={projectPickerOpen}
          meeting={detail?.meeting ?? null}
          providers={providers}
          providerConfigs={providerConfigs}
          onClose={() => setProjectPickerOpen(false)}
          onSelectProject={handleBindMeetingProject}
          onOpenIntegrations={() => openSettings("integrations")}
        />

        {/* Review & Create Ticket Modal (GitHub, Linear, and future providers) */}
        <TicketCreateModal
          items={ticketModalItems}
          meeting={detail?.meeting ?? null}
          providers={providers}
          providerConfigs={providerConfigs}
          onClose={() => setTicketModalItems([])}
          onOpenIntegrations={() => openSettings("integrations")}
          onBindMeetingProject={handleBindMeetingProject}
          onCreateTickets={handleCreateTickets}
        />

        {/* Settings Modal */}
        <SettingsModal
          open={settingsOpen}
          initialTab={settingsInitialTab}
          settings={settings}
          audioDevices={audioDevices}
          models={models}
          downloadProgress={downloadProgress}
          diagnostics={diagnostics}
          calendarStatus={calendarStatus}
          aiCliProviders={aiCliProviders}
          voiceProfile={voiceProfile}
          voiceprintProgress={voiceprintProgress}
          providers={providers}
          providerConfigs={providerConfigs}
          appVersion={appVersion}
          updateState={updateState}
          updateInfo={updateInfo}
          updateProgressPct={updateProgressPct}
          updateError={updateError}
          onCheckForUpdates={() => handleCheckForUpdates(false)}
          onInstallUpdate={handleInstallUpdate}
          onClose={() => setSettingsOpen(false)}
          onSaveSettings={handleSaveSettings}
          onSaveProviderConfigs={handleSaveProviderConfigs}
          onChangeUiLanguage={handleChangeUiLanguage}
          onChangeTheme={handleChangeTheme}
          onDownloadModel={handleDownloadModel}
          onRequestCalendarPermission={handleRequestCalendarPermission}
          onSyncCalendarNow={handleSyncCalendarNow}
          onTriggerTestPrompt={handleTriggerTestPrompt}
          onRefreshAiCliProviders={handleRefreshAiCliProviders}
          onEnrollVoiceprint={handleEnrollVoiceprint}
          onClearVoiceprint={handleClearVoiceprint}
        />

        {/* Subtle Auto-Update Notification Pill */}
        {!updateBannerDismissed &&
          updateInfo &&
          (updateState === "available" ||
            updateState === "downloading" ||
            updateState === "installing") && (
            <div className="fixed bottom-4 left-4 z-40 flex max-w-[300px] items-center gap-2.5 rounded-xl border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-lg">
              <div className="min-w-0 flex-1">
                <div className="truncate text-scale-sm font-semibold text-[var(--text-primary)]">
                  {t.updatesAvailable(updateInfo.version)}
                </div>
                {updateState === "downloading" ||
                updateState === "installing" ? (
                  <div className="mt-1 space-y-1">
                    <div className="h-1 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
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
                    <div className="text-scale-sm text-[var(--text-secondary)]">
                      {updateState === "installing"
                        ? t.updatesInstalling
                        : t.updatesDownloading(updateProgressPct)}
                    </div>
                  </div>
                ) : (
                  <div className="mt-1.5 flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void handleInstallUpdate()}
                      className="cn-transition inline-flex items-center gap-1 rounded-md bg-[var(--accent)] px-2.5 py-1 text-scale-sm font-medium text-[var(--accent-ink)] hover:opacity-90 cursor-pointer"
                    >
                      <Download className="h-3 w-3" />
                      <span>{t.updatesInstallBtn}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => setUpdateBannerDismissed(true)}
                      className="cn-transition rounded-md px-1.5 py-1 text-scale-sm text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
                    >
                      {t.updatesDismiss}
                    </button>
                  </div>
                )}
              </div>

              {updateState === "downloading" ||
              updateState === "installing" ? (
                <Loader2 className="h-4 w-4 shrink-0 animate-spin text-[var(--accent)]" />
              ) : (
                <button
                  type="button"
                  onClick={() => setUpdateBannerDismissed(true)}
                  aria-label={t.updatesDismiss}
                  className="cn-transition self-start rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          )}

        {/* Delete Meeting Confirmation Dialog */}
        {deleteConfirmMeeting && (
          <div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="delete-meeting-dialog-title"
            className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[2px]"
            onClick={(e) => {
              if (e.target === e.currentTarget && !isDeletingMeeting) {
                setDeleteConfirmMeeting(null);
              }
            }}
          >
            <div className="w-full max-w-[420px] overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--bg-surface)] p-5 shadow-2xl">
              <div className="flex items-start gap-3">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[var(--recording-soft)] text-[var(--recording)]">
                  <Trash2 className="h-4 w-4" />
                </div>
                <div className="min-w-0 flex-1">
                  <h2
                    id="delete-meeting-dialog-title"
                    className="text-scale-heading font-semibold text-[var(--text-primary)]"
                  >
                    {t.deleteMeetingConfirmTitle}
                  </h2>
                  <p className="mt-1.5 text-scale-sm leading-relaxed text-[var(--text-secondary)]">
                    {t.deleteMeetingConfirmBody(deleteConfirmMeeting.title)}
                  </p>
                </div>
              </div>

              <div className="mt-5 flex items-center justify-end gap-2">
                <button
                  type="button"
                  disabled={isDeletingMeeting}
                  onClick={() => setDeleteConfirmMeeting(null)}
                  className="cn-transition rounded-lg border border-[var(--border)] bg-[var(--bg-canvas)] px-3.5 py-2 text-scale-sm font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] disabled:opacity-50 cursor-pointer"
                >
                  {t.cancel}
                </button>
                <button
                  type="button"
                  disabled={isDeletingMeeting}
                  onClick={() => void handleConfirmDeleteMeeting()}
                  className="cn-transition inline-flex items-center gap-1.5 rounded-lg bg-[var(--recording)] px-3.5 py-2 text-scale-sm font-medium text-white hover:opacity-90 disabled:opacity-60 cursor-pointer"
                >
                  {isDeletingMeeting && (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  )}
                  <span>
                    {isDeletingMeeting
                      ? t.deletingMeeting
                      : t.deleteMeetingConfirmBtn}
                  </span>
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Toast Notification */}
        {toast && (
          <div className="fixed right-5 top-14 z-50 max-w-sm rounded-xl border border-[var(--border)] bg-[var(--bg-surface)] px-4 py-2.5 text-scale-sm text-[var(--text-primary)] shadow-lg">
            {toast}
          </div>
        )}
      </div>
    </I18nProvider>
  );
}

export default App;
