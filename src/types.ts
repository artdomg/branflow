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

export interface ProviderFieldDef {
  key: string;
  labelEs: string;
  labelEn: string;
  placeholder: string;
  secret: boolean;
  required: boolean;
  helpEs: string;
  helpEn: string;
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
  fields: ProviderFieldDef[];
}

export interface ProviderConfig {
  providerId: string;
  enabled: boolean;
  credentials: Record<string, string>;
  defaultTargetId: string;
  defaultTargetName: string;
  defaultLabels: string[];
}

export interface ProviderConnectionInfo {
  connected: boolean;
  accountName: string;
  accountDetail: string;
}

export interface ProviderTarget {
  id: string;
  name: string;
  key: string | null;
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

export interface AppSettings {
  whisperModel: string;
  customModelPath: string | null;
  language: string;
  uiLanguage: "es" | "en" | string;
  micDeviceName: string | null;
  captureSystemAudio: boolean;
  captureMicrophone: boolean;
  saveAudioWav: boolean;
  diarizationSensitivity: number;
  llmProvider: "local_builtin" | "ollama" | "openai_compatible" | string;
  llmBaseUrl: string;
  llmModel: string;
  llmApiKey: string;
  theme: "light" | "dark" | string;
  userDisplayName: string;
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
}

export interface AudioLevelsEvent {
  meetingId: string;
  micLevel: number;
  systemLevel: number;
  elapsedSecs: number;
  activeSource: "none" | "mic" | "system" | "both" | string;
  systemTapActive: boolean;
  micActive: boolean;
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
  meetingId: string | null;
  elapsedSecs: number;
  systemAudioActive: boolean;
  micActive: boolean;
  whisperReady: boolean;
  warning: string | null;
}

export interface SystemDiagnostics {
  platform: string;
  arch: string;
  micPermission: string;
  dbPath: string;
  modelsDir: string;
  whisperReady: boolean;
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
  templateId?: string;
}
