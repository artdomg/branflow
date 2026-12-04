mod actions;
mod audio;
mod db;
mod diarization;
mod enhance;
mod integrations;
mod models;
mod recording;
mod transcribe;

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::Database;
use crate::diarization::{split_audio_into_utterances, DiarizationMatch, OnlineDiarizer, SpeakerCluster};
use crate::integrations::{
    ProviderConfig, ProviderConnectionInfo, ProviderMetadata, ProviderRegistry, ProviderTarget,
    TicketDraft,
};
use crate::models::{
    ActionItem, ActiveCallApp, AppSettings, AudioDeviceInfo, ChatMessage, CreateActionItemPayload,
    CreateTicketRequest, Meeting, MeetingDetail, MeetingSummary, NoteTemplate, RecordingStatus,
    UpdateActionItemPayload, UpdateMeetingPayload, WhisperModelInfo,
};
use crate::recording::RecordingManager;
use crate::transcribe::{
    available_models, download_whisper_model, resolve_active_model_path, SharedWhisperEngine,
    WhisperEngine,
};

pub struct AppState {
    pub db: Arc<Database>,
    pub recorder: Arc<RecordingManager>,
    pub whisper: SharedWhisperEngine,
    pub providers: Arc<ProviderRegistry>,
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
fn list_templates(state: State<'_, AppState>) -> Result<Vec<NoteTemplate>, String> {
    state.db.list_templates().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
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
        "micPermission": audio::mic_permission_status(),
        "dbPath": state.db_path.to_string_lossy(),
        "modelsDir": state.models_dir.to_string_lossy(),
        "whisperReady": model_ready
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
    state
        .recorder
        .start(
            app,
            state.db.clone(),
            state.whisper.clone(),
            state.models_dir.clone(),
            state.recordings_dir.clone(),
            meeting_id,
            target_process_object_id.unwrap_or(0),
            settings,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_pause_recording(state: State<'_, AppState>) -> Result<RecordingStatus, String> {
    state.recorder.toggle_pause().map_err(|e| e.to_string())
}

#[tauri::command]
fn stop_recording(state: State<'_, AppState>) -> Result<RecordingStatus, String> {
    state.recorder.stop(&state.db).map_err(|e| e.to_string())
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

            if let Ok(Some(text)) =
                whisper.transcribe_chunk(&model_path, &chunk.samples, &effective_language)
            {
                let seg = db.insert_transcript_segment(
                    &mid,
                    &speaker_id,
                    "system",
                    chunk.start_ms,
                    chunk.end_ms,
                    &text,
                    0.95,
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
) -> Result<Vec<ActionItem>, String> {
    let detail = state
        .db
        .get_meeting_detail(&meeting_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;

    let extracted = actions::extract_action_items(&detail, &settings)
        .await
        .map_err(|e| e.to_string())?;

    for payload in extracted {
        state
            .db
            .create_action_item(payload)
            .map_err(|e| e.to_string())?;
    }

    state
        .db
        .list_action_items(&meeting_id)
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
fn list_ticket_providers(state: State<'_, AppState>) -> Vec<ProviderMetadata> {
    state.providers.list_metadata()
}

#[tauri::command]
fn list_provider_configs(state: State<'_, AppState>) -> Result<Vec<ProviderConfig>, String> {
    state.db.list_provider_configs().map_err(|e| e.to_string())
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
        None => state
            .db
            .get_provider_config(&provider_id)
            .map_err(|e| e.to_string())?,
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
    let config = state
        .db
        .get_provider_config(&request.provider_id)
        .map_err(|e| e.to_string())?;

    let target_id = if !request.target_id.trim().is_empty() {
        request.target_id.trim().to_string()
    } else {
        config.default_target_id.trim().to_string()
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
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("No se pudo resolver el directorio de datos de la app");
            std::fs::create_dir_all(&app_data_dir)?;

            // Seamlessly migrate existing local data & downloaded Whisper models from legacy CallNotes dir if present
            migrate_legacy_data_dir(&app_data_dir);

            let db_path = app_data_dir.join("branflow.sqlite");
            let models_dir = app_data_dir.join("models");
            let recordings_dir = app_data_dir.join("recordings");
            std::fs::create_dir_all(&models_dir)?;
            std::fs::create_dir_all(&recordings_dir)?;

            let db = Arc::new(Database::open(&db_path)?);
            let recorder = Arc::new(RecordingManager::new());
            let whisper = Arc::new(WhisperEngine::new());
            let providers = Arc::new(ProviderRegistry::with_defaults());

            app.manage(AppState {
                db,
                recorder,
                whisper,
                providers,
                models_dir,
                recordings_dir,
                db_path,
            });

            Ok(())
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
            stop_recording,
            import_and_transcribe_audio,
            enhance_notes,
            ask_meeting,
            export_meeting_markdown,
            extract_action_items,
            create_action_item,
            update_action_item,
            delete_action_item,
            list_ticket_providers,
            list_provider_configs,
            save_provider_config,
            test_provider_connection,
            list_provider_targets,
            create_ticket_from_action_item,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("Error al iniciar BranFlow");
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
