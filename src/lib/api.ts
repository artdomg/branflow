import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ActionItem,
  ActiveCallApp,
  AiCliConfig,
  AiCliProviderInfo,
  AiCliVerifyResult,
  AppSettings,
  AudioDeviceInfo,
  AudioLevelsEvent,
  BulkUpdateActionItemsPayload,
  CalendarEvent,
  CalendarStatus,
  ChatMessage,
  CleanupTranscriptResponse,
  CreateActionItemPayload,
  CreateTicketRequest,
  ExtractActionsResponse,
  Meeting,
  MeetingDetail,
  MeetingPromptPayload,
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
  UserVoiceProfileSummary,
  VoiceprintEnrollProgress,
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
  customVocabulary: "",
  autoCleanupTranscript: false,
  uiLanguage: "es",
  micDeviceName: "MacBook Pro Microphone",
  captureSystemAudio: true,
  captureMicrophone: true,
  saveAudioWav: false,
  diarizationSensitivity: 0.78,
  voiceFilterEnabled: true,
  voiceFilterStrictness: 0.76,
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

const nowEpoch = Math.floor(Date.now() / 1000);
const mockCalendarEvents: CalendarEvent[] = [
  {
    id: "mock-cal-1",
    title: "Sync semanal de producto",
    startEpoch: nowEpoch + 600,
    endEpoch: nowEpoch + 2400,
    startIso: new Date((nowEpoch + 600) * 1000).toISOString(),
    endIso: new Date((nowEpoch + 2400) * 1000).toISOString(),
    calendarName: "Trabajo",
    location: "Google Meet",
    meetingUrl: "https://meet.google.com/demo-bran-flow",
    platform: "google_meet",
    attendees: ["Sofía", "Mateo"],
    isAllDay: false,
    source: "macos_calendar",
  },
];

let mockActivePrompt: MeetingPromptPayload | null = {
  event: mockCalendarEvents[0],
  timeoutSecs: 30,
  shownAtEpoch: nowEpoch,
  isTest: true,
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
      projectProvider: "github",
      projectTargetId: "artdomg/branflow",
      projectTargetName: "artdomg/branflow",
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
      projectProvider: "",
      projectTargetId: "",
      projectTargetName: "",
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
    name: "GitHub",
    descriptionEs:
      "Vincula conversaciones a cualquier repositorio y crea issues usando tu sesión local de GitHub CLI o MCP.",
    descriptionEn:
      "Link conversations to any repository and create issues using your local GitHub CLI or MCP session.",
    supportsPriority: false,
    supportsLabels: true,
    targetLabelEs: "Repositorio",
    targetLabelEn: "Repository",
    targetPlaceholder: "owner/repo",
    defaultTransport: "cli",
    transports: [
      {
        id: "cli",
        labelEs: "GitHub CLI (gh)",
        labelEn: "GitHub CLI (gh)",
        descriptionEs: "Usa tu sesión autenticada en `gh` (sin tokens manuales).",
        descriptionEn: "Uses your authenticated `gh` session (no manual tokens).",
        commandLabelEs: "Comando CLI",
        commandLabelEn: "CLI command",
        defaultCommand: "gh",
        available: true,
        detectedHintEs: "`gh` detectado en tu equipo",
        detectedHintEn: "`gh` detected on your Mac",
      },
      {
        id: "mcp",
        labelEs: "GitHub MCP",
        labelEn: "GitHub MCP",
        descriptionEs: "Conecta a un servidor GitHub MCP (stdio o HTTP).",
        descriptionEn: "Connect to a GitHub MCP server (stdio or HTTP).",
        commandLabelEs: "Comando o URL MCP",
        commandLabelEn: "MCP command or URL",
        defaultCommand: "github-mcp-server stdio",
        available: true,
        detectedHintEs: "Ej. `github-mcp-server stdio` o URL MCP",
        detectedHintEn: "E.g. `github-mcp-server stdio` or MCP URL",
      },
    ],
  },
  {
    id: "linear",
    name: "Linear",
    descriptionEs:
      "Vincula conversaciones a cualquier equipo o proyecto de Linear usando Linear MCP (OAuth) o Linear CLI.",
    descriptionEn:
      "Link conversations to any Linear team or project using Linear MCP (OAuth) or Linear CLI.",
    supportsPriority: true,
    supportsLabels: true,
    targetLabelEs: "Equipo o proyecto",
    targetLabelEn: "Team or project",
    targetPlaceholder: "ENG",
    defaultTransport: "mcp",
    transports: [
      {
        id: "mcp",
        labelEs: "Linear MCP (OAuth)",
        labelEn: "Linear MCP (OAuth)",
        descriptionEs: "Servidor oficial Linear MCP con OAuth en navegador.",
        descriptionEn: "Official Linear MCP server with browser OAuth sign-in.",
        commandLabelEs: "Comando o URL MCP",
        commandLabelEn: "MCP command or URL",
        defaultCommand: "npx -y mcp-remote https://mcp.linear.app/mcp",
        available: true,
        detectedHintEs: "`npx` listo para Linear MCP oficial",
        detectedHintEn: "`npx` ready for official Linear MCP",
      },
      {
        id: "cli",
        labelEs: "Linear CLI",
        labelEn: "Linear CLI",
        descriptionEs: "Usa `orca linear` o tu CLI local de Linear.",
        descriptionEn: "Uses `orca linear` or your local Linear CLI.",
        commandLabelEs: "Comando CLI",
        commandLabelEn: "CLI command",
        defaultCommand: "orca linear",
        available: true,
        detectedHintEs: "`orca linear` detectado en tu equipo",
        detectedHintEn: "`orca linear` detected on your Mac",
      },
    ],
  },
];

let mockProviderConfigs: ProviderConfig[] = [
  {
    providerId: "github",
    enabled: true,
    transport: "cli",
    cliCommand: "gh",
    mcpCommand: "github-mcp-server stdio",
    defaultLabels: [],
  },
  {
    providerId: "linear",
    enabled: false,
    transport: "mcp",
    cliCommand: "orca linear",
    mcpCommand: "npx -y mcp-remote https://mcp.linear.app/mcp",
    defaultLabels: [],
  },
];

let mockSnapshots: Record<string, TranscriptSegment[]> = {};

let mockRecordingStatus: RecordingStatus = {
  isRecording: false,
  isPaused: false,
  micMuted: false,
  filteredMicCount: 0,
  meetingId: null,
  elapsedSecs: 0,
  systemAudioActive: false,
  micActive: false,
  whisperReady: true,
  warning: null,
};

let mockVoiceProfile: UserVoiceProfileSummary = {
  enrolled: false,
  pitchHz: 0,
  rmsBaseline: 0,
  sampleSecs: 0,
  enrolledAt: null,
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
        projectProvider: "",
        projectTargetId: "",
        projectTargetName: "",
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
      ...(payload.projectProvider !== undefined
        ? { projectProvider: payload.projectProvider }
        : {}),
      ...(payload.projectTargetId !== undefined
        ? { projectTargetId: payload.projectTargetId }
        : {}),
      ...(payload.projectTargetName !== undefined
        ? { projectTargetName: payload.projectTargetName }
        : {}),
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

  async deleteTranscriptSegment(segmentId: string): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("delete_transcript_segment", { segmentId });
    }
    for (const d of mockStore) {
      const before = d.segments.length;
      d.segments = d.segments.filter((s) => s.id !== segmentId);
      if (d.segments.length !== before) return d.meeting.id;
    }
    return "";
  },

  async cleanupTranscript(
    meetingId: string,
    engineOverride?: string
  ): Promise<CleanupTranscriptResponse> {
    if (isTauriRuntime()) {
      return invoke("cleanup_transcript", { meetingId, engineOverride });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) throw new Error("Reunión no encontrada");
    if (!mockSnapshots[meetingId]) {
      mockSnapshots[meetingId] = structuredClone(detail.segments);
    }
    let editedCount = 0;
    if (detail.segments[0] && detail.segments[0].text.includes("como queda")) {
      detail.segments[0].text = detail.segments[0].text.replace(
        "como queda la captura local sin bots.",
        "cómo queda el plan de lanzamiento local."
      );
      editedCount += 1;
    }
    if (detail.segments[3] && detail.segments[3].text.includes("diferenciacion")) {
      detail.segments[3].text = detail.segments[3].text.replace(
        "diferenciacion",
        "diferenciación"
      );
      editedCount += 1;
    }
    return {
      detail: structuredClone(detail),
      editedCount,
      deletedCount: 0,
      engineUsed: engineOverride || mockSettings.llmProvider || "claude_cli",
      canUndo: true,
    };
  },

  async undoTranscriptCleanup(meetingId: string): Promise<MeetingDetail> {
    if (isTauriRuntime()) {
      return invoke("undo_transcript_cleanup", { meetingId });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) throw new Error("Reunión no encontrada");
    if (mockSnapshots[meetingId]) {
      detail.segments = structuredClone(mockSnapshots[meetingId]);
      delete mockSnapshots[meetingId];
    }
    return structuredClone(detail);
  },

  async hasTranscriptUndoSnapshot(meetingId: string): Promise<boolean> {
    if (isTauriRuntime()) {
      return invoke("has_transcript_undo_snapshot", { meetingId });
    }
    return Boolean(mockSnapshots[meetingId]?.length);
  },

  async getOriginalTranscript(meetingId: string): Promise<TranscriptSegment[]> {
    if (isTauriRuntime()) {
      return invoke("get_original_transcript", { meetingId });
    }
    return structuredClone(mockSnapshots[meetingId] ?? []);
  },

  async restoreOriginalSegment(
    meetingId: string,
    segmentId: string
  ): Promise<MeetingDetail> {
    if (isTauriRuntime()) {
      return invoke("restore_original_segment", { meetingId, segmentId });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) throw new Error("Reunión no encontrada");
    const orig = (mockSnapshots[meetingId] ?? []).find((s) => s.id === segmentId);
    if (orig) {
      const idx = detail.segments.findIndex((s) => s.id === segmentId);
      if (idx >= 0) {
        detail.segments[idx] = structuredClone(orig);
      } else {
        detail.segments.push(structuredClone(orig));
        detail.segments.sort((a, b) => a.startMs - b.startMs);
      }
    }
    return structuredClone(detail);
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
      chipName: "Apple M3",
      totalMemoryGb: 16,
      recommendedModelId: "large-v3-q5",
      micPermission: "authorized",
      dbPath: "~/Library/Application Support/com.branflow.app/branflow.sqlite",
      modelsDir: "~/Library/Application Support/com.branflow.app/models",
      whisperReady: true,
      claudeCliAvailable: true,
      codexCliAvailable: true,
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
        name: "Whisper Base",
        filename: "ggml-base.bin",
        sizeMb: 148,
        description: "Muy ligero y rápido para empezar en cualquier equipo.",
        downloadUrl: "",
        downloaded: true,
        localPath: "~/Library/Application Support/com.branflow.app/models/ggml-base.bin",
        recommended: false,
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
        description: "Rápido y compacto en Apple Silicon (Metal).",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
      },
      {
        id: "large-v3-turbo-q8",
        name: "Whisper Large v3 Turbo (Q8)",
        filename: "ggml-large-v3-turbo-q8_0.bin",
        sizeMb: 834,
        description: "8 bits casi sin pérdida: más nítido que Q5 y muy veloz.",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
      },
      {
        id: "large-v3-q5",
        name: "Whisper Large v3 Completo (Q5)",
        filename: "ggml-large-v3-q5_0.bin",
        sizeMb: 1031,
        description: "Modelo completo de 32 capas: superior en Spanglish y acentos.",
        downloadUrl: "",
        downloaded: false,
        localPath: null,
        recommended: true,
      },
      {
        id: "large-v3",
        name: "Whisper Large v3 Completo (F16)",
        filename: "ggml-large-v3.bin",
        sizeMb: 2952,
        description: "Máxima precisión sin cuantizar para Apple Silicon (16+ GB RAM).",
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

  async toggleMicMute(): Promise<RecordingStatus> {
    if (isTauriRuntime()) {
      return invoke("toggle_mic_mute");
    }
    mockRecordingStatus.micMuted = !mockRecordingStatus.micMuted;
    return structuredClone(mockRecordingStatus);
  },

  async getUserVoiceProfile(): Promise<UserVoiceProfileSummary> {
    if (isTauriRuntime()) {
      return invoke("get_user_voice_profile");
    }
    return structuredClone(mockVoiceProfile);
  },

  async enrollUserVoiceprint(): Promise<UserVoiceProfileSummary> {
    if (isTauriRuntime()) {
      return invoke("enroll_user_voiceprint");
    }
    mockVoiceProfile = {
      enrolled: true,
      pitchHz: 132,
      rmsBaseline: 0.06,
      sampleSecs: 4.8,
      enrolledAt: new Date().toISOString(),
    };
    return structuredClone(mockVoiceProfile);
  },

  async clearUserVoiceProfile(): Promise<UserVoiceProfileSummary> {
    if (isTauriRuntime()) {
      return invoke("clear_user_voice_profile");
    }
    mockVoiceProfile = {
      enrolled: false,
      pitchHz: 0,
      rmsBaseline: 0,
      sampleSecs: 0,
      enrolledAt: null,
    };
    return structuredClone(mockVoiceProfile);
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
  async extractActionItems(
    meetingId: string,
    engineOverride?: string,
    languageOverride?: string,
    contextOverride?: string
  ): Promise<ExtractActionsResponse> {
    if (isTauriRuntime()) {
      return invoke("extract_action_items", {
        meetingId,
        engineOverride,
        languageOverride,
        contextOverride,
      });
    }
    const detail = mockStore.find((d) => d.meeting.id === meetingId);
    if (!detail) {
      return {
        actionItems: [],
        addedCount: 0,
        engineUsed: engineOverride || "local_builtin",
        fallbackNotice: null,
      };
    }
    const now = new Date().toISOString();
    const existingTitles = new Set(
      detail.actionItems.map((a) => a.title.toLowerCase())
    );
    let added = 0;
    for (const seg of detail.segments) {
      if (/(preparo|reviso|valido|comparto|will|need to)/i.test(seg.text)) {
        const title = seg.text.slice(0, 88);
        if (existingTitles.has(title.toLowerCase())) continue;
        existingTitles.add(title.toLowerCase());
        added += 1;
        detail.actionItems.push({
          id: `act-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          meetingId,
          title,
          description: `> "${seg.text}"`,
          assignee: seg.speakerLabel,
          priority: "medium",
          labels: [],
          sourceSegmentId: seg.id,
          sourceQuote: `[00:44] ${seg.speakerLabel}: ${seg.text}`,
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
    return {
      actionItems: structuredClone(detail.actionItems),
      addedCount: added,
      engineUsed: engineOverride || mockSettings.llmProvider || "local_builtin",
      fallbackNotice: null,
    };
  },

  async splitActionItem(actionItemId: string): Promise<ActionItem[]> {
    if (isTauriRuntime()) {
      return invoke("split_action_item", { actionItemId });
    }
    for (const d of mockStore) {
      const orig = d.actionItems.find((a) => a.id === actionItemId);
      if (orig) {
        const now = new Date().toISOString();
        d.actionItems.push({
          ...structuredClone(orig),
          id: `act-split-${Date.now()}`,
          title: `${orig.title} (parte 2)`,
          status: "pending",
          ticketProvider: null,
          ticketTarget: null,
          ticketExternalId: null,
          ticketUrl: null,
          createdAt: now,
          updatedAt: now,
        });
        return structuredClone(d.actionItems);
      }
    }
    return [];
  },

  async mergeActionItems(actionItemIds: string[]): Promise<ActionItem[]> {
    if (isTauriRuntime()) {
      return invoke("merge_action_items", { actionItemIds });
    }
    for (const d of mockStore) {
      const selected = d.actionItems.filter((a) => actionItemIds.includes(a.id));
      if (selected.length >= 2) {
        const primary = selected[0];
        primary.description = selected
          .map((s) => s.description || s.title)
          .join("\n\n---\n\n");
        primary.sourceQuote = selected
          .map((s) => s.sourceQuote)
          .filter(Boolean)
          .join("\n");
        const dropIds = new Set(selected.slice(1).map((s) => s.id));
        d.actionItems = d.actionItems.filter((a) => !dropIds.has(a.id));
        return structuredClone(d.actionItems);
      }
    }
    return [];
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

  async bulkUpdateActionItems(
    payload: BulkUpdateActionItemsPayload
  ): Promise<ActionItem[]> {
    if (isTauriRuntime()) {
      return invoke("bulk_update_action_items", { payload });
    }
    const idSet = new Set(payload.ids);
    const now = new Date().toISOString();
    for (const d of mockStore) {
      if (d.meeting.id !== payload.meetingId) continue;
      for (const item of d.actionItems) {
        if (!idSet.has(item.id) || item.status === "ticket_created") continue;
        if (payload.assignee !== undefined) item.assignee = payload.assignee;
        if (payload.priority !== undefined) item.priority = payload.priority;
        if (payload.status !== undefined) item.status = payload.status;
        if (payload.addLabels && payload.addLabels.length > 0) {
          for (const lbl of payload.addLabels) {
            const trimmed = lbl.trim();
            if (
              trimmed &&
              !item.labels.some((l) => l.toLowerCase() === trimmed.toLowerCase())
            ) {
              item.labels.push(trimmed);
            }
          }
        }
        item.updatedAt = now;
      }
      return structuredClone(d.actionItems);
    }
    return [];
  },

  async bulkDeleteActionItems(
    meetingId: string,
    actionItemIds: string[]
  ): Promise<ActionItem[]> {
    if (isTauriRuntime()) {
      return invoke("bulk_delete_action_items", { meetingId, actionItemIds });
    }
    const idSet = new Set(actionItemIds);
    for (const d of mockStore) {
      if (d.meeting.id !== meetingId) continue;
      d.actionItems = d.actionItems.filter((a) => !idSet.has(a.id));
      return structuredClone(d.actionItems);
    }
    return [];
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
      transportUsed: config.transport || "cli",
      accountName: "Arturo",
      accountDetail: "@artdomg (gh CLI)",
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
      return [
        {
          id: "artdomg/branflow",
          name: "artdomg/branflow",
          kind: "repo",
          group: "artdomg",
          key: null,
        },
        {
          id: "artdomg/splitpayment",
          name: "artdomg/splitpayment (private)",
          kind: "repo",
          group: "artdomg",
          key: null,
        },
      ];
    }
    return [
      {
        id: "team::ENG",
        name: "Engineering (ENG)",
        kind: "team",
        group: null,
        key: "ENG",
      },
      {
        id: "project::ENG::Mobile",
        name: "ENG · Mobile App",
        kind: "project",
        group: "ENG",
        key: null,
      },
    ];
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

  async listAiCliProviders(
    settingsOverride?: AppSettings
  ): Promise<AiCliProviderInfo[]> {
    if (isTauriRuntime()) {
      return invoke("list_ai_cli_providers", { settingsOverride });
    }
    return [
      {
        id: "claude_cli",
        name: "Claude Code",
        defaultBinary: "claude",
        descriptionEs:
          "Usa tu sesión local de Claude Code CLI en modo headless sin API key.",
        descriptionEn:
          "Uses your local Claude Code CLI session in headless mode with no API key.",
        modelPlaceholder: "sonnet, opus o haiku (opcional)",
        extraArgsPlaceholder: "--effort low",
        installed: true,
        resolvedPath: "/Users/arturodominguez/.local/bin/claude",
        version: "2.1.333 (Claude Code)",
      },
      {
        id: "codex_cli",
        name: "Codex CLI",
        defaultBinary: "codex",
        descriptionEs:
          "Usa tu sesión local de OpenAI Codex CLI en modo solo lectura efímero.",
        descriptionEn:
          "Uses your local OpenAI Codex CLI session in ephemeral read-only mode.",
        modelPlaceholder: "gpt-5, o4-mini (opcional)",
        extraArgsPlaceholder: "-c model_reasoning_effort=low",
        installed: true,
        resolvedPath: "/Users/arturodominguez/.local/bin/codex",
        version: "codex-cli 0.172.0",
      },
      {
        id: "agy_cli",
        name: "Antigravity (agy)",
        defaultBinary: "agy",
        descriptionEs:
          "Usa Antigravity CLI (agy -p) con tu cuenta local de Google Antigravity.",
        descriptionEn:
          "Uses Antigravity CLI (agy -p) with your local Google Antigravity account.",
        modelPlaceholder: "Modelo de agy (opcional)",
        extraArgsPlaceholder: "--effort low",
        installed: true,
        resolvedPath: "/Users/arturodominguez/.local/bin/agy",
        version: "1.5.24",
      },
      {
        id: "opencode_cli",
        name: "OpenCode",
        defaultBinary: "opencode",
        descriptionEs:
          "Usa OpenCode CLI (opencode run) con el proveedor configurado en tu equipo.",
        descriptionEn:
          "Uses OpenCode CLI (opencode run) with your locally configured provider.",
        modelPlaceholder: "provider/model (opcional)",
        extraArgsPlaceholder: "--agent build",
        installed: true,
        resolvedPath: "/Users/arturodominguez/.opencode/bin/opencode",
        version: "opencode v2.4.1",
      },
      {
        id: "gemini_cli",
        name: "Gemini CLI",
        defaultBinary: "gemini",
        descriptionEs:
          "Usa Google Gemini CLI (gemini -p) en modo texto no interactivo.",
        descriptionEn:
          "Uses Google Gemini CLI (gemini -p) in non-interactive text mode.",
        modelPlaceholder: "gemini-2.5-pro, gemini-2.5-flash (opcional)",
        extraArgsPlaceholder: "",
        installed: false,
        resolvedPath: null,
        version: null,
      },
    ];
  },

  async verifyAiCli(
    providerId: string,
    config?: AiCliConfig
  ): Promise<AiCliVerifyResult> {
    if (isTauriRuntime()) {
      return invoke("verify_ai_cli", { providerId, config });
    }
    return {
      ok: providerId !== "gemini_cli",
      providerId,
      resolvedPath: `/usr/local/bin/${providerId.replace("_cli", "")}`,
      version: "1.5.24",
      latencyMs: 640,
      sampleReply: "OK",
      error:
        providerId === "gemini_cli"
          ? "No se encontró `gemini` en el PATH."
          : null,
    };
  },

  // Calendar Detection, Floating Prompt & Tray Events
  async getCalendarStatus(): Promise<CalendarStatus> {
    if (isTauriRuntime()) {
      return invoke("get_calendar_status");
    }
    return {
      permission: "authorized",
      enabled: mockSettings.calendarEnabled,
      icsFeedCount: 0,
      upcomingCount: mockCalendarEvents.length,
      lastSyncIso: new Date().toISOString(),
      lastError: null,
    };
  },

  async requestCalendarPermission(): Promise<CalendarStatus> {
    if (isTauriRuntime()) {
      return invoke("request_calendar_permission");
    }
    return this.getCalendarStatus();
  },

  async listUpcomingCalendarEvents(forceSync?: boolean): Promise<CalendarEvent[]> {
    if (isTauriRuntime()) {
      return invoke("list_upcoming_calendar_events", { forceSync });
    }
    return structuredClone(mockCalendarEvents);
  },

  async getActiveMeetingPrompt(): Promise<MeetingPromptPayload | null> {
    if (isTauriRuntime()) {
      return invoke("get_active_meeting_prompt");
    }
    return mockActivePrompt ? structuredClone(mockActivePrompt) : null;
  },

  async setMeetingPromptHovered(hovered: boolean): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("set_meeting_prompt_hovered", { hovered });
    }
  },

  async dismissMeetingPrompt(): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("dismiss_meeting_prompt");
    }
    mockActivePrompt = null;
  },

  async acceptMeetingPrompt(event: CalendarEvent): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("accept_meeting_prompt", { event });
    }
    const created = await this.createMeeting(event.title, event.platform, "General");
    await this.startRecording(created.meeting.id, 0);
    mockActivePrompt = null;
    return created.meeting.id;
  },

  async triggerTestMeetingPrompt(): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("trigger_test_meeting_prompt");
    }
    mockActivePrompt = {
      event: mockCalendarEvents[0],
      timeoutSecs: mockSettings.calendarPromptTimeoutSecs || 30,
      shownAtEpoch: Math.floor(Date.now() / 1000),
      isTest: true,
    };
  },

  async openCalendarPrivacySettings(): Promise<void> {
    if (isTauriRuntime()) {
      return invoke("open_calendar_privacy_settings");
    }
  },

  async onCalendarEventsUpdated(
    cb: (events: CalendarEvent[]) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<CalendarEvent[]>("calendar:events-updated", (e) => cb(e.payload));
  },

  async onCalendarPrompt(
    cb: (payload: MeetingPromptPayload) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<MeetingPromptPayload>("calendar:prompt", (e) => cb(e.payload));
  },

  async onCalendarMeetingStarted(
    cb: (payload: { meetingId: string; recordingStatus: RecordingStatus }) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<{ meetingId: string; recordingStatus: RecordingStatus }>(
      "calendar:meeting-started",
      (e) => cb(e.payload)
    );
  },

  async onTrayNewNote(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("tray:new-note", () => cb());
  },

  async onTrayToggleRecord(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("tray:toggle-record", () => cb());
  },

  async onTrayCheckUpdates(cb: () => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("tray:check-updates", () => cb());
  },

  async onRecordingStatusChanged(
    cb: (status: RecordingStatus) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<RecordingStatus>("recording:status-changed", (e) =>
      cb(e.payload)
    );
  },

  async onRecordingWarning(cb: (message: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<string>("recording:warning", (e) => cb(e.payload));
  },

  async onRecordingStopping(
    cb: (pendingChunks: number) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<number>("recording:stopping", (e) => cb(e.payload));
  },

  async onVoiceprintProgress(
    cb: (p: VoiceprintEnrollProgress) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<VoiceprintEnrollProgress>("voiceprint:progress", (e) =>
      cb(e.payload)
    );
  },
};
