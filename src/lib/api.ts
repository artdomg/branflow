import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ActionItem,
  ActiveCallApp,
  AppSettings,
  AudioDeviceInfo,
  AudioLevelsEvent,
  ChatMessage,
  CreateActionItemPayload,
  CreateTicketRequest,
  Meeting,
  MeetingDetail,
  MeetingSummary,
  ModelDownloadProgress,
  NoteTemplate,
  ProviderConfig,
  ProviderConnectionInfo,
  ProviderMetadata,
  ProviderTarget,
  RecordingStatus,
  SystemDiagnostics,
  TranscriptSegment,
  UpdateActionItemPayload,
  UpdateMeetingPayload,
  WhisperModelInfo,
} from "../types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

// =========================================================================
// Browser Preview Fallback (only active when opened in plain web browser;
// inside the Tauri desktop app, 100% real Rust + SQLite + CoreAudio runs!)
// =========================================================================

const MOCK_TEMPLATES: NoteTemplate[] = [
  {
    id: "executive_summary",
    name: "Resumen ejecutivo",
    description:
      "Sintetiza tus notas y la transcripcion en contexto, decisiones y tareas.",
    promptInstructions: "",
    sections: [
      "Resumen",
      "Puntos clave",
      "Decisiones tomadas",
      "Acciones y responsables",
    ],
    isBuiltin: true,
  },
  {
    id: "one_on_one",
    name: "Reunion 1:1",
    description: "Seguimiento semanal, feedback, bloqueadores y compromisos.",
    promptInstructions: "",
    sections: [
      "Temas principales",
      "Avances y logros",
      "Bloqueadores y feedback",
      "Compromisos para la proxima sesion",
    ],
    isBuiltin: true,
  },
  {
    id: "discovery_sales",
    name: "Descubrimiento y ventas",
    description: "Necesidades del cliente, objeciones y siguientes pasos.",
    promptInstructions: "",
    sections: [
      "Perfil y contexto",
      "Necesidades y dolores",
      "Requisitos y objeciones",
      "Siguientes pasos",
    ],
    isBuiltin: true,
  },
  {
    id: "daily_standup",
    name: "Daily / Standup",
    description: "Avances por participante, plan del dia y bloqueos.",
    promptInstructions: "",
    sections: [
      "Actualizaciones por participante",
      "Bloqueadores detectados",
      "Acuerdos del equipo",
    ],
    isBuiltin: true,
  },
  {
    id: "product_tech",
    name: "Diseno tecnico y producto",
    description: "Arquitectura, riesgos abiertos y plan de implementacion.",
    promptInstructions: "",
    sections: [
      "Objetivo",
      "Decisiones de arquitectura",
      "Riesgos y preguntas abiertas",
      "Plan de accion",
    ],
    isBuiltin: true,
  },
];

let mockSettings: AppSettings = {
  whisperModel: "base",
  customModelPath: null,
  language: "es",
  uiLanguage: "es",
  micDeviceName: "MacBook Pro Microphone",
  captureSystemAudio: true,
  captureMicrophone: true,
  saveAudioWav: false,
  diarizationSensitivity: 0.78,
  llmProvider: "local_builtin",
  llmBaseUrl: "http://localhost:11434/v1",
  llmModel: "llama3.2",
  llmApiKey: "",
  theme: "light",
  userDisplayName: "Tú",
};

const nowIso = new Date().toISOString();
const yesterdayIso = new Date(Date.now() - 86400_000).toISOString();

let mockStore: MeetingDetail[] = [
  {
    meeting: {
      id: "demo-1",
      title: "Sincronización de producto · Lanzamiento v2",
      createdAt: nowIso,
      updatedAt: nowIso,
      startedAt: nowIso,
      endedAt: nowIso,
      durationSecs: 742,
      platform: "google_meet",
      folder: "Producto",
      language: "",
      rawNotes:
        "- Revisar fechas de lanzamiento v2 con Sofía y Mateo\n- Priorizar audio local sin bot para Meet y Zoom\n- Validar sensibilidad de diferenciación de voces\n- Confirmar demo interna el jueves a las 11:00",
      enhancedNotes:
        "## Resumen\nReunión de alineación para el lanzamiento de la versión local de notas de llamadas sin bots. El equipo confirmó priorizar la captura nativa de audio del sistema junto con la diferenciación automática de hablantes.\n\n## Puntos clave\n- **Captura local sin bot:** Sofía confirmó que los usuarios prefieren no unir un bot a Google Meet ni Zoom.\n- **Diferenciación de voces:** Separar micrófono local («Tú») y audio del sistema con agrupación acústica local para participantes remotos.\n- **Privacidad SQLite:** Toda la base de datos y transcripciones permanecen guardadas localmente.\n\n## Decisiones tomadas\n- Lanzar primero con soporte nativo para macOS (Core Audio Process Tap + Whisper local).\n- Mantener la demo interna el jueves a las 11:00.\n\n## Acciones y responsables\n- [ ] **Tú:** Validar la sensibilidad de hablantes en una llamada real de Google Meet.\n- [ ] **Sofía:** Preparar el guion de prueba para la demo del jueves.\n- [ ] **Mateo:** Revisar las plantillas de resumen y exportación a Markdown.",
      templateId: "executive_summary",
      audioPath: null,
      status: "completed",
    },
    speakers: [
      {
        id: "spk-you",
        meetingId: "demo-1",
        label: "Tú",
        isLocalUser: true,
        color: "#1F6F54",
        avgPitchHz: 132,
        totalTalkSecs: 18.5,
        segmentCount: 2,
      },
      {
        id: "spk-sofia",
        meetingId: "demo-1",
        label: "Sofía",
        isLocalUser: false,
        color: "#2563EB",
        avgPitchHz: 214,
        totalTalkSecs: 24.0,
        segmentCount: 2,
      },
      {
        id: "spk-mateo",
        meetingId: "demo-1",
        label: "Mateo",
        isLocalUser: false,
        color: "#C2410C",
        avgPitchHz: 118,
        totalTalkSecs: 19.5,
        segmentCount: 2,
      },
    ],
    segments: [
      {
        id: "seg-1",
        meetingId: "demo-1",
        speakerId: "spk-you",
        speakerLabel: "Tú",
        speakerColor: "#1F6F54",
        isLocalUser: true,
        source: "mic",
        startMs: 0,
        endMs: 8500,
        text: "Hola a todos. Hoy quiero alinear las fechas de lanzamiento y revisar como queda la captura local sin bots.",
        confidence: 0.97,
        createdAt: nowIso,
      },
      {
        id: "seg-2",
        meetingId: "demo-1",
        speakerId: "spk-sofia",
        speakerLabel: "Sofía",
        speakerColor: "#2563EB",
        isLocalUser: false,
        source: "system",
        startMs: 9200,
        endMs: 21400,
        text: "Perfecto. En las entrevistas los clientes insistieron en no unir un bot a Google Meet ni Zoom; prefieren grabar directamente el audio del equipo.",
        confidence: 0.96,
        createdAt: nowIso,
      },
      {
        id: "seg-3",
        meetingId: "demo-1",
        speakerId: "spk-mateo",
        speakerLabel: "Mateo",
        speakerColor: "#C2410C",
        isLocalUser: false,
        source: "system",
        startMs: 22000,
        endMs: 32500,
        text: "Totalmente. Al separar el microfono del audio del sistema distinguimos cuando hablas tu y agrupamos cada voz remota por separado.",
        confidence: 0.95,
        createdAt: nowIso,
      },
      {
        id: "seg-4",
        meetingId: "demo-1",
        speakerId: "spk-you",
        speakerLabel: "Tú",
        speakerColor: "#1F6F54",
        isLocalUser: true,
        source: "mic",
        startMs: 33400,
        endMs: 43400,
        text: "Excelente. Yo valido hoy la sensibilidad de diferenciacion en una llamada real de Google Meet.",
        confidence: 0.98,
        createdAt: nowIso,
      },
      {
        id: "seg-5",
        meetingId: "demo-1",
        speakerId: "spk-sofia",
        speakerLabel: "Sofía",
        speakerColor: "#2563EB",
        isLocalUser: false,
        source: "system",
        startMs: 44200,
        endMs: 56000,
        text: "Yo preparo el guion de prueba para la demo interna del jueves a las once y confirmo con todo el equipo.",
        confidence: 0.96,
        createdAt: nowIso,
      },
      {
        id: "seg-6",
        meetingId: "demo-1",
        speakerId: "spk-mateo",
        speakerLabel: "Mateo",
        speakerColor: "#C2410C",
        isLocalUser: false,
        source: "system",
        startMs: 56800,
        endMs: 65800,
        text: "Y yo reviso las plantillas de notas mejoradas y la exportacion a Markdown para dejarlo listo.",
        confidence: 0.95,
        createdAt: nowIso,
      },
    ],
    actionItems: [],
  },
  {
    meeting: {
      id: "demo-2",
      title: "1:1 semanal con Laura",
      createdAt: yesterdayIso,
      updatedAt: yesterdayIso,
      startedAt: yesterdayIso,
      endedAt: yesterdayIso,
      durationSecs: 1480,
      platform: "zoom",
      folder: "Equipo",
      language: "",
      rawNotes:
        "- Cerrando integracion de busqueda FTS5\n- Quiere liderar el diseno de plantillas personalizadas\n- Vacaciones confirmadas tercera semana del mes",
      enhancedNotes:
        "## Temas principales\nRevision de avances de la semana y planificacion de autonomia para el modulo de plantillas.\n\n## Avances y logros\n- **Laura:** Completo las pruebas de rendimiento de busqueda instantanea en SQLite.\n\n## Compromisos para la proxima sesion\n- [ ] **Tú:** Compartir propuestas de plantillas con Laura antes del martes.",
      templateId: "one_on_one",
      audioPath: null,
      status: "completed",
    },
    speakers: [
      {
        id: "spk-you-2",
        meetingId: "demo-2",
        label: "Tú",
        isLocalUser: true,
        color: "#1F6F54",
        avgPitchHz: 130,
        totalTalkSecs: 410,
        segmentCount: 1,
      },
      {
        id: "spk-laura",
        meetingId: "demo-2",
        label: "Laura",
        isLocalUser: false,
        color: "#7C3AED",
        avgPitchHz: 226,
        totalTalkSecs: 620,
        segmentCount: 1,
      },
    ],
    segments: [
      {
        id: "seg-2-1",
        meetingId: "demo-2",
        speakerId: "spk-laura",
        speakerLabel: "Laura",
        speakerColor: "#7C3AED",
        isLocalUser: false,
        source: "system",
        startMs: 12000,
        endMs: 28000,
        text: "Ya quedo la busqueda instantanea con SQLite FTS5, responde en menos de diez milisegundos incluso con cientos de llamadas.",
        confidence: 0.97,
        createdAt: yesterdayIso,
      },
      {
        id: "seg-2-2",
        meetingId: "demo-2",
        speakerId: "spk-you-2",
        speakerLabel: "Tú",
        speakerColor: "#1F6F54",
        isLocalUser: true,
        source: "mic",
        startMs: 29500,
        endMs: 41000,
        text: "Genial, Laura. Te comparto antes del martes las propuestas para el editor de plantillas personalizadas.",
        confidence: 0.96,
        createdAt: yesterdayIso,
      },
    ],
    actionItems: [],
  },
];

const MOCK_PROVIDERS: ProviderMetadata[] = [
  {
    id: "github",
    name: "GitHub Issues",
    descriptionEs: "Crea issues directamente en cualquier repositorio de GitHub.",
    descriptionEn: "Create issues directly in any GitHub repository.",
    supportsPriority: false,
    supportsLabels: true,
    targetLabelEs: "Repositorio (owner/repo)",
    targetLabelEn: "Repository (owner/repo)",
    targetPlaceholder: "owner/repo",
    fields: [
      {
        key: "token",
        labelEs: "Personal Access Token",
        labelEn: "Personal Access Token",
        placeholder: "ghp_... / github_pat_...",
        secret: true,
        required: true,
        helpEs: "Genera un token en GitHub > Settings > Developer settings con permiso Issues.",
        helpEn: "Create a token in GitHub > Settings > Developer settings with Issues permission.",
      },
    ],
  },
  {
    id: "linear",
    name: "Linear",
    descriptionEs: "Crea issues en tus equipos de Linear con prioridad y etiquetas.",
    descriptionEn: "Create issues in your Linear teams with priority and labels.",
    supportsPriority: true,
    supportsLabels: true,
    targetLabelEs: "Equipo de Linear",
    targetLabelEn: "Linear Team",
    targetPlaceholder: "Team ID",
    fields: [
      {
        key: "apiKey",
        labelEs: "Personal API Key",
        labelEn: "Personal API Key",
        placeholder: "lin_api_...",
        secret: true,
        required: true,
        helpEs: "Genera tu clave en Linear > Settings > Security & access > Personal API keys.",
        helpEn: "Create your key in Linear > Settings > Security & access > Personal API keys.",
      },
    ],
  },
];

let mockProviderConfigs: ProviderConfig[] = [];

let mockRecordingStatus: RecordingStatus = {
  isRecording: false,
  isPaused: false,
  meetingId: null,
  elapsedSecs: 0,
  systemAudioActive: false,
  micActive: false,
  whisperReady: true,
  warning: null,
};

function toSummary(d: MeetingDetail): MeetingSummary {
  return {
    id: d.meeting.id,
    title: d.meeting.title,
    createdAt: d.meeting.createdAt,
    updatedAt: d.meeting.updatedAt,
    durationSecs: d.meeting.durationSecs,
    platform: d.meeting.platform,
    folder: d.meeting.folder,
    status: d.meeting.status,
    segmentCount: d.segments.length,
    speakerCount: d.speakers.length,
    hasEnhancedNotes: d.meeting.enhancedNotes.trim().length > 0,
    snippet: (d.meeting.rawNotes || d.meeting.enhancedNotes).slice(0, 110),
  };
}

// =========================================================================
// Public API
// =========================================================================

export const api = {
  async listMeetings(folder?: string, query?: string): Promise<MeetingSummary[]> {
    if (isTauriRuntime()) {
      return invoke("list_meetings", { folder, query });
    }
    const q = (query ?? "").trim().toLowerCase();
    return mockStore
      .filter((d) => {
        if (folder && folder !== "Todas" && d.meeting.folder !== folder) return false;
        if (!q) return true;
        const hay = [
          d.meeting.title,
          d.meeting.rawNotes,
          d.meeting.enhancedNotes,
          ...d.segments.map((s) => `${s.speakerLabel} ${s.text}`),
        ]
          .join(" ")
          .toLowerCase();
        return hay.includes(q);
      })
      .map(toSummary);
  },

  async listFolders(): Promise<string[]> {
    if (isTauriRuntime()) {
      return invoke("list_folders");
    }
    return Array.from(new Set(mockStore.map((d) => d.meeting.folder))).sort();
  },

  async createMeeting(
    title?: string,
    platform?: string,
    folder?: string
  ): Promise<MeetingDetail> {
    if (isTauriRuntime()) {
      return invoke("create_meeting", { title, platform, folder });
    }
    const id = `mock-${Date.now()}`;
    const iso = new Date().toISOString();
    const detail: MeetingDetail = {
      meeting: {
        id,
        title: title?.trim() || "Nueva llamada",
        createdAt: iso,
        updatedAt: iso,
        startedAt: null,
        endedAt: null,
        durationSecs: 0,
        platform: platform || "google_meet",
        folder: folder || "General",
        language: "",
        rawNotes: "",
        enhancedNotes: "",
        templateId: "executive_summary",
        audioPath: null,
        status: "idle",
      },
      speakers: [
        {
          id: `spk-you-${id}`,
          meetingId: id,
          label: mockSettings.userDisplayName || "Tú",
          isLocalUser: true,
          color: "#1F6F54",
          avgPitchHz: 0,
          totalTalkSecs: 0,
          segmentCount: 0,
        },
      ],
      segments: [],
      actionItems: [],
    };
    mockStore = [detail, ...mockStore];
    return detail;
  },

  async getMeetingDetail(meetingId: string): Promise<MeetingDetail> {
    if (isTauriRuntime()) {
      return invoke("get_meeting_detail", { meetingId });
    }
    const found = mockStore.find((d) => d.meeting.id === meetingId);
    if (!found) throw new Error("Reunion no encontrada");
    return structuredClone(found);
  },

  async updateMeeting(payload: UpdateMeetingPayload): Promise<Meeting> {
    if (isTauriRuntime()) {
      return invoke("update_meeting", { payload });
    }
    const item = mockStore.find((d) => d.meeting.id === payload.id);
    if (!item) throw new Error("Reunion no encontrada");
    item.meeting = {
      ...item.meeting,
      ...(payload.title !== undefined ? { title: payload.title } : {}),
      ...(payload.rawNotes !== undefined ? { rawNotes: payload.rawNotes } : {}),
      ...(payload.enhancedNotes !== undefined
        ? { enhancedNotes: payload.enhancedNotes }
        : {}),
      ...(payload.platform !== undefined ? { platform: payload.platform } : {}),
      ...(payload.folder !== undefined ? { folder: payload.folder } : {}),
      ...(payload.language !== undefined ? { language: payload.language } : {}),
      ...(payload.templateId !== undefined ? { templateId: payload.templateId } : {}),
      updatedAt: new Date().toISOString(),
    };
    return structuredClone(item.meeting);
  },

  async deleteMeeting(meetingId: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("delete_meeting", { meetingId });
    }
    mockStore = mockStore.filter((d) => d.meeting.id !== meetingId);
  },

  async renameSpeaker(
    speakerId: string,
    newLabel: string,
    newColor?: string
  ): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("rename_speaker", { speakerId, newLabel, newColor });
    }
    for (const d of mockStore) {
      const spk = d.speakers.find((s) => s.id === speakerId);
      if (spk) {
        spk.label = newLabel.trim();
        if (newColor) spk.color = newColor;
        for (const seg of d.segments) {
          if (seg.speakerId === speakerId) {
            seg.speakerLabel = spk.label;
            seg.speakerColor = spk.color;
          }
        }
      }
    }
  },

  async mergeSpeakers(
    sourceSpeakerId: string,
    targetSpeakerId: string
  ): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("merge_speakers", { sourceSpeakerId, targetSpeakerId });
    }
    for (const d of mockStore) {
      const src = d.speakers.find((s) => s.id === sourceSpeakerId);
      const tgt = d.speakers.find((s) => s.id === targetSpeakerId);
      if (src && tgt) {
        tgt.totalTalkSecs += src.totalTalkSecs;
        tgt.segmentCount += src.segmentCount;
        for (const seg of d.segments) {
          if (seg.speakerId === sourceSpeakerId) {
            seg.speakerId = tgt.id;
            seg.speakerLabel = tgt.label;
            seg.speakerColor = tgt.color;
          }
        }
        d.speakers = d.speakers.filter((s) => s.id !== sourceSpeakerId);
      }
    }
  },

  async reassignSegmentSpeaker(
    segmentId: string,
    newSpeakerId: string
  ): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("reassign_segment_speaker", { segmentId, newSpeakerId });
    }
    for (const d of mockStore) {
      const seg = d.segments.find((s) => s.id === segmentId);
      const spk = d.speakers.find((s) => s.id === newSpeakerId);
      if (seg && spk) {
        seg.speakerId = spk.id;
        seg.speakerLabel = spk.label;
        seg.speakerColor = spk.color;
        seg.isLocalUser = spk.isLocalUser;
      }
    }
  },

  async updateSegmentText(segmentId: string, newText: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("update_segment_text", { segmentId, newText });
    }
    for (const d of mockStore) {
      const seg = d.segments.find((s) => s.id === segmentId);
      if (seg) seg.text = newText;
    }
  },

  async listTemplates(): Promise<NoteTemplate[]> {
    if (isTauriRuntime()) {
      return invoke("list_templates");
    }
    return MOCK_TEMPLATES;
  },

  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke("get_settings");
    }
    return structuredClone(mockSettings);
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return invoke("save_settings", { settings });
    }
    mockSettings = structuredClone(settings);
    return structuredClone(mockSettings);
  },

  async listAudioDevices(): Promise<AudioDeviceInfo[]> {
    if (isTauriRuntime()) {
      return invoke("list_audio_devices");
    }
    return [
      { name: "MacBook Pro Microphone", isDefault: true },
      { name: "AirPods Pro", isDefault: false },
    ];
  },

  async listActiveCallApps(): Promise<ActiveCallApp[]> {
    if (isTauriRuntime()) {
      return invoke("list_active_call_apps");
    }
    return [
      {
        pid: 4120,
        objectId: 91,
        bundleId: "com.google.Chrome",
        displayName: "Google Chrome (Meet)",
        platform: "google_meet",
        isOutputActive: true,
        isInputActive: true,
      },
    ];
  },

  async getSystemDiagnostics(): Promise<SystemDiagnostics> {
    if (isTauriRuntime()) {
      return invoke("get_system_diagnostics");
    }
    return {
      platform: "macos",
      arch: "aarch64",
      micPermission: "authorized",
      dbPath: "~/Library/Application Support/com.branflow.app/branflow.sqlite",
      modelsDir: "~/Library/Application Support/com.branflow.app/models",
      whisperReady: true,
    };
  },

  async listWhisperModels(): Promise<WhisperModelInfo[]> {
    if (isTauriRuntime()) {
      return invoke("list_whisper_models");
    }
    return [
      {
        id: "tiny",
        name: "Whisper Tiny",
        filename: "ggml-tiny.bin",
        sizeMb: 75,
        description: "Ultra ligero y rapido para pruebas rapidas.",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
      },
      {
        id: "base",
        name: "Whisper Base (Recomendado)",
        filename: "ggml-base.bin",
        sizeMb: 148,
        description: "Equilibrio optimo en tiempo real para espanol e ingles.",
        downloadUrl: "",
        downloaded: true,
        localPath: "~/Library/Application Support/com.branflow.app/models/ggml-base.bin",
      },
      {
        id: "small",
        name: "Whisper Small",
        filename: "ggml-small.bin",
        sizeMb: 488,
        description: "Alta precision multilingue para terminologia tecnica.",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
      },
      {
        id: "large-v3-turbo-q5",
        name: "Whisper Large v3 Turbo (Q5)",
        filename: "ggml-large-v3-turbo-q5_0.bin",
        sizeMb: 574,
        description: "Maxima calidad acelerada por Metal en Apple Silicon.",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
      },
    ];
  },

  async downloadModel(modelId: string): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("download_model", { modelId });
    }
    return `/mock/models/ggml-${modelId}.bin`;
  },

  async getRecordingStatus(): Promise<RecordingStatus> {
    if (isTauriRuntime()) {
      return invoke("get_recording_status");
    }
    return structuredClone(mockRecordingStatus);
  },

  async startRecording(
    meetingId: string,
    targetProcessObjectId?: number
  ): Promise<RecordingStatus> {
    if (isTauriRuntime()) {
      return invoke("start_recording", { meetingId, targetProcessObjectId });
    }
    mockRecordingStatus = {
      isRecording: true,
      isPaused: false,
      meetingId,
      elapsedSecs: 0,
      systemAudioActive: true,
      micActive: true,
      whisperReady: true,
      warning: null,
    };
    return structuredClone(mockRecordingStatus);
  },

  async togglePauseRecording(): Promise<RecordingStatus> {
    if (isTauriRuntime()) {
      return invoke("toggle_pause_recording");
    }
    mockRecordingStatus.isPaused = !mockRecordingStatus.isPaused;
    return structuredClone(mockRecordingStatus);
  },

  async stopRecording(): Promise<RecordingStatus> {
    if (isTauriRuntime()) {
      return invoke("stop_recording");
    }
    mockRecordingStatus = {
      isRecording: false,
      isPaused: false,
      meetingId: null,
      elapsedSecs: 0,
      systemAudioActive: false,
      micActive: false,
      whisperReady: true,
      warning: null,
    };
    return structuredClone(mockRecordingStatus);
  },

  async pickAndImportAudio(meetingId: string): Promise<MeetingDetail | null> {
    if (!isTauriRuntime()) {
      return null;
    }
    const selected = await openDialog({
      multiple: false,
      title: "Seleccionar archivo de audio de la llamada",
      filters: [
        {
          name: "Audio",
          extensions: ["wav", "mp3", "m4a", "aac", "ogg", "flac", "webm"],
        },
      ],
    });
    if (!selected || typeof selected !== "string") {
      return null;
    }
    return invoke("import_and_transcribe_audio", {
      meetingId,
      filePath: selected,
    });
  },

  async enhanceNotes(meetingId: string, templateId: string): Promise<Meeting> {
    if (isTauriRuntime()) {
      return invoke("enhance_notes", { meetingId, templateId });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) throw new Error("Reunion no encontrada");
    const tpl = MOCK_TEMPLATES.find((t) => t.id === templateId) ?? MOCK_TEMPLATES[0];
    const bullets = detail.meeting.rawNotes
      .split("\n")
      .map((l) => l.trim().replace(/^[-*•]\s*/, ""))
      .filter(Boolean);
    const enhanced = [
      `## ${tpl.sections[0] || "Resumen"}`,
      `Sintesis generada localmente para **${detail.meeting.title}** combinando tus apuntes con ${detail.segments.length} intervenciones de ${detail.speakers.map((s) => s.label).join(", ")}.`,
      "",
      `## ${tpl.sections[1] || "Puntos clave"}`,
      ...(bullets.length > 0
        ? bullets.map((b) => `- **${b}**`)
        : detail.segments
            .slice(0, 4)
            .map((s) => `- **${s.speakerLabel}:** ${s.text}`)),
      "",
      `## ${tpl.sections[3] || "Acciones y responsables"}`,
      ...detail.segments
        .slice(-3)
        .map((s) => `- [ ] **${s.speakerLabel}:** ${s.text}`),
    ].join("\n");
    detail.meeting.enhancedNotes = enhanced;
    detail.meeting.templateId = templateId;
    return structuredClone(detail.meeting);
  },

  async askMeeting(
    meetingId: string,
    question: string,
    history: ChatMessage[]
  ): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("ask_meeting", { meetingId, question, history });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail || detail.segments.length === 0) {
      return "Aun no hay transcripcion en esta llamada para responder.";
    }
    const q = question.toLowerCase();
    const match =
      detail.segments.find(
        (s) =>
          s.text.toLowerCase().includes(q.split(" ")[0] || "") ||
          q.includes(s.speakerLabel.toLowerCase())
      ) ?? detail.segments[0];
    return `Fragmento mas relevante encontrado:\n\n- **${match.speakerLabel}:** ${match.text}`;
  },

  async exportMeetingMarkdown(meetingId: string): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("export_meeting_markdown", { meetingId });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) return "";
    return `# ${detail.meeting.title}\n\n${detail.meeting.enhancedNotes || detail.meeting.rawNotes}`;
  },

  async onTranscriptSegment(
    cb: (seg: TranscriptSegment) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<TranscriptSegment>("transcript:segment", (e) => cb(e.payload));
  },

  async onAudioLevels(cb: (ev: AudioLevelsEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<AudioLevelsEvent>("audio:levels", (e) => cb(e.payload));
  },

  async onSpeakersUpdated(cb: (meetingId: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("meeting:speakers-updated", (e) => cb(e.payload));
  },

  async onModelDownloadProgress(
    cb: (p: ModelDownloadProgress) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<ModelDownloadProgress>("model:download-progress", (e) =>
      cb(e.payload)
    );
  },

  // Action Items & Extensible Ticket Providers
  async extractActionItems(meetingId: string): Promise<ActionItem[]> {
    if (isTauriRuntime()) {
      return invoke("extract_action_items", { meetingId });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) return [];
    const now = new Date().toISOString();
    const existingIds = new Set(
      detail.actionItems.map((a) => a.sourceSegmentId).filter(Boolean)
    );
    for (const seg of detail.segments) {
      if (existingIds.has(seg.id)) continue;
      if (/(preparo|reviso|valido|comparto|will|need to)/i.test(seg.text)) {
        detail.actionItems.push({
          id: `act-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          meetingId,
          title: seg.text.slice(0, 88),
          description: `> "${seg.text}"`,
          assignee: seg.speakerLabel,
          priority: "medium",
          labels: [],
          sourceSegmentId: seg.id,
          sourceQuote: `${seg.speakerLabel}: ${seg.text}`,
          status: "pending",
          ticketProvider: null,
          ticketTarget: null,
          ticketExternalId: null,
          ticketUrl: null,
          createdAt: now,
          updatedAt: now,
        });
      }
    }
    return structuredClone(detail.actionItems);
  },

  async createActionItem(payload: CreateActionItemPayload): Promise<ActionItem> {
    if (isTauriRuntime()) {
      return invoke("create_action_item", { payload });
    }
    const detail = mockStore.find((d) => d.meeting.id === payload.meetingId);
    const now = new Date().toISOString();
    const item: ActionItem = {
      id: `act-${Date.now()}`,
      meetingId: payload.meetingId,
      title: payload.title,
      description: payload.description ?? "",
      assignee: payload.assignee ?? "",
      priority: payload.priority ?? "medium",
      labels: payload.labels ?? [],
      sourceSegmentId: payload.sourceSegmentId ?? null,
      sourceQuote: payload.sourceQuote ?? "",
      status: "pending",
      ticketProvider: null,
      ticketTarget: null,
      ticketExternalId: null,
      ticketUrl: null,
      createdAt: now,
      updatedAt: now,
    };
    detail?.actionItems.push(item);
    return structuredClone(item);
  },

  async updateActionItem(payload: UpdateActionItemPayload): Promise<ActionItem> {
    if (isTauriRuntime()) {
      return invoke("update_action_item", { payload });
    }
    for (const d of mockStore) {
      const idx = d.actionItems.findIndex((a) => a.id === payload.id);
      if (idx >= 0) {
        d.actionItems[idx] = {
          ...d.actionItems[idx],
          ...(payload.title !== undefined ? { title: payload.title } : {}),
          ...(payload.description !== undefined
            ? { description: payload.description }
            : {}),
          ...(payload.assignee !== undefined
            ? { assignee: payload.assignee }
            : {}),
          ...(payload.priority !== undefined
            ? { priority: payload.priority }
            : {}),
          ...(payload.labels !== undefined ? { labels: payload.labels } : {}),
          ...(payload.status !== undefined ? { status: payload.status } : {}),
          updatedAt: new Date().toISOString(),
        };
        return structuredClone(d.actionItems[idx]);
      }
    }
    throw new Error("Action item not found");
  },

  async deleteActionItem(actionItemId: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("delete_action_item", { actionItemId });
    }
    for (const d of mockStore) {
      d.actionItems = d.actionItems.filter((a) => a.id !== actionItemId);
    }
  },

  async listTicketProviders(): Promise<ProviderMetadata[]> {
    if (isTauriRuntime()) {
      return invoke("list_ticket_providers");
    }
    return MOCK_PROVIDERS;
  },

  async listProviderConfigs(): Promise<ProviderConfig[]> {
    if (isTauriRuntime()) {
      return invoke("list_provider_configs");
    }
    return structuredClone(mockProviderConfigs);
  },

  async saveProviderConfig(config: ProviderConfig): Promise<ProviderConfig> {
    if (isTauriRuntime()) {
      return invoke("save_provider_config", { config });
    }
    mockProviderConfigs = [
      ...mockProviderConfigs.filter((c) => c.providerId !== config.providerId),
      structuredClone(config),
    ];
    return structuredClone(config);
  },

  async testProviderConnection(
    config: ProviderConfig
  ): Promise<ProviderConnectionInfo> {
    if (isTauriRuntime()) {
      return invoke("test_provider_connection", { config });
    }
    return {
      connected: true,
      accountName: "Demo User",
      accountDetail: "@demo",
    };
  },

  async listProviderTargets(
    providerId: string,
    configOverride?: ProviderConfig
  ): Promise<ProviderTarget[]> {
    if (isTauriRuntime()) {
      return invoke("list_provider_targets", { providerId, configOverride });
    }
    if (providerId === "github") {
      return [{ id: "acme/branflow", name: "acme/branflow", key: null }];
    }
    return [{ id: "team-eng", name: "Engineering (ENG)", key: "ENG" }];
  },

  async createTicketFromActionItem(
    request: CreateTicketRequest
  ): Promise<ActionItem> {
    if (isTauriRuntime()) {
      return invoke("create_ticket_from_action_item", { request });
    }
    for (const d of mockStore) {
      const idx = d.actionItems.findIndex((a) => a.id === request.actionItemId);
      if (idx >= 0) {
        const extId = request.providerId === "linear" ? "ENG-42" : "#42";
        const url =
          request.providerId === "linear"
            ? "https://linear.app/demo/issue/ENG-42"
            : `https://github.com/${request.targetId || "acme/branflow"}/issues/42`;
        d.actionItems[idx] = {
          ...d.actionItems[idx],
          ...(request.title ? { title: request.title } : {}),
          ...(request.description ? { description: request.description } : {}),
          ...(request.priority ? { priority: request.priority } : {}),
          status: "ticket_created",
          ticketProvider: request.providerId,
          ticketTarget: request.targetId,
          ticketExternalId: extId,
          ticketUrl: url,
        };
        return structuredClone(d.actionItems[idx]);
      }
    }
    throw new Error("Action item not found");
  },

  async openExternalUrl(url: string): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("open_external_url", { url });
    }
    window.open(url, "_blank", "noopener,noreferrer");
  },
};
