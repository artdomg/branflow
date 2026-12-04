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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub whisper_model: String,
    pub custom_model_path: Option<String>,
    pub language: String, // "auto", "es", "en", etc.
    #[serde(default = "default_ui_language")]
    pub ui_language: String, // "es", "en"
    pub mic_device_name: Option<String>,
    pub capture_system_audio: bool,
    pub capture_microphone: bool,
    pub save_audio_wav: bool,
    pub diarization_sensitivity: f32, // 0.60 .. 0.92 (cosine similarity threshold)
    pub llm_provider: String,         // "local_builtin", "ollama", "openai_compatible"
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_api_key: String,
    pub theme: String, // "light", "dark"
    pub user_display_name: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            whisper_model: "base".to_string(),
            custom_model_path: None,
            language: "es".to_string(),
            ui_language: "es".to_string(),
            mic_device_name: None,
            capture_system_audio: true,
            capture_microphone: true,
            save_audio_wav: false,
            diarization_sensitivity: 0.78,
            llm_provider: "local_builtin".to_string(),
            llm_base_url: "http://localhost:11434/v1".to_string(),
            llm_model: "llama3.2".to_string(),
            llm_api_key: String::new(),
            theme: "light".to_string(),
            user_display_name: "Tú".to_string(),
        }
    }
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
    pub meeting_id: Option<String>,
    pub elapsed_secs: f64,
    pub system_audio_active: bool,
    pub mic_active: bool,
    pub whisper_ready: bool,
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
