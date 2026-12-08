use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_secs: f64,
    pub platform: String,
    pub folder: String,
    pub language: String, // "" = default from settings, or "auto", "es", "en", etc.
    pub project_provider: String, // "" | "github" | "linear" | ...
    pub project_target_id: String, // e.g. "artdomg/branflow" or "team::ENG"
    pub project_target_name: String, // Human-readable label
    pub raw_notes: String,
    pub enhanced_notes: String,
    pub template_id: String,
    pub audio_path: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub duration_secs: f64,
    pub platform: String,
    pub folder: String,
    pub status: String,
    pub segment_count: i64,
    pub speaker_count: i64,
    pub has_enhanced_notes: bool,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
    pub id: String,
    pub meeting_id: String,
    pub label: String,
    pub is_local_user: bool,
    pub color: String,
    pub avg_pitch_hz: f32,
    pub total_talk_secs: f64,
    pub segment_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    pub id: String,
    pub meeting_id: String,
    pub speaker_id: String,
    pub speaker_label: String,
    pub speaker_color: String,
    pub is_local_user: bool,
    pub source: String, // "mic" | "system"
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub confidence: f32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionItem {
    pub id: String,
    pub meeting_id: String,
    pub title: String,
    pub description: String,
    pub assignee: String,
    pub priority: String, // "urgent" | "high" | "medium" | "low"
    pub labels: Vec<String>,
    pub source_segment_id: Option<String>,
    pub source_quote: String,
    pub status: String, // "pending" | "approved" | "ticket_created" | "dismissed"
    pub ticket_provider: Option<String>,
    pub ticket_target: Option<String>,
    pub ticket_external_id: Option<String>,
    pub ticket_url: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateActionItemPayload {
    pub meeting_id: String,
    pub title: String,
    pub description: Option<String>,
    pub assignee: Option<String>,
    pub priority: Option<String>,
    pub labels: Option<Vec<String>>,
    pub source_segment_id: Option<String>,
    pub source_quote: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateActionItemPayload {
    pub id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub assignee: Option<String>,
    pub priority: Option<String>,
    pub labels: Option<Vec<String>>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkUpdateActionItemsPayload {
    pub meeting_id: String,
    pub ids: Vec<String>,
    pub assignee: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    pub add_labels: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupTranscriptResponse {
    pub detail: MeetingDetail,
    pub edited_count: usize,
    pub deleted_count: usize,
    pub engine_used: String,
    pub can_undo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractActionsResponse {
    pub action_items: Vec<ActionItem>,
    pub added_count: usize,
    pub engine_used: String,
    pub fallback_notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTicketRequest {
    pub action_item_id: String,
    pub provider_id: String,
    pub target_id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub labels: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetail {
    pub meeting: Meeting,
    pub speakers: Vec<Speaker>,
    pub segments: Vec<TranscriptSegment>,
    pub action_items: Vec<ActionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt_instructions: String,
    pub sections: Vec<String>,
    pub is_builtin: bool,
}

fn default_ui_language() -> String {
    "es".to_string()
}

fn default_true() -> bool {
    true
}

fn default_calendar_lead_mins() -> u32 {
    2
}

fn default_calendar_prompt_timeout_secs() -> u32 {
    30
}

fn default_voice_filter_strictness() -> f32 {
    0.72
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCliConfig {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub extra_args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCliProviderInfo {
    pub id: String,
    pub name: String,
    pub default_binary: String,
    pub description_es: String,
    pub description_en: String,
    pub model_placeholder: String,
    pub extra_args_placeholder: String,
    pub installed: bool,
    pub resolved_path: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCliVerifyResult {
    pub ok: bool,
    pub provider_id: String,
    pub resolved_path: Option<String>,
    pub version: Option<String>,
    pub latency_ms: u64,
    pub sample_reply: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub whisper_model: String,
    pub custom_model_path: Option<String>,
    pub language: String, // "auto", "es", "en", etc.
    #[serde(default)]
    pub custom_vocabulary: String, // Comma/newline-separated names, jargon, product terms
    #[serde(default)]
    pub auto_cleanup_transcript: bool,
    #[serde(default = "default_ui_language")]
    pub ui_language: String, // "es", "en"
    pub mic_device_name: Option<String>,
    pub capture_system_audio: bool,
    pub capture_microphone: bool,
    pub save_audio_wav: bool,
    pub diarization_sensitivity: f32, // 0.60 .. 0.92 (cosine similarity threshold)
    #[serde(default = "default_true")]
    pub voice_filter_enabled: bool,
    #[serde(default = "default_voice_filter_strictness")]
    pub voice_filter_strictness: f32, // 0.62 .. 0.88 (cosine similarity threshold against user voiceprint)
    #[serde(default)]
    pub mic_proximity_gate: f32, // 0.0 .. 0.06 (optional min RMS floor to ignore distant room voices)
    pub llm_provider: String, // "local_builtin", "claude_cli", "codex_cli", "agy_cli", "opencode_cli", "gemini_cli", "ollama", "openai_compatible"
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_api_key: String,
    #[serde(default)]
    pub ai_cli_configs: HashMap<String, AiCliConfig>,
    #[serde(default)]
    pub action_extraction_context: String, // Optional standing user role/focus filter for action item extraction
    pub theme: String, // "light", "dark"
    pub user_display_name: String,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub calendar_enabled: bool,
    #[serde(default = "default_calendar_lead_mins")]
    pub calendar_lead_mins: u32,
    #[serde(default = "default_calendar_prompt_timeout_secs")]
    pub calendar_prompt_timeout_secs: u32,
    #[serde(default)]
    pub calendar_only_meetings: bool,
    #[serde(default)]
    pub calendar_ics_urls: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            whisper_model: crate::transcribe::recommend_whisper_model_for_host().to_string(),
            custom_model_path: None,
            language: "es".to_string(),
            custom_vocabulary: String::new(),
            auto_cleanup_transcript: false,
            ui_language: "es".to_string(),
            mic_device_name: None,
            capture_system_audio: true,
            capture_microphone: true,
            save_audio_wav: false,
            diarization_sensitivity: 0.78,
            voice_filter_enabled: true,
            voice_filter_strictness: 0.72,
            mic_proximity_gate: 0.0,
            llm_provider: "local_builtin".to_string(),
            llm_base_url: "http://localhost:11434/v1".to_string(),
            llm_model: "llama3.2".to_string(),
            llm_api_key: String::new(),
            ai_cli_configs: HashMap::new(),
            action_extraction_context: String::new(),
            theme: "light".to_string(),
            user_display_name: "Tú".to_string(),
            close_to_tray: true,
            calendar_enabled: true,
            calendar_lead_mins: 2,
            calendar_prompt_timeout_secs: 30,
            calendar_only_meetings: false,
            calendar_ics_urls: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub start_epoch: i64,
    pub end_epoch: i64,
    pub start_iso: String,
    pub end_iso: String,
    pub calendar_name: String,
    pub location: String,
    pub meeting_url: Option<String>,
    pub platform: String, // "google_meet" | "zoom" | "teams" | "slack" | "other"
    pub attendees: Vec<String>,
    pub is_all_day: bool,
    pub source: String, // "macos_calendar" | "ics"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarStatus {
    pub permission: String, // "not_determined" | "authorized" | "denied" | "restricted" | "unsupported"
    pub enabled: bool,
    pub ics_feed_count: usize,
    pub upcoming_count: usize,
    pub last_sync_iso: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingPromptPayload {
    pub event: CalendarEvent,
    pub timeout_secs: u32,
    pub shown_at_epoch: i64,
    pub is_test: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveCallApp {
    pub pid: i32,
    pub object_id: u32,
    pub bundle_id: String,
    pub display_name: String,
    pub platform: String,
    pub is_output_active: bool,
    pub is_input_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelInfo {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub size_mb: u32,
    pub description: String,
    pub download_url: String,
    pub downloaded: bool,
    pub local_path: Option<String>,
    #[serde(default)]
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserVoiceProfile {
    pub embedding: Vec<f32>,
    pub pitch_hz: f32,
    pub rms_baseline: f32,
    pub sample_secs: f32,
    pub enrolled_at: String,
    #[serde(default)]
    pub mic_device_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserVoiceProfileSummary {
    pub enrolled: bool,
    pub pitch_hz: f32,
    pub rms_baseline: f32,
    pub sample_secs: f32,
    pub enrolled_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceprintEnrollProgress {
    pub elapsed_secs: f32,
    pub total_secs: f32,
    pub level: f32,
    pub speech_secs: f32,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioLevelsEvent {
    pub meeting_id: String,
    pub mic_level: f32,
    pub system_level: f32,
    pub elapsed_secs: f64,
    pub active_source: String, // "none" | "mic" | "system" | "both"
    pub system_tap_active: bool,
    pub mic_active: bool,
    #[serde(default)]
    pub mic_muted: bool,
    #[serde(default)]
    pub filtered_mic_count: u32,
    #[serde(default)]
    pub pending_chunks: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownloadProgress {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub done: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub is_recording: bool,
    pub is_paused: bool,
    #[serde(default)]
    pub mic_muted: bool,
    #[serde(default)]
    pub filtered_mic_count: u32,
    pub meeting_id: Option<String>,
    pub elapsed_secs: f64,
    pub system_audio_active: bool,
    pub mic_active: bool,
    pub whisper_ready: bool,
    #[serde(default)]
    pub pending_chunks: u32,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMeetingPayload {
    pub id: String,
    pub title: Option<String>,
    pub raw_notes: Option<String>,
    pub enhanced_notes: Option<String>,
    pub platform: Option<String>,
    pub folder: Option<String>,
    pub language: Option<String>,
    pub project_provider: Option<String>,
    pub project_target_id: Option<String>,
    pub project_target_name: Option<String>,
    pub template_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

pub const SPEAKER_PALETTE: &[&str] = &[
    "#2563EB", // Cobalt
    "#C2410C", // Terracotta
    "#7C3AED", // Plum
    "#B45309", // Amber
    "#0F766E", // Teal
    "#BE185D", // Rose
    "#4338CA", // Indigo
    "#4D7C0F", // Olive
];

pub const LOCAL_USER_COLOR: &str = "#1F6F54";
