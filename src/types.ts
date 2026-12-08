export interface Meeting {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  startedAt: string | null;
  endedAt: string | null;
  durationSecs: number;
  platform: string;
  folder: string;
  language: string;
  projectProvider: string;
  projectTargetId: string;
  projectTargetName: string;
  rawNotes: string;
  enhancedNotes: string;
  templateId: string;
  audioPath: string | null;
  status: "idle" | "recording" | "completed" | string;
}

export interface MeetingSummary {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  durationSecs: number;
  platform: string;
  folder: string;
  status: string;
  segmentCount: number;
  speakerCount: number;
  hasEnhancedNotes: boolean;
  snippet: string;
}

export interface Speaker {
  id: string;
  meetingId: string;
  label: string;
  isLocalUser: boolean;
  color: string;
  avgPitchHz: number;
  totalTalkSecs: number;
  segmentCount: number;
}

export interface TranscriptSegment {
  id: string;
  meetingId: string;
  speakerId: string;
  speakerLabel: string;
  speakerColor: string;
  isLocalUser: boolean;
  source: "mic" | "system" | string;
  startMs: number;
  endMs: number;
  text: string;
  confidence: number;
  createdAt: string;
}

export interface ActionItem {
  id: string;
  meetingId: string;
  title: string;
  description: string;
  assignee: string;
  priority: "urgent" | "high" | "medium" | "low" | string;
  labels: string[];
  sourceSegmentId: string | null;
  sourceQuote: string;
  status: "pending" | "approved" | "ticket_created" | "dismissed" | string;
  ticketProvider: string | null;
  ticketTarget: string | null;
  ticketExternalId: string | null;
  ticketUrl: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface CreateActionItemPayload {
  meetingId: string;
  title: string;
  description?: string;
  assignee?: string;
  priority?: string;
  labels?: string[];
  sourceSegmentId?: string;
  sourceQuote?: string;
}

export interface UpdateActionItemPayload {
  id: string;
  title?: string;
  description?: string;
  assignee?: string;
  priority?: string;
  labels?: string[];
  status?: string;
}

export interface BulkUpdateActionItemsPayload {
  meetingId: string;
  ids: string[];
  assignee?: string;
  priority?: string;
  status?: string;
  addLabels?: string[];
}

export interface ProviderTransportDef {
  id: "cli" | "mcp" | string;
  labelEs: string;
  labelEn: string;
  descriptionEs: string;
  descriptionEn: string;
  commandLabelEs: string;
  commandLabelEn: string;
  defaultCommand: string;
  available: boolean;
  detectedHintEs: string;
  detectedHintEn: string;
}

export interface ProviderMetadata {
  id: string;
  name: string;
  descriptionEs: string;
  descriptionEn: string;
  supportsPriority: boolean;
  supportsLabels: boolean;
  targetLabelEs: string;
  targetLabelEn: string;
  targetPlaceholder: string;
  defaultTransport: string;
  transports: ProviderTransportDef[];
}

export interface ProviderConfig {
  providerId: string;
  enabled: boolean;
  transport: "cli" | "mcp" | string;
  cliCommand: string;
  mcpCommand: string;
  defaultLabels: string[];
  credentials?: Record<string, string>;
}

export interface ProviderConnectionInfo {
  connected: boolean;
  transportUsed: string;
  accountName: string;
  accountDetail: string;
}

export interface ProviderTarget {
  id: string;
  name: string;
  kind: "repo" | "team" | "project" | string;
  group: string | null;
  key: string | null;
}

export interface CleanupTranscriptResponse {
  detail: MeetingDetail;
  editedCount: number;
  deletedCount: number;
  engineUsed: string;
  canUndo: boolean;
}

export interface ExtractActionsResponse {
  actionItems: ActionItem[];
  addedCount: number;
  engineUsed: string;
  fallbackNotice: string | null;
}

export interface CreateTicketRequest {
  actionItemId: string;
  providerId: string;
  targetId: string;
  title?: string;
  description?: string;
  priority?: string;
  labels?: string[];
}

export interface MeetingDetail {
  meeting: Meeting;
  speakers: Speaker[];
  segments: TranscriptSegment[];
  actionItems: ActionItem[];
}

export interface NoteTemplate {
  id: string;
  name: string;
  description: string;
  promptInstructions: string;
  sections: string[];
  isBuiltin: boolean;
}

export interface AiCliConfig {
  command: string;
  model: string;
  extraArgs: string;
}

export interface AiCliProviderInfo {
  id: string;
  name: string;
  defaultBinary: string;
  descriptionEs: string;
  descriptionEn: string;
  modelPlaceholder: string;
  extraArgsPlaceholder: string;
  installed: boolean;
  resolvedPath: string | null;
  version: string | null;
}

export interface AiCliVerifyResult {
  ok: boolean;
  providerId: string;
  resolvedPath: string | null;
  version: string | null;
  latencyMs: number;
  sampleReply: string;
  error: string | null;
}

export interface AppSettings {
  whisperModel: string;
  customModelPath: string | null;
  language: string;
  customVocabulary: string;
  autoCleanupTranscript: boolean;
  uiLanguage: "es" | "en" | string;
  micDeviceName: string | null;
  captureSystemAudio: boolean;
  captureMicrophone: boolean;
  saveAudioWav: boolean;
  diarizationSensitivity: number;
  voiceFilterEnabled: boolean;
  voiceFilterStrictness: number;
  micProximityGate: number;
  llmProvider:
    | "local_builtin"
    | "claude_cli"
    | "codex_cli"
    | "agy_cli"
    | "opencode_cli"
    | "gemini_cli"
    | "ollama"
    | "openai_compatible"
    | string;
  llmBaseUrl: string;
  llmModel: string;
  llmApiKey: string;
  aiCliConfigs: Record<string, AiCliConfig>;
  actionExtractionContext: string;
  theme: "light" | "dark" | string;
  userDisplayName: string;
  closeToTray: boolean;
  calendarEnabled: boolean;
  calendarLeadMins: number;
  calendarPromptTimeoutSecs: number;
  calendarOnlyMeetings: boolean;
  calendarIcsUrls: string;
}

export interface CalendarEvent {
  id: string;
  title: string;
  startEpoch: number;
  endEpoch: number;
  startIso: string;
  endIso: string;
  calendarName: string;
  location: string;
  meetingUrl: string | null;
  platform: string;
  attendees: string[];
  isAllDay: boolean;
  source: string;
}

export interface CalendarStatus {
  permission:
    | "not_determined"
    | "authorized"
    | "denied"
    | "restricted"
    | "write_only"
    | "unsupported"
    | string;
  enabled: boolean;
  icsFeedCount: number;
  upcomingCount: number;
  lastSyncIso: string | null;
  lastError: string | null;
}

export interface MeetingPromptPayload {
  event: CalendarEvent;
  timeoutSecs: number;
  shownAtEpoch: number;
  isTest: boolean;
}

export interface AudioDeviceInfo {
  name: string;
  isDefault: boolean;
}

export interface ActiveCallApp {
  pid: number;
  objectId: number;
  bundleId: string;
  displayName: string;
  platform: string;
  isOutputActive: boolean;
  isInputActive: boolean;
}

export interface WhisperModelInfo {
  id: string;
  name: string;
  filename: string;
  sizeMb: number;
  description: string;
  downloadUrl: string;
  downloaded: boolean;
  localPath: string | null;
  recommended?: boolean;
}

export interface UserVoiceProfileSummary {
  enrolled: boolean;
  pitchHz: number;
  rmsBaseline: number;
  sampleSecs: number;
  enrolledAt: string | null;
}

export interface VoiceprintEnrollProgress {
  elapsedSecs: number;
  totalSecs: number;
  level: number;
  speechSecs: number;
  done: boolean;
}

export interface AudioLevelsEvent {
  meetingId: string;
  micLevel: number;
  systemLevel: number;
  elapsedSecs: number;
  activeSource: "none" | "mic" | "system" | "both" | string;
  systemTapActive: boolean;
  micActive: boolean;
  micMuted?: boolean;
  filteredMicCount?: number;
  pendingChunks?: number;
}

export interface ModelDownloadProgress {
  modelId: string;
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  done: boolean;
  error: string | null;
}

export interface RecordingStatus {
  isRecording: boolean;
  isPaused: boolean;
  micMuted?: boolean;
  filteredMicCount?: number;
  meetingId: string | null;
  elapsedSecs: number;
  systemAudioActive: boolean;
  micActive: boolean;
  whisperReady: boolean;
  pendingChunks?: number;
  warning: string | null;
}

export interface SystemDiagnostics {
  platform: string;
  arch: string;
  chipName?: string;
  totalMemoryGb?: number;
  recommendedModelId?: string;
  micPermission: string;
  dbPath: string;
  modelsDir: string;
  whisperReady: boolean;
  claudeCliAvailable?: boolean;
  codexCliAvailable?: boolean;
}

export interface ChatMessage {
  role: "user" | "assistant";
  content: string;
}

export interface UpdateMeetingPayload {
  id: string;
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
}
