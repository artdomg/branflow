mod actions;
mod ai_runner;
mod audio;
mod calendar;
mod db;
mod diarization;
mod enhance;
mod integrations;
mod models;
mod recording;
mod transcribe;
mod tray;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

use crate::calendar::CalendarManager;
use crate::db::Database;
use crate::diarization::{split_audio_into_utterances, DiarizationMatch, OnlineDiarizer, SpeakerCluster};
use crate::integrations::{
    ProviderConfig, ProviderConnectionInfo, ProviderMetadata, ProviderRegistry, ProviderTarget,
    TicketDraft,
};
use crate::models::{
    ActionItem, ActiveCallApp, AiCliConfig, AiCliProviderInfo, AiCliVerifyResult, AppSettings,
    AudioDeviceInfo, BulkUpdateActionItemsPayload, CalendarEvent, CalendarStatus, ChatMessage,
    CleanupTranscriptResponse, CreateActionItemPayload, CreateTicketRequest,
    ExtractActionsResponse, Meeting, MeetingDetail, MeetingPromptPayload, MeetingSummary,
    NoteTemplate, RecordingStatus, TranscriptSegment, UpdateActionItemPayload,
    UpdateMeetingPayload, UserVoiceProfileSummary, WhisperModelInfo,
};
use crate::recording::RecordingManager;
use crate::transcribe::{
    available_models, build_whisper_prompt, cleanup, deduplicate_overlap_prefix,
    download_whisper_model, ensure_silero_vad_model, resolve_active_model_path,
    resolve_silero_vad_path, SharedWhisperEngine, WhisperEngine,
};

pub struct AppState {
    pub db: Arc<Database>,
    pub recorder: Arc<RecordingManager>,
    pub whisper: SharedWhisperEngine,
    pub providers: Arc<ProviderRegistry>,
    pub calendar: Arc<CalendarManager>,
    pub should_quit: AtomicBool,
    pub models_dir: PathBuf,
    pub recordings_dir: PathBuf,
    pub db_path: PathBuf,
}

#[tauri::command]
fn list_meetings(
    state: State<'_, AppState>,
    folder: Option<String>,
    query: Option<String>,
) -> Result<Vec<MeetingSummary>, String> {
    state
        .db
        .list_meetings(folder.as_deref(), query.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_folders(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.db.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_meeting(
    state: State<'_, AppState>,
    title: Option<String>,
    platform: Option<String>,
    folder: Option<String>,
) -> Result<MeetingDetail, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    state
        .db
        .create_meeting(
            title.as_deref(),
            platform.as_deref(),
            folder.as_deref(),
            &settings.user_display_name,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_meeting_detail(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<MeetingDetail, String> {
    state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_meeting(
    state: State<'_, AppState>,
    payload: UpdateMeetingPayload,
) -> Result<Meeting, String> {
    let lang_changed = payload.language.clone();
    let meeting_id = payload.id.clone();
    let updated = state.db.update_meeting(payload).map_err(|e| e.to_string())?;

    if let Some(new_lang) = lang_changed {
        let effective = if new_lang.trim().is_empty() {
            state
                .db
                .get_settings()
                .map(|s| s.language)
                .unwrap_or_else(|_| "es".to_string())
        } else {
            new_lang
        };
        state.recorder.update_active_language(&meeting_id, &effective);
    }

    Ok(updated)
}

#[tauri::command]
fn delete_meeting(state: State<'_, AppState>, meeting_id: String) -> Result<(), String> {
    let status = state.recorder.status();
    if status.is_recording && status.meeting_id.as_deref() == Some(meeting_id.as_str()) {
        let _ = state.recorder.stop(&state.db);
    }
    state
        .db
        .delete_meeting(&meeting_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn rename_speaker(
    state: State<'_, AppState>,
    speaker_id: String,
    new_label: String,
    new_color: Option<String>,
) -> Result<(), String> {
    state
        .db
        .rename_speaker(&speaker_id, &new_label, new_color.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn merge_speakers(
    state: State<'_, AppState>,
    source_speaker_id: String,
    target_speaker_id: String,
) -> Result<(), String> {
    state
        .db
        .merge_speakers(&source_speaker_id, &target_speaker_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reassign_segment_speaker(
    state: State<'_, AppState>,
    segment_id: String,
    new_speaker_id: String,
) -> Result<(), String> {
    state
        .db
        .reassign_segment_speaker(&segment_id, &new_speaker_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_segment_text(
    state: State<'_, AppState>,
    segment_id: String,
    new_text: String,
) -> Result<(), String> {
    state
        .db
        .update_segment_text(&segment_id, &new_text)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_transcript_segment(
    state: State<'_, AppState>,
    segment_id: String,
) -> Result<String, String> {
    state
        .db
        .delete_transcript_segment(&segment_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_templates(state: State<'_, AppState>) -> Result<Vec<NoteTemplate>, String> {
    state.db.list_templates().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app);
    Ok(settings)
}

#[tauri::command]
fn list_audio_devices() -> Vec<AudioDeviceInfo> {
    audio::list_input_devices()
}

#[tauri::command]
fn list_active_call_apps() -> Vec<ActiveCallApp> {
    audio::list_active_call_apps()
}

#[tauri::command]
fn get_system_diagnostics(state: State<'_, AppState>) -> serde_json::Value {
    let settings = state.db.get_settings().unwrap_or_default();
    let model_ready = resolve_active_model_path(&state.models_dir, &settings).is_some();
    serde_json::json!({
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "chipName": audio::system_chip_name(),
        "totalMemoryGb": audio::system_memory_gb(),
        "recommendedModelId": transcribe::recommend_whisper_model_for_host(),
        "micPermission": audio::mic_permission_status(),
        "dbPath": state.db_path.to_string_lossy(),
        "modelsDir": state.models_dir.to_string_lossy(),
        "whisperReady": model_ready,
        "claudeCliAvailable": ai_runner::has_claude_cli(),
        "codexCliAvailable": ai_runner::has_codex_cli()
    })
}

#[tauri::command]
fn list_whisper_models(state: State<'_, AppState>) -> Vec<WhisperModelInfo> {
    available_models(&state.models_dir)
}

#[tauri::command]
async fn download_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<String, String> {
    download_whisper_model(app, state.models_dir.clone(), model_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_recording_status(state: State<'_, AppState>) -> RecordingStatus {
    state.recorder.status()
}

#[tauri::command]
fn start_recording(
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
    target_process_object_id: Option<u32>,
) -> Result<RecordingStatus, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let status = state
        .recorder
        .start(
            app.clone(),
            state.db.clone(),
            state.whisper.clone(),
            state.models_dir.clone(),
            state.recordings_dir.clone(),
            meeting_id,
            target_process_object_id.unwrap_or(0),
            settings,
        )
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app);
    Ok(status)
}

#[tauri::command]
fn toggle_pause_recording(state: State<'_, AppState>) -> Result<RecordingStatus, String> {
    state.recorder.toggle_pause().map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_mic_mute(app: AppHandle, state: State<'_, AppState>) -> Result<RecordingStatus, String> {
    let status = state
        .recorder
        .toggle_mic_mute()
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app);
    Ok(status)
}

#[tauri::command]
fn get_user_voice_profile(state: State<'_, AppState>) -> Result<UserVoiceProfileSummary, String> {
    state
        .db
        .get_user_voice_profile_summary()
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn enroll_user_voiceprint(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UserVoiceProfileSummary, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let recorder = state.recorder.clone();
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || recorder.enroll_voiceprint(app, db, settings))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_user_voice_profile(state: State<'_, AppState>) -> Result<UserVoiceProfileSummary, String> {
    state
        .db
        .clear_user_voice_profile()
        .map_err(|e| e.to_string())?;
    state
        .db
        .get_user_voice_profile_summary()
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_recording(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RecordingStatus, String> {
    let pending = state.recorder.status().pending_chunks;
    let _ = app.emit("recording:stopping", pending);
    let recorder = state.recorder.clone();
    let db = state.db.clone();
    let status = tokio::task::spawn_blocking(move || recorder.stop(&db))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    tray::refresh_tray_menu(&app);
    Ok(status)
}

#[tauri::command]
async fn import_and_transcribe_audio(
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
    file_path: String,
) -> Result<MeetingDetail, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let model_path = resolve_active_model_path(&state.models_dir, &settings).ok_or_else(|| {
        "Descarga primero un modelo Whisper local en Ajustes para transcribir archivos de audio."
            .to_string()
    })?;

    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let effective_language = if !detail.meeting.language.trim().is_empty() {
        detail.meeting.language
    } else {
        settings.language.clone()
    };

    let db = state.db.clone();
    let whisper = state.whisper.clone();
    let vad_path = resolve_silero_vad_path(&state.models_dir);
    let mid = meeting_id.clone();
    let fpath = PathBuf::from(&file_path);

    tokio::task::spawn_blocking(move || -> anyhow::Result<MeetingDetail> {
        let samples = audio::decode_audio_file_to_16k_mono(&fpath)?;
        let chunks = split_audio_into_utterances(&samples);

        let existing_remote = db
            .load_remote_speaker_centroids(&mid)?
            .into_iter()
            .map(|(id, label, color, centroid, avg_pitch_hz, sample_count)| SpeakerCluster {
                id,
                label,
                color,
                centroid,
                avg_pitch_hz,
                sample_count,
            })
            .collect::<Vec<_>>();

        let mut diarizer = OnlineDiarizer::new(existing_remote, settings.diarization_sensitivity);
        let mut recent_tail = String::new();
        let mut prev_end_ms: i64 = 0;
        let mut prev_text = String::new();
        let meeting_title = detail.meeting.title.clone();
        let custom_vocab = settings.custom_vocabulary.clone();

        for chunk in chunks {
            let speaker_id = match diarizer.identify(&chunk.samples) {
                DiarizationMatch::Existing {
                    speaker_id,
                    updated_centroid,
                    updated_pitch_hz,
                    sample_count,
                    ..
                } => {
                    let _ = db.update_speaker_centroid(
                        &speaker_id,
                        &updated_centroid,
                        updated_pitch_hz,
                        sample_count,
                    );
                    speaker_id
                }
                DiarizationMatch::NewSpeaker {
                    suggested_label,
                    suggested_color,
                    centroid,
                    pitch_hz,
                } => {
                    let created = db.create_remote_speaker(
                        &mid,
                        &suggested_label,
                        &suggested_color,
                        &centroid,
                        pitch_hz,
                    )?;
                    diarizer.register_created_speaker(
                        created.id.clone(),
                        created.label.clone(),
                        created.color.clone(),
                        centroid,
                        pitch_hz,
                    );
                    created.id
                }
            };

            let prompt = build_whisper_prompt(&meeting_title, &custom_vocab, &recent_tail);
            let prompt_opt = if prompt.is_empty() {
                None
            } else {
                Some(prompt.as_str())
            };

            if let Ok(Some((raw_text, confidence))) = whisper.transcribe_chunk(
                &model_path,
                vad_path.as_deref(),
                &chunk.samples,
                &effective_language,
                prompt_opt,
            ) {
                let (effective_start_ms, text) = if prev_end_ms > 0 && chunk.start_ms < prev_end_ms
                {
                    (prev_end_ms, deduplicate_overlap_prefix(&prev_text, &raw_text))
                } else {
                    (chunk.start_ms, raw_text)
                };
                let effective_end_ms = chunk.end_ms.max(effective_start_ms + 300);
                if text.is_empty() {
                    prev_end_ms = prev_end_ms.max(effective_end_ms);
                    continue;
                }

                prev_end_ms = prev_end_ms.max(effective_end_ms);
                prev_text = text.clone();

                if confidence >= 0.62 {
                    if !recent_tail.is_empty() {
                        recent_tail.push(' ');
                    }
                    recent_tail.push_str(&text);
                    let chars: Vec<char> = recent_tail.chars().collect();
                    if chars.len() > 140 {
                        recent_tail = chars[chars.len() - 140..].iter().collect();
                    }
                }

                let seg = db.insert_transcript_segment(
                    &mid,
                    &speaker_id,
                    "system",
                    effective_start_ms,
                    effective_end_ms,
                    &text,
                    confidence,
                )?;
                let _ = app.emit("transcript:segment", &seg);
            }
        }

        let _ = app.emit("meeting:speakers-updated", &mid);
        db.get_meeting_detail(&mid)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cleanup_transcript(
    state: State<'_, AppState>,
    meeting_id: String,
    engine_override: Option<String>,
) -> Result<CleanupTranscriptResponse, String> {
    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let mut settings = state.db.get_settings().map_err(|e| e.to_string())?;
    if let Some(eng) = engine_override.filter(|s| !s.trim().is_empty()) {
        settings.llm_provider = eng;
    }

    let plan = cleanup::build_transcript_cleanup_plan(&detail, &settings)
        .await
        .map_err(|e| e.to_string())?;

    let (edited_count, deleted_count) = state
        .db
        .apply_transcript_cleanup(&meeting_id, &plan.ops)
        .map_err(|e| e.to_string())?;

    let refreshed = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let can_undo = state
        .db
        .has_transcript_undo_snapshot(&meeting_id)
        .unwrap_or(false);

    Ok(CleanupTranscriptResponse {
        detail: refreshed,
        edited_count,
        deleted_count,
        engine_used: plan.engine_used,
        can_undo,
    })
}

#[tauri::command]
fn undo_transcript_cleanup(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<MeetingDetail, String> {
    state
        .db
        .undo_transcript_cleanup(&meeting_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn has_transcript_undo_snapshot(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<bool, String> {
    state
        .db
        .has_transcript_undo_snapshot(&meeting_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_original_transcript(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<Vec<TranscriptSegment>, String> {
    state
        .db
        .get_original_transcript_segments(&meeting_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_original_segment(
    state: State<'_, AppState>,
    meeting_id: String,
    segment_id: String,
) -> Result<MeetingDetail, String> {
    state
        .db
        .restore_original_segment(&meeting_id, &segment_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn enhance_notes(
    state: State<'_, AppState>,
    meeting_id: String,
    template_id: String,
) -> Result<Meeting, String> {
    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let template = state
        .db
        .get_template(&template_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Plantilla no encontrada".to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;

    let enhanced = enhance::enhance_meeting_notes(&detail, &template, &settings)
        .await
        .map_err(|e| e.to_string())?;

    state
        .db
        .update_meeting(UpdateMeetingPayload {
            id: meeting_id,
            title: None,
            raw_notes: None,
            enhanced_notes: Some(enhanced),
            platform: None,
            folder: None,
            language: None,
            project_provider: None,
            project_target_id: None,
            project_target_name: None,
            template_id: Some(template_id),
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn ask_meeting(
    state: State<'_, AppState>,
    meeting_id: String,
    question: String,
    history: Vec<ChatMessage>,
) -> Result<String, String> {
    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;

    enhance::ask_meeting_question(&detail, &question, &history, &settings)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_meeting_markdown(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<String, String> {
    state
        .db
        .export_meeting_markdown(&meeting_id)
        .map_err(|e| e.to_string())
}

// =========================================================================
// Action Items & Extensible Ticket Provider Commands (GitHub, Linear, ...)
// =========================================================================

#[tauri::command]
async fn extract_action_items(
    state: State<'_, AppState>,
    meeting_id: String,
    engine_override: Option<String>,
    language_override: Option<String>,
    context_override: Option<String>,
) -> Result<ExtractActionsResponse, String> {
    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let mut settings = state.db.get_settings().map_err(|e| e.to_string())?;
    if let Some(eng) = engine_override.filter(|s| !s.trim().is_empty()) {
        settings.llm_provider = eng;
    }

    let outcome = actions::extract_action_items(
        &detail,
        &settings,
        language_override.as_deref(),
        context_override.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())?;

    let mut added_count = 0usize;
    for payload in outcome.candidates {
        state
            .db
            .create_action_item(payload)
            .map_err(|e| e.to_string())?;
        added_count += 1;
    }

    let action_items = state
        .db
        .list_action_items(&meeting_id)
        .map_err(|e| e.to_string())?;

    Ok(ExtractActionsResponse {
        action_items,
        added_count,
        engine_used: outcome.engine_used,
        fallback_notice: outcome.fallback_notice,
    })
}

#[tauri::command]
fn split_action_item(
    state: State<'_, AppState>,
    action_item_id: String,
) -> Result<Vec<ActionItem>, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    state
        .db
        .split_action_item(&action_item_id, &settings.ui_language)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn merge_action_items(
    state: State<'_, AppState>,
    action_item_ids: Vec<String>,
) -> Result<Vec<ActionItem>, String> {
    state
        .db
        .merge_action_items(&action_item_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_action_item(
    state: State<'_, AppState>,
    payload: CreateActionItemPayload,
) -> Result<ActionItem, String> {
    state
        .db
        .create_action_item(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_action_item(
    state: State<'_, AppState>,
    payload: UpdateActionItemPayload,
) -> Result<ActionItem, String> {
    state
        .db
        .update_action_item(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_action_item(
    state: State<'_, AppState>,
    action_item_id: String,
) -> Result<(), String> {
    state
        .db
        .delete_action_item(&action_item_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn bulk_update_action_items(
    state: State<'_, AppState>,
    payload: BulkUpdateActionItemsPayload,
) -> Result<Vec<ActionItem>, String> {
    state
        .db
        .bulk_update_action_items(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn bulk_delete_action_items(
    state: State<'_, AppState>,
    meeting_id: String,
    action_item_ids: Vec<String>,
) -> Result<Vec<ActionItem>, String> {
    state
        .db
        .bulk_delete_action_items(&meeting_id, &action_item_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_ticket_providers(state: State<'_, AppState>) -> Vec<ProviderMetadata> {
    state.providers.list_metadata()
}

#[tauri::command]
fn list_provider_configs(state: State<'_, AppState>) -> Result<Vec<ProviderConfig>, String> {
    let saved = state.db.list_provider_configs().map_err(|e| e.to_string())?;
    let mut merged = Vec::new();
    for def in state.providers.default_configs() {
        if let Some(existing) = saved.iter().find(|c| c.provider_id == def.provider_id) {
            let mut c = existing.clone();
            if c.transport.trim().is_empty() {
                c.transport = def.transport;
            }
            if c.cli_command.trim().is_empty() {
                c.cli_command = def.cli_command;
            }
            if c.mcp_command.trim().is_empty() {
                c.mcp_command = def.mcp_command;
            }
            merged.push(c);
        } else {
            merged.push(def);
        }
    }
    Ok(merged)
}

#[tauri::command]
fn save_provider_config(
    state: State<'_, AppState>,
    config: ProviderConfig,
) -> Result<ProviderConfig, String> {
    state
        .db
        .save_provider_config(&config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_provider_connection(
    state: State<'_, AppState>,
    config: ProviderConfig,
) -> Result<ProviderConnectionInfo, String> {
    let provider = state
        .providers
        .get(&config.provider_id)
        .map_err(|e| e.to_string())?;
    provider
        .test_connection(&config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_provider_targets(
    state: State<'_, AppState>,
    provider_id: String,
    config_override: Option<ProviderConfig>,
) -> Result<Vec<ProviderTarget>, String> {
    let provider = state
        .providers
        .get(&provider_id)
        .map_err(|e| e.to_string())?;
    let config = match config_override {
        Some(c) => c,
        None => resolve_effective_provider_config(&state, &provider_id)?,
    };
    provider
        .list_targets(&config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_ticket_from_action_item(
    state: State<'_, AppState>,
    request: CreateTicketRequest,
) -> Result<ActionItem, String> {
    // Save any last-second review edits made in the ticket modal before creating
    let item = state
        .db
        .update_action_item(UpdateActionItemPayload {
            id: request.action_item_id.clone(),
            title: request.title.clone(),
            description: request.description.clone(),
            assignee: None,
            priority: request.priority.clone(),
            labels: request.labels.clone(),
            status: None,
        })
        .map_err(|e| e.to_string())?;

    let provider = state
        .providers
        .get(&request.provider_id)
        .map_err(|e| e.to_string())?;
    let config = resolve_effective_provider_config(&state, &request.provider_id)?;

    let target_id = if !request.target_id.trim().is_empty() {
        request.target_id.trim().to_string()
    } else {
        // Fallback to the conversation's linked repository/project if not explicitly passed
        let meeting = state
            .db
            .get_meeting_detail(&item.meeting_id)
            .map_err(|e| e.to_string())?
            .meeting;
        if meeting.project_provider == request.provider_id && !meeting.project_target_id.is_empty()
        {
            meeting.project_target_id
        } else {
            return Err("Selecciona el repositorio o proyecto destino antes de crear el ticket."
                .to_string());
        }
    };

    let draft = TicketDraft {
        title: item.title.clone(),
        description: item.description.clone(),
        target_id,
        priority: Some(item.priority.clone()),
        labels: item.labels.clone(),
        assignee_hint: if item.assignee.trim().is_empty() {
            None
        } else {
            Some(item.assignee.clone())
        },
    };

    let created = provider
        .create_ticket(&config, &draft)
        .await
        .map_err(|e| e.to_string())?;

    state
        .db
        .mark_action_item_ticket_created(
            &item.id,
            &created.provider_id,
            &created.target_id,
            &created.external_id,
            &created.external_url,
        )
        .map_err(|e| e.to_string())
}

fn resolve_effective_provider_config(
    state: &State<'_, AppState>,
    provider_id: &str,
) -> Result<ProviderConfig, String> {
    let provider = state
        .providers
        .get(provider_id)
        .map_err(|e| e.to_string())?;
    let def = provider.default_config();
    let saved = state.db.list_provider_configs().map_err(|e| e.to_string())?;
    if let Some(existing) = saved.into_iter().find(|c| c.provider_id == provider_id) {
        let mut c = existing;
        if c.transport.trim().is_empty() {
            c.transport = def.transport;
        }
        if c.cli_command.trim().is_empty() {
            c.cli_command = def.cli_command;
        }
        if c.mcp_command.trim().is_empty() {
            c.mcp_command = def.mcp_command;
        }
        Ok(c)
    } else {
        Ok(def)
    }
}

// =========================================================================
// Calendar Detection & Floating Auto-Dismiss Recording Prompt Commands
// =========================================================================

#[tauri::command]
fn get_calendar_status(state: State<'_, AppState>) -> CalendarStatus {
    let settings = state.db.get_settings().unwrap_or_default();
    state.calendar.status(&settings)
}

#[tauri::command]
async fn request_calendar_permission(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CalendarStatus, String> {
    let _perm = calendar::request_calendar_permission_async().await;
    let settings = state.db.get_settings().unwrap_or_default();
    let events = state.calendar.sync_events(&settings).await;
    let _ = app.emit("calendar:events-updated", &events);
    tray::refresh_tray_menu(&app);
    Ok(state.calendar.status(&settings))
}

#[tauri::command]
async fn list_upcoming_calendar_events(
    app: AppHandle,
    state: State<'_, AppState>,
    force_sync: Option<bool>,
) -> Result<Vec<CalendarEvent>, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let events = if force_sync.unwrap_or(false) {
        let evs = state.calendar.sync_events(&settings).await;
        tray::refresh_tray_menu(&app);
        evs
    } else {
        let cached = state.calendar.cached_events();
        if cached.is_empty() && settings.calendar_enabled {
            let evs = state.calendar.sync_events(&settings).await;
            tray::refresh_tray_menu(&app);
            evs
        } else {
            cached
        }
    };
    let now = Utc::now().timestamp();
    Ok(events
        .into_iter()
        .filter(|e| !e.is_all_day && e.end_epoch > now)
        .collect())
}

#[tauri::command]
fn get_active_meeting_prompt(state: State<'_, AppState>) -> Option<MeetingPromptPayload> {
    state.calendar.active_prompt()
}

#[tauri::command]
fn set_meeting_prompt_hovered(state: State<'_, AppState>, hovered: bool) {
    state.calendar.set_prompt_hovered(hovered);
}

#[tauri::command]
fn dismiss_meeting_prompt(app: AppHandle) {
    calendar::dismiss_meeting_prompt_inner(&app);
}

#[tauri::command]
fn accept_meeting_prompt(app: AppHandle, event: CalendarEvent) -> Result<String, String> {
    calendar::start_recording_calendar_event(&app, &event)
}

#[tauri::command]
fn trigger_test_meeting_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let is_en = settings.ui_language.eq_ignore_ascii_case("en");
    let now = Utc::now();
    let start = now + Duration::seconds(60);
    let end = start + Duration::minutes(30);
    let sample = CalendarEvent {
        id: format!("test-{}", now.timestamp()),
        title: if is_en {
            "Product Weekly Sync".to_string()
        } else {
            "Sync semanal de producto".to_string()
        },
        start_epoch: start.timestamp(),
        end_epoch: end.timestamp(),
        start_iso: start.to_rfc3339(),
        end_iso: end.to_rfc3339(),
        calendar_name: if is_en {
            "Calendar".to_string()
        } else {
            "Calendario".to_string()
        },
        location: "Google Meet".to_string(),
        meeting_url: Some("https://meet.google.com/demo-bran-flow".to_string()),
        platform: "google_meet".to_string(),
        attendees: vec!["Sofía".to_string(), "Mateo".to_string()],
        is_all_day: false,
        source: "macos_calendar".to_string(),
    };
    let timeout = settings.calendar_prompt_timeout_secs.clamp(10, 120);
    calendar::show_meeting_prompt(&app, sample, timeout, true)
}

#[tauri::command]
fn open_calendar_privacy_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn list_ai_cli_providers(
    state: State<'_, AppState>,
    settings_override: Option<AppSettings>,
) -> Result<Vec<AiCliProviderInfo>, String> {
    let settings = match settings_override {
        Some(s) => s,
        None => state.db.get_settings().unwrap_or_default(),
    };
    Ok(ai_runner::list_ai_cli_providers(&settings).await)
}

#[tauri::command]
async fn verify_ai_cli(
    provider_id: String,
    config: Option<AiCliConfig>,
) -> Result<AiCliVerifyResult, String> {
    let cfg = config.unwrap_or_default();
    Ok(ai_runner::verify_ai_cli(&provider_id, &cfg).await)
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("URL inválida".to_string());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("No se pudo resolver el directorio de datos de la app");
            std::fs::create_dir_all(&app_data_dir)?;
            init_file_logger(&app_data_dir);

            // Seamlessly migrate existing local data & downloaded Whisper models from legacy CallNotes dir if present
            migrate_legacy_data_dir(&app_data_dir);

            let db_path = app_data_dir.join("branflow.sqlite");
            let models_dir = app_data_dir.join("models");
            let recordings_dir = app_data_dir.join("recordings");
            std::fs::create_dir_all(&models_dir)?;
            std::fs::create_dir_all(&recordings_dir)?;

            let db = Arc::new(Database::open(&db_path)?);
            if let Ok(recovered) = db.recover_stale_recordings() {
                if recovered > 0 {
                    log::info!(
                        "Recuperadas {} grabaciones que quedaron abiertas tras cierre anterior",
                        recovered
                    );
                }
            }
            let recorder = Arc::new(RecordingManager::new());
            let whisper = Arc::new(WhisperEngine::new());
            let providers = Arc::new(ProviderRegistry::with_defaults());
            let calendar = Arc::new(CalendarManager::new());

            // Silently fetch tiny (~885 KB) Silero VAD model in background so Whisper strips non-speech cleanly
            let bg_models_dir = models_dir.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = ensure_silero_vad_model(bg_models_dir).await {
                    log::warn!("Silero VAD no disponible todavia (se reintentara): {}", e);
                }
            });

            app.manage(AppState {
                db,
                recorder,
                whisper,
                providers,
                calendar,
                should_quit: AtomicBool::new(false),
                models_dir,
                recordings_dir,
                db_path,
            });

            tray::setup_tray(app.handle())?;
            calendar::spawn_calendar_monitor(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let state = window.state::<AppState>();
                    let should_quit = state.should_quit.load(Ordering::SeqCst);
                    let close_to_tray = state
                        .db
                        .get_settings()
                        .map(|s| s.close_to_tray)
                        .unwrap_or(true);
                    if !should_quit && close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                } else if window.label() == calendar::PROMPT_WINDOW_LABEL {
                    api.prevent_close();
                    calendar::dismiss_meeting_prompt_inner(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_meetings,
            list_folders,
            create_meeting,
            get_meeting_detail,
            update_meeting,
            delete_meeting,
            rename_speaker,
            merge_speakers,
            reassign_segment_speaker,
            update_segment_text,
            delete_transcript_segment,
            list_templates,
            get_settings,
            save_settings,
            list_audio_devices,
            list_active_call_apps,
            get_system_diagnostics,
            list_whisper_models,
            download_model,
            get_recording_status,
            start_recording,
            toggle_pause_recording,
            toggle_mic_mute,
            stop_recording,
            get_user_voice_profile,
            enroll_user_voiceprint,
            clear_user_voice_profile,
            import_and_transcribe_audio,
            cleanup_transcript,
            undo_transcript_cleanup,
            has_transcript_undo_snapshot,
            get_original_transcript,
            restore_original_segment,
            enhance_notes,
            ask_meeting,
            export_meeting_markdown,
            extract_action_items,
            split_action_item,
            merge_action_items,
            create_action_item,
            update_action_item,
            delete_action_item,
            bulk_update_action_items,
            bulk_delete_action_items,
            list_ticket_providers,
            list_provider_configs,
            save_provider_config,
            test_provider_connection,
            list_provider_targets,
            create_ticket_from_action_item,
            get_calendar_status,
            request_calendar_permission,
            list_upcoming_calendar_events,
            get_active_meeting_prompt,
            set_meeting_prompt_hovered,
            dismiss_meeting_prompt,
            accept_meeting_prompt,
            trigger_test_meeting_prompt,
            open_calendar_privacy_settings,
            list_ai_cli_providers,
            verify_ai_cli,
            open_external_url
        ])
        .build(tauri::generate_context!())
        .expect("Error al iniciar BranFlow")
        .run(|app_handle, event| match event {
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => {
                tray::show_main_window(app_handle);
            }
            RunEvent::ExitRequested { .. } | RunEvent::Exit => {
                // Ensure Cmd+Q or Dock Quit cleanly flushes buffered utterances & releases Metal resources
                let state = app_handle.state::<AppState>();
                if state.recorder.status().is_recording {
                    log::info!("Flushing active recording before exit...");
                    let _ = state.recorder.stop(&state.db);
                }
                state.whisper.unload();
            }
            _ => {}
        });
}

struct FileLogger {
    file: Mutex<std::fs::File>,
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{}] {:<5} [{}] {}\n",
            Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            record.level(),
            record.target(),
            record.args()
        );
        #[cfg(debug_assertions)]
        eprint!("{}", line);
        if let Ok(mut f) = self.file.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

fn init_file_logger(app_data_dir: &std::path::Path) {
    let log_path = app_data_dir.join("branflow.log");
    // Truncate if log grew beyond 2 MB across sessions
    let truncate = log_path
        .metadata()
        .map(|m| m.len() > 2 * 1024 * 1024)
        .unwrap_or(false);
    let file_res = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!truncate)
        .truncate(truncate)
        .open(&log_path);

    if let Ok(file) = file_res {
        let logger: &'static FileLogger = Box::leak(Box::new(FileLogger {
            file: Mutex::new(file),
        }));
        if log::set_logger(logger).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
}

fn migrate_legacy_data_dir(new_dir: &std::path::Path) {
    let new_db = new_dir.join("branflow.sqlite");
    if new_db.exists() {
        return;
    }
    let Some(parent) = new_dir.parent() else {
        return;
    };
    let legacy_dir = parent.join("com.callnotes.app");
    let legacy_db = legacy_dir.join("callnotes.sqlite");
    if !legacy_db.exists() {
        return;
    }

    let _ = std::fs::copy(&legacy_db, &new_db);
    for suffix in ["-wal", "-shm"] {
        let src = legacy_dir.join(format!("callnotes.sqlite{}", suffix));
        let dst = new_dir.join(format!("branflow.sqlite{}", suffix));
        if src.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }

    for subdir in ["models", "recordings"] {
        let src_dir = legacy_dir.join(subdir);
        let dst_dir = new_dir.join(subdir);
        if src_dir.exists() {
            let _ = std::fs::create_dir_all(&dst_dir);
            if let Ok(entries) = std::fs::read_dir(&src_dir) {
                for entry in entries.flatten() {
                    let src_path = entry.path();
                    if src_path.is_file() {
                        let dst_path = dst_dir.join(entry.file_name());
                        if !dst_path.exists() {
                            // Try hardlink/rename first (instant for large Whisper models), fallback to copy
                            if std::fs::hard_link(&src_path, &dst_path).is_err() {
                                let _ = std::fs::copy(&src_path, &dst_path);
                            }
                        }
                    }
                }
            }
        }
    }
}
