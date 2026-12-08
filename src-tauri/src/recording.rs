use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use chrono::Utc;
use tauri::{AppHandle, Emitter};

use crate::audio::{
    self, compute_rms, AudioPacket, AudioSource, MicCapture, StreamingResampler, SystemAudioTap,
    TARGET_SAMPLE_RATE,
};
use crate::db::Database;
use crate::diarization::{
    compute_active_rms, extract_voice_fingerprint, verify_speaker_voiceprint, DiarizationMatch,
    OnlineDiarizer, SpeakerCluster, SpeechChunk, UtteranceSegmenter,
};
use crate::models::{
    AppSettings, AudioLevelsEvent, RecordingStatus, UserVoiceProfile, UserVoiceProfileSummary,
    VoiceprintEnrollProgress,
};
use crate::transcribe::{
    build_whisper_prompt, deduplicate_overlap_prefix, resolve_active_model_path,
    resolve_silero_vad_path, SharedWhisperEngine,
};

struct WorkerJob {
    source: AudioSource,
    chunk: SpeechChunk,
}

struct PendingGuard(Arc<AtomicU32>);

impl Drop for PendingGuard {
    fn drop(&mut self) {
        let _ = self
            .0
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_sub(1))
            });
    }
}

struct ActiveSession {
    meeting_id: String,
    started_instant: Instant,
    paused_accum_secs: f64,
    pause_started: Option<Instant>,
    paused_flag: Arc<AtomicBool>,
    mic_muted_flag: Arc<AtomicBool>,
    filtered_mic_count: Arc<AtomicU32>,
    pending_chunks: Arc<AtomicU32>,
    stop_flag: Arc<AtomicBool>,
    active_language: Arc<Mutex<String>>,
    system_audio_active: Arc<AtomicBool>,
    mic_active: Arc<AtomicBool>,
    whisper_ready: bool,
    live_warning: Arc<Mutex<Option<String>>>,
    audio_path: Option<String>,
    coordinator_thread: Option<JoinHandle<()>>,
    worker_thread: Option<JoinHandle<()>>,
}

pub struct RecordingManager {
    active: Mutex<Option<ActiveSession>>,
}

impl RecordingManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }

    pub fn status(&self) -> RecordingStatus {
        let guard = self.active.lock().unwrap();
        if let Some(session) = guard.as_ref() {
            let is_paused = session.paused_flag.load(Ordering::Relaxed);
            let mic_muted = session.mic_muted_flag.load(Ordering::Relaxed);
            let filtered_mic_count = session.filtered_mic_count.load(Ordering::Relaxed);
            let pending_chunks = session.pending_chunks.load(Ordering::Relaxed);
            let elapsed = compute_elapsed(session);
            let warning = session.live_warning.lock().unwrap().clone();
            RecordingStatus {
                is_recording: true,
                is_paused,
                mic_muted,
                filtered_mic_count,
                meeting_id: Some(session.meeting_id.clone()),
                elapsed_secs: elapsed,
                system_audio_active: session.system_audio_active.load(Ordering::Relaxed),
                mic_active: session.mic_active.load(Ordering::Relaxed),
                whisper_ready: session.whisper_ready,
                pending_chunks,
                warning,
            }
        } else {
            RecordingStatus {
                is_recording: false,
                is_paused: false,
                mic_muted: false,
                filtered_mic_count: 0,
                meeting_id: None,
                elapsed_secs: 0.0,
                system_audio_active: false,
                mic_active: false,
                whisper_ready: true,
                pending_chunks: 0,
                warning: None,
            }
        }
    }

    pub fn start(
        &self,
        app: AppHandle,
        db: Arc<Database>,
        whisper: SharedWhisperEngine,
        models_dir: PathBuf,
        recordings_dir: PathBuf,
        meeting_id: String,
        target_process_object_id: u32,
        settings: AppSettings,
    ) -> Result<RecordingStatus> {
        // Stop any previous session cleanly
        let _ = self.stop(&db);

        let (packet_tx, packet_rx): (Sender<AudioPacket>, Receiver<AudioPacket>) = mpsc::channel();
        let mut warnings: Vec<String> = Vec::new();

        // Trigger macOS mic permission prompt if not yet determined
        if settings.capture_microphone && audio::mic_permission_status() == "not_determined" {
            let _ = audio::ensure_mic_permission_requested();
        }

        // 1. Start Microphone capture (Local user "Tu")
        let mic_capture = if settings.capture_microphone {
            match MicCapture::start(settings.mic_device_name.as_deref(), packet_tx.clone()) {
                Ok(cap) => Some(cap),
                Err(e) => {
                    log::warn!("No se pudo iniciar MicCapture: {}", e);
                    warnings.push(format!("warning:mic_start_error::{}", e));
                    None
                }
            }
        } else {
            None
        };

        // 2. Start macOS Core Audio Process Tap (System audio without bot)
        let system_tap = if settings.capture_system_audio {
            match SystemAudioTap::start(target_process_object_id, packet_tx.clone()) {
                Ok(tap) => Some(tap),
                Err(e) => {
                    log::warn!("No se pudo iniciar SystemAudioTap: {}", e);
                    warnings.push(format!("warning:system_audio_start_error::{}", e));
                    None
                }
            }
        } else {
            None
        };

        if mic_capture.is_none() && system_tap.is_none() {
            return Err(anyhow!(
                "No se pudo iniciar ninguna fuente de audio. {}",
                warnings.join(" | ")
            ));
        }

        let initial_model_path = resolve_active_model_path(&models_dir, &settings);
        let whisper_ready = initial_model_path.is_some();
        if !whisper_ready {
            warnings.push("warning:no_whisper_model".to_string());
        }

        // Optional local WAV recording
        let audio_path = if settings.save_audio_wav {
            let _ = std::fs::create_dir_all(&recordings_dir);
            Some(
                recordings_dir
                    .join(format!("{}.wav", meeting_id))
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        };

        // Mark meeting recording in SQLite
        db.set_meeting_recording_state(&meeting_id, "recording", None, audio_path.as_deref())?;

        // Load existing meeting speakers & duration offset for seamless resume
        let detail = db.get_meeting_detail(&meeting_id)?;
        let initial_offset_ms = (detail.meeting.duration_secs * 1000.0) as i64;
        let local_user_speaker =
            db.get_local_user_speaker(&meeting_id, &settings.user_display_name)?;
        let existing_remote = db
            .load_remote_speaker_centroids(&meeting_id)?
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

        let stop_flag = Arc::new(AtomicBool::new(false));
        let paused_flag = Arc::new(AtomicBool::new(false));
        let mic_muted_flag = Arc::new(AtomicBool::new(false));
        let filtered_mic_count = Arc::new(AtomicU32::new(0));
        let pending_chunks = Arc::new(AtomicU32::new(0));
        let system_audio_active = Arc::new(AtomicBool::new(system_tap.is_some()));
        let mic_active = Arc::new(AtomicBool::new(mic_capture.is_some()));
        let active_mic_name = Arc::new(Mutex::new(
            mic_capture.as_ref().map(|m| m.device_name().to_string()),
        ));

        let initial_warning = if warnings.is_empty() {
            None
        } else {
            Some(warnings.join(" · "))
        };
        let live_warning = Arc::new(Mutex::new(initial_warning));

        let (job_tx, job_rx): (Sender<WorkerJob>, Receiver<WorkerJob>) = mpsc::channel();

        // Worker thread: Proximity & Voiceprint verification + Diarization + Silero VAD + Whisper + SQLite
        let worker_app = app.clone();
        let worker_db = db.clone();
        let worker_whisper = whisper.clone();
        let worker_meeting_id = meeting_id.clone();
        let worker_models_dir = models_dir.clone();
        let worker_settings = settings.clone();
        let effective_language = if !detail.meeting.language.trim().is_empty() {
            detail.meeting.language.clone()
        } else {
            settings.language.clone()
        };
        let active_language = Arc::new(Mutex::new(effective_language));
        let worker_language = active_language.clone();
        let worker_sensitivity = settings.diarization_sensitivity;
        let worker_voice_filter_enabled = settings.voice_filter_enabled;
        let worker_voice_strictness = settings.voice_filter_strictness;
        let worker_proximity_gate = settings.mic_proximity_gate.clamp(0.0, 0.08);
        let worker_voice_profile = if worker_voice_filter_enabled {
            db.get_user_voice_profile().ok().flatten()
        } else {
            None
        };
        let worker_filtered_count = filtered_mic_count.clone();
        let worker_pending = pending_chunks.clone();
        let worker_active_mic_name = active_mic_name.clone();
        let worker_live_warning = live_warning.clone();
        let worker_meeting_title = detail.meeting.title.clone();
        let worker_custom_vocab = settings.custom_vocabulary.clone();
        let initial_sys_tail: String = detail
            .segments
            .iter()
            .rev()
            .filter(|s| s.source == "system" && s.confidence >= 0.62)
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let initial_mic_tail: String = detail
            .segments
            .iter()
            .rev()
            .filter(|s| s.source == "mic" && s.confidence >= 0.62)
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let local_speaker_id = local_user_speaker.id.clone();

        let worker_thread = thread::spawn(move || {
            let mut diarizer = OnlineDiarizer::new(existing_remote, worker_sensitivity);
            let mut sys_recent_tail = initial_sys_tail;
            let mut mic_recent_tail = initial_mic_tail;
            let mut prev_sys_end_ms: i64 = 0;
            let mut prev_sys_text = String::new();
            let mut prev_mic_end_ms: i64 = 0;
            let mut prev_mic_text = String::new();
            let mut model_path = initial_model_path;
            let mut voiceprint_bypassed = false;
            let mut consecutive_vp_rejects: u32 = 0;
            let mut accepted_mic_chunks: u32 = 0;
            let mut whisper_error_count: u32 = 0;

            while let Ok(job) = job_rx.recv() {
                let _pending_guard = PendingGuard(worker_pending.clone());
                let start_ms = initial_offset_ms + job.chunk.start_ms;
                let end_ms = initial_offset_ms + job.chunk.end_ms;

                // Utterance-level proximity gate + personal voiceprint gate for local microphone
                if matches!(job.source, AudioSource::Mic) {
                    if worker_proximity_gate > 0.001 {
                        let active_rms = compute_active_rms(&job.chunk.samples);
                        if active_rms < worker_proximity_gate {
                            log::debug!(
                                "Filtered quiet/distant mic utterance (active_rms={:.4} < gate={:.4})",
                                active_rms,
                                worker_proximity_gate
                            );
                            worker_filtered_count.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }

                    if !voiceprint_bypassed {
                        if let Some(ref profile) = worker_voice_profile {
                            let cur_mic = worker_active_mic_name.lock().unwrap().clone();
                            let check = verify_speaker_voiceprint(
                                &job.chunk.samples,
                                profile,
                                worker_voice_strictness,
                                cur_mic.as_deref(),
                            );
                            if !check.matched {
                                consecutive_vp_rejects += 1;
                                log::debug!(
                                    "Voiceprint reject #{} (score={:.3}, rms={:.4}, mic={:?})",
                                    consecutive_vp_rejects,
                                    check.score,
                                    check.chunk_rms,
                                    cur_mic
                                );

                                // Safety valve: if 5 consecutive mic utterances are rejected with 0 accepted,
                                // the user almost certainly switched microphones (e.g. AirPods vs MacBook mic).
                                // Relax the filter for this session and notify instead of dropping 100% of their voice!
                                if accepted_mic_chunks == 0 && consecutive_vp_rejects >= 5 {
                                    voiceprint_bypassed = true;
                                    let code = "warning:voiceprint_relaxed".to_string();
                                    log::warn!("Voiceprint auto-relaxed after 5 consecutive rejections");
                                    set_live_warning(&worker_app, &worker_live_warning, code);
                                    // Proceed to transcribe this chunk rather than dropping it
                                } else {
                                    worker_filtered_count.fetch_add(1, Ordering::Relaxed);
                                    continue;
                                }
                            } else {
                                consecutive_vp_rejects = 0;
                                accepted_mic_chunks += 1;
                            }
                        }
                    }
                }

                // Determine speaker ID
                let speaker_id = match job.source {
                    AudioSource::Mic => local_speaker_id.clone(),
                    AudioSource::System => match diarizer.identify(&job.chunk.samples) {
                        DiarizationMatch::Existing {
                            speaker_id,
                            updated_centroid,
                            updated_pitch_hz,
                            sample_count,
                            ..
                        } => {
                            let _ = worker_db.update_speaker_centroid(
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
                        } => match worker_db.create_remote_speaker(
                            &worker_meeting_id,
                            &suggested_label,
                            &suggested_color,
                            &centroid,
                            pitch_hz,
                        ) {
                            Ok(created) => {
                                diarizer.register_created_speaker(
                                    created.id.clone(),
                                    created.label.clone(),
                                    created.color.clone(),
                                    centroid,
                                    pitch_hz,
                                );
                                let _ = worker_app
                                    .emit("meeting:speakers-updated", &worker_meeting_id);
                                created.id
                            }
                            Err(e) => {
                                log::error!("Error creando hablante remoto: {}", e);
                                continue;
                            }
                        },
                    },
                };

                // Re-resolve model path if user downloaded one after starting recording
                if model_path.is_none() {
                    model_path = resolve_active_model_path(&worker_models_dir, &worker_settings);
                }
                let Some(ref m_path) = model_path else {
                    continue;
                };

                let vad_path = resolve_silero_vad_path(&worker_models_dir);
                let current_lang = worker_language.lock().unwrap().clone();
                let recent_tail = match job.source {
                    AudioSource::Mic => &mic_recent_tail,
                    AudioSource::System => &sys_recent_tail,
                };
                let prompt = build_whisper_prompt(
                    &worker_meeting_title,
                    &worker_custom_vocab,
                    recent_tail,
                );
                let prompt_opt = if prompt.is_empty() {
                    None
                } else {
                    Some(prompt.as_str())
                };

                match worker_whisper.transcribe_chunk(
                    m_path,
                    vad_path.as_deref(),
                    &job.chunk.samples,
                    &current_lang,
                    prompt_opt,
                ) {
                    Ok(Some((raw_text, confidence))) => {
                        // Reconcile 400ms hard-split audio overlap so boundary words and talk time aren't doubled
                        let (prev_end_ms, prev_text) = match job.source {
                            AudioSource::Mic => (&mut prev_mic_end_ms, &mut prev_mic_text),
                            AudioSource::System => (&mut prev_sys_end_ms, &mut prev_sys_text),
                        };
                        let (effective_start_ms, text) =
                            if *prev_end_ms > 0 && start_ms < *prev_end_ms {
                                let deduped = deduplicate_overlap_prefix(prev_text, &raw_text);
                                (*prev_end_ms, deduped)
                            } else {
                                (start_ms, raw_text)
                            };
                        let effective_end_ms = end_ms.max(effective_start_ms + 300);
                        if text.is_empty() {
                            *prev_end_ms = (*prev_end_ms).max(effective_end_ms);
                            continue;
                        }

                        match worker_db.insert_transcript_segment(
                            &worker_meeting_id,
                            &speaker_id,
                            job.source.as_str(),
                            effective_start_ms,
                            effective_end_ms,
                            &text,
                            confidence,
                        ) {
                            Ok(seg) => {
                                *prev_end_ms = (*prev_end_ms).max(effective_end_ms);
                                *prev_text = text.clone();

                                // Only feed high-confidence turns into next chunk prompt to avoid snowballing errors
                                if confidence >= 0.62 {
                                    let tail_ref = match job.source {
                                        AudioSource::Mic => &mut mic_recent_tail,
                                        AudioSource::System => &mut sys_recent_tail,
                                    };
                                    if !tail_ref.is_empty() {
                                        tail_ref.push(' ');
                                    }
                                    tail_ref.push_str(&text);
                                    let chars: Vec<char> = tail_ref.chars().collect();
                                    if chars.len() > 140 {
                                        *tail_ref = chars[chars.len() - 140..].iter().collect();
                                    }
                                }
                                let _ = worker_app.emit("transcript:segment", &seg);
                            }
                            Err(e) => {
                                log::error!("Error guardando segmento en SQLite: {}", e);
                                set_live_warning(
                                    &worker_app,
                                    &worker_live_warning,
                                    format!("warning:save_segment_error::{}", e),
                                );
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        whisper_error_count += 1;
                        log::error!("Error en transcripcion Whisper (#{}): {}", whisper_error_count, e);
                        if whisper_error_count == 1 || whisper_error_count % 5 == 0 {
                            set_live_warning(
                                &worker_app,
                                &worker_live_warning,
                                format!("warning:whisper_error::{}", e),
                            );
                        }
                    }
                }
            }
        });

        // Coordinator thread: receives raw dual-channel packets, resamples with anti-aliased
        // polyphase sinc resamplers, monitors device/rate switches & auto-reconnects, runs VAD,
        // emits live audio levels, and writes optional WAV.
        let coord_app = app.clone();
        let coord_meeting_id = meeting_id.clone();
        let coord_stop = stop_flag.clone();
        let coord_paused = paused_flag.clone();
        let coord_mic_muted = mic_muted_flag.clone();
        let coord_filtered_count = filtered_mic_count.clone();
        let coord_pending = pending_chunks.clone();
        let coord_sys_active = system_audio_active.clone();
        let coord_mic_active = mic_active.clone();
        let coord_active_mic_name = active_mic_name.clone();
        let coord_live_warning = live_warning.clone();
        let coord_audio_path = audio_path.clone();
        let initial_elapsed_secs = detail.meeting.duration_secs;
        let want_system_audio = settings.capture_system_audio;
        let want_mic = settings.capture_microphone;
        let preferred_mic_name = settings.mic_device_name.clone();

        let coordinator_thread = thread::spawn(move || {
            let mut mic_capture = mic_capture;
            let mut system_tap = system_tap;
            let mut mic_resampler = StreamingResampler::new(TARGET_SAMPLE_RATE as f64);
            let mut sys_resampler = StreamingResampler::new(TARGET_SAMPLE_RATE as f64);
            let mut mic_seg = UtteranceSegmenter::new();
            let mut sys_seg = UtteranceSegmenter::new();

            let mut recent_system_rms: f32 = 0.0;
            let mut recent_mic_rms: f32 = 0.0;
            let mut was_mic_muted = false;
            let mut last_sys_peak_at = Instant::now() - Duration::from_secs(10);
            let mut last_level_emit = Instant::now();
            let mut last_health_check = Instant::now();
            let session_start = Instant::now();

            let mut is_headphones = audio::is_default_output_headphones();
            let mut last_input_sig = audio::default_input_device_signature();
            let mut last_sys_cb_count: u64 = system_tap
                .as_ref()
                .map(|t| t.callback_count())
                .unwrap_or(0);
            let mut sys_stall_secs: u32 = 0;
            let mut sys_retry_after = Instant::now();
            let mut sys_backoff_secs: u64 = 1;
            let mut mic_retry_after = Instant::now();
            let mut mic_backoff_secs: u64 = 1;

            // Detect TCC-blocked silent microphone (exact bit-zero samples after 200+ callbacks)
            let mut mic_unmuted_packets: u64 = 0;
            let mut mic_nonzero_seen = false;
            let mut mic_zero_warned = false;
            let mut worker_dead_warned = false;

            let mut wav_writer = coord_audio_path.as_ref().and_then(|p| {
                let spec = hound::WavSpec {
                    channels: 1,
                    sample_rate: TARGET_SAMPLE_RATE,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                };
                hound::WavWriter::create(p, spec).ok()
            });

            let send_job = |job_tx: &Sender<WorkerJob>,
                            pending: &Arc<AtomicU32>,
                            source: AudioSource,
                            chunk: SpeechChunk,
                            dead_warned: &mut bool| {
                pending.fetch_add(1, Ordering::Relaxed);
                if job_tx.send(WorkerJob { source, chunk }).is_err() {
                    let _ = pending.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                        Some(v.saturating_sub(1))
                    });
                    if !*dead_warned {
                        *dead_warned = true;
                        log::error!("El hilo de transcripcion se detuvo inesperadamente.");
                        set_live_warning(
                            &coord_app,
                            &coord_live_warning,
                            "warning:worker_stopped".to_string(),
                        );
                    }
                }
            };

            while !coord_stop.load(Ordering::Relaxed) {
                match packet_rx.recv_timeout(Duration::from_millis(60)) {
                    Ok(pkt) => {
                        if coord_paused.load(Ordering::Relaxed) {
                            continue;
                        }

                        let mic_muted_now = coord_mic_muted.load(Ordering::Relaxed);
                        if mic_muted_now && !was_mic_muted {
                            if let Some(chunk) = mic_seg.flush() {
                                send_job(
                                    &job_tx,
                                    &coord_pending,
                                    AudioSource::Mic,
                                    chunk,
                                    &mut worker_dead_warned,
                                );
                            }
                        }
                        was_mic_muted = mic_muted_now;

                        match pkt.source {
                            AudioSource::System => {
                                let samples_16k = sys_resampler.push(&pkt.samples, pkt.sample_rate);
                                if samples_16k.is_empty() {
                                    continue;
                                }
                                if let Some(writer) = wav_writer.as_mut() {
                                    for &s in &samples_16k {
                                        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                                        let _ = writer.write_sample(clamped);
                                    }
                                }
                                let rms = compute_rms(&samples_16k);
                                recent_system_rms = recent_system_rms * 0.55 + rms * 0.45;
                                if rms > 0.014 {
                                    last_sys_peak_at = Instant::now();
                                }
                                let chunks = sys_seg.push(&samples_16k, false);
                                for chunk in chunks {
                                    send_job(
                                        &job_tx,
                                        &coord_pending,
                                        AudioSource::System,
                                        chunk,
                                        &mut worker_dead_warned,
                                    );
                                }
                            }
                            AudioSource::Mic => {
                                let samples_16k = mic_resampler.push(&pkt.samples, pkt.sample_rate);
                                if samples_16k.is_empty() {
                                    continue;
                                }
                                if mic_muted_now {
                                    recent_mic_rms = 0.0;
                                    let _ = mic_seg.push(&samples_16k, true);
                                    continue;
                                }

                                mic_unmuted_packets += 1;
                                if !mic_nonzero_seen
                                    && samples_16k.iter().any(|&s| s.abs() > 1e-7)
                                {
                                    mic_nonzero_seen = true;
                                } else if !mic_nonzero_seen
                                    && !mic_zero_warned
                                    && mic_unmuted_packets >= 220
                                {
                                    mic_zero_warned = true;
                                    log::warn!("Microphone streaming exact zeros (possible TCC block)");
                                    set_live_warning(
                                        &coord_app,
                                        &coord_live_warning,
                                        "warning:mic_silent_tcc".to_string(),
                                    );
                                }

                                if let Some(writer) = wav_writer.as_mut() {
                                    for &s in &samples_16k {
                                        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                                        let _ = writer.write_sample(clamped);
                                    }
                                }

                                let rms = compute_rms(&samples_16k);
                                recent_mic_rms = recent_mic_rms * 0.55 + rms * 0.45;

                                // Acoustic echo/bleed suppression:
                                // Completely bypassed when wearing headphones/AirPods (no acoustic speaker bleed).
                                // When on built-in speakers, only gate faint bleed before speech starts so the
                                // user's voice is never chopped when talking over remote participants.
                                let sys_recently_active =
                                    last_sys_peak_at.elapsed() < Duration::from_millis(160);
                                let likely_echo_bleed = !is_headphones
                                    && sys_recently_active
                                    && !mic_seg.is_in_speech()
                                    && recent_system_rms > 0.035
                                    && rms < recent_system_rms * 0.35
                                    && rms < 0.025;

                                let chunks = mic_seg.push(&samples_16k, likely_echo_bleed);
                                for chunk in chunks {
                                    send_job(
                                        &job_tx,
                                        &coord_pending,
                                        AudioSource::Mic,
                                        chunk,
                                        &mut worker_dead_warned,
                                    );
                                }
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        recent_mic_rms *= 0.7;
                        recent_system_rms *= 0.7;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        break;
                    }
                }

                // Periodic self-healing check (~1s): recover System Tap or Mic after AirPods / device switch
                if last_health_check.elapsed() >= Duration::from_secs(1) {
                    last_health_check = Instant::now();
                    is_headphones = audio::is_default_output_headphones();

                    // 1. Check System Audio Tap health, output device change, or transient absent handle (with backoff)
                    if want_system_audio {
                        let mut restart_sys = false;
                        if let Some(ref tap) = system_tap {
                            if tap.needs_restart() {
                                log::info!("SystemAudioTap detecto cambio de salida; reconectando...");
                                restart_sys = true;
                            } else {
                                let cb = tap.callback_count();
                                if cb == last_sys_cb_count && cb > 0 {
                                    sys_stall_secs += 1;
                                    if sys_stall_secs >= 6 {
                                        log::warn!("SystemAudioTap sin callbacks por 6s; reiniciando...");
                                        restart_sys = true;
                                    }
                                } else {
                                    last_sys_cb_count = cb;
                                    sys_stall_secs = 0;
                                }
                            }
                        } else if Instant::now() >= sys_retry_after {
                            log::info!("Reintentando reconectar SystemAudioTap...");
                            restart_sys = true;
                        }
                        if restart_sys {
                            if let Some(chunk) = sys_seg.flush() {
                                send_job(
                                    &job_tx,
                                    &coord_pending,
                                    AudioSource::System,
                                    chunk,
                                    &mut worker_dead_warned,
                                );
                            }
                            drop(system_tap.take());
                            sys_stall_secs = 0;
                            last_sys_cb_count = 0;
                            match SystemAudioTap::start(target_process_object_id, packet_tx.clone())
                            {
                                Ok(new_tap) => {
                                    system_tap = Some(new_tap);
                                    coord_sys_active.store(true, Ordering::Relaxed);
                                    sys_backoff_secs = 1;
                                    sys_retry_after = Instant::now();
                                }
                                Err(e) => {
                                    log::error!(
                                        "Error reiniciando SystemAudioTap (reintento en {}s): {}",
                                        sys_backoff_secs,
                                        e
                                    );
                                    coord_sys_active.store(false, Ordering::Relaxed);
                                    sys_retry_after =
                                        Instant::now() + Duration::from_secs(sys_backoff_secs);
                                    sys_backoff_secs = (sys_backoff_secs * 2).min(8);
                                }
                            }
                        }
                    }

                    // 2. Check Microphone stream failure, default device/rate switch, or absent handle (with backoff)
                    if want_mic {
                        let cur_input_sig = audio::default_input_device_signature();
                        let default_switched = preferred_mic_name.is_none()
                            && !cur_input_sig.is_empty()
                            && cur_input_sig != last_input_sig;
                        let failed = mic_capture
                            .as_ref()
                            .map(|m| m.has_failed())
                            .unwrap_or(false);
                        let missing_due = mic_capture.is_none() && Instant::now() >= mic_retry_after;

                        if failed || default_switched || missing_due {
                            log::info!(
                                "Reconectando MicCapture (failed={}, missing_due={}, sig '{}' -> '{}')",
                                failed,
                                missing_due,
                                last_input_sig,
                                cur_input_sig
                            );
                            if let Some(chunk) = mic_seg.flush() {
                                send_job(
                                    &job_tx,
                                    &coord_pending,
                                    AudioSource::Mic,
                                    chunk,
                                    &mut worker_dead_warned,
                                );
                            }
                            drop(mic_capture.take());
                            last_input_sig = cur_input_sig;
                            mic_unmuted_packets = 0;
                            mic_nonzero_seen = false;
                            mic_zero_warned = false;
                            match MicCapture::start(
                                preferred_mic_name.as_deref(),
                                packet_tx.clone(),
                            ) {
                                Ok(new_mic) => {
                                    *coord_active_mic_name.lock().unwrap() =
                                        Some(new_mic.device_name().to_string());
                                    mic_capture = Some(new_mic);
                                    coord_mic_active.store(true, Ordering::Relaxed);
                                    mic_backoff_secs = 1;
                                    mic_retry_after = Instant::now();
                                }
                                Err(e) => {
                                    log::error!(
                                        "Error reiniciando MicCapture (reintento en {}s): {}",
                                        mic_backoff_secs,
                                        e
                                    );
                                    coord_mic_active.store(false, Ordering::Relaxed);
                                    mic_retry_after =
                                        Instant::now() + Duration::from_secs(mic_backoff_secs);
                                    mic_backoff_secs = (mic_backoff_secs * 2).min(8);
                                }
                            }
                        }
                    }
                }

                if last_level_emit.elapsed() >= Duration::from_millis(75) {
                    last_level_emit = Instant::now();
                    let mic_muted_now = coord_mic_muted.load(Ordering::Relaxed);
                    let mic_norm = if mic_muted_now {
                        0.0
                    } else {
                        (recent_mic_rms * 7.5).min(1.0)
                    };
                    let sys_norm = (recent_system_rms * 7.5).min(1.0);
                    let active_source = match (mic_norm > 0.08, sys_norm > 0.08) {
                        (true, true) => "both",
                        (true, false) => "mic",
                        (false, true) => "system",
                        (false, false) => "none",
                    };
                    let _ = coord_app.emit(
                        "audio:levels",
                        AudioLevelsEvent {
                            meeting_id: coord_meeting_id.clone(),
                            mic_level: mic_norm,
                            system_level: sys_norm,
                            elapsed_secs: initial_elapsed_secs
                                + session_start.elapsed().as_secs_f64(),
                            active_source: active_source.to_string(),
                            system_tap_active: coord_sys_active.load(Ordering::Relaxed),
                            mic_active: coord_mic_active.load(Ordering::Relaxed),
                            mic_muted: mic_muted_now,
                            filtered_mic_count: coord_filtered_count.load(Ordering::Relaxed),
                            pending_chunks: coord_pending.load(Ordering::Relaxed),
                        },
                    );
                }
            }

            // Stop hardware captures immediately on exit, then drain any buffered packets cleanly
            drop(mic_capture);
            drop(system_tap);
            drop(packet_tx);

            while let Ok(pkt) = packet_rx.try_recv() {
                if coord_paused.load(Ordering::Relaxed) {
                    continue;
                }
                match pkt.source {
                    AudioSource::System => {
                        let s16 = sys_resampler.push(&pkt.samples, pkt.sample_rate);
                        for chunk in sys_seg.push(&s16, false) {
                            send_job(
                                &job_tx,
                                &coord_pending,
                                AudioSource::System,
                                chunk,
                                &mut worker_dead_warned,
                            );
                        }
                    }
                    AudioSource::Mic => {
                        if !coord_mic_muted.load(Ordering::Relaxed) {
                            let s16 = mic_resampler.push(&pkt.samples, pkt.sample_rate);
                            for chunk in mic_seg.push(&s16, false) {
                                send_job(
                                    &job_tx,
                                    &coord_pending,
                                    AudioSource::Mic,
                                    chunk,
                                    &mut worker_dead_warned,
                                );
                            }
                        }
                    }
                }
            }

            // Flush resampler tails and unfinished utterances
            let mic_tail = mic_resampler.flush();
            if !mic_tail.is_empty() && !coord_mic_muted.load(Ordering::Relaxed) {
                for chunk in mic_seg.push(&mic_tail, false) {
                    send_job(
                        &job_tx,
                        &coord_pending,
                        AudioSource::Mic,
                        chunk,
                        &mut worker_dead_warned,
                    );
                }
            }
            let sys_tail = sys_resampler.flush();
            if !sys_tail.is_empty() {
                for chunk in sys_seg.push(&sys_tail, false) {
                    send_job(
                        &job_tx,
                        &coord_pending,
                        AudioSource::System,
                        chunk,
                        &mut worker_dead_warned,
                    );
                }
            }
            if let Some(chunk) = mic_seg.flush() {
                send_job(
                    &job_tx,
                    &coord_pending,
                    AudioSource::Mic,
                    chunk,
                    &mut worker_dead_warned,
                );
            }
            if let Some(chunk) = sys_seg.flush() {
                send_job(
                    &job_tx,
                    &coord_pending,
                    AudioSource::System,
                    chunk,
                    &mut worker_dead_warned,
                );
            }
            drop(job_tx);
            if let Some(writer) = wav_writer {
                let _ = writer.finalize();
            }
        });

        let session = ActiveSession {
            meeting_id: meeting_id.clone(),
            started_instant: Instant::now(),
            paused_accum_secs: 0.0,
            pause_started: None,
            paused_flag,
            mic_muted_flag,
            filtered_mic_count,
            pending_chunks,
            stop_flag,
            active_language,
            system_audio_active,
            mic_active,
            whisper_ready,
            live_warning,
            audio_path,
            coordinator_thread: Some(coordinator_thread),
            worker_thread: Some(worker_thread),
        };

        let mut guard = self.active.lock().unwrap();
        *guard = Some(session);
        drop(guard);

        Ok(self.status())
    }

    pub fn update_active_language(&self, meeting_id: &str, effective_language: &str) {
        let guard = self.active.lock().unwrap();
        if let Some(session) = guard.as_ref() {
            if session.meeting_id == meeting_id {
                *session.active_language.lock().unwrap() = effective_language.to_string();
            }
        }
    }

    pub fn toggle_pause(&self) -> Result<RecordingStatus> {
        {
            let mut guard = self.active.lock().unwrap();
            let session = guard
                .as_mut()
                .ok_or_else(|| anyhow!("No hay ninguna grabacion activa."))?;

            let was_paused = session.paused_flag.load(Ordering::Relaxed);
            if was_paused {
                if let Some(ps) = session.pause_started.take() {
                    session.paused_accum_secs += ps.elapsed().as_secs_f64();
                }
                session.paused_flag.store(false, Ordering::Relaxed);
            } else {
                session.pause_started = Some(Instant::now());
                session.paused_flag.store(true, Ordering::Relaxed);
            }
        }
        Ok(self.status())
    }

    pub fn toggle_mic_mute(&self) -> Result<RecordingStatus> {
        {
            let guard = self.active.lock().unwrap();
            let session = guard
                .as_ref()
                .ok_or_else(|| anyhow!("No hay ninguna grabacion activa."))?;
            let current = session.mic_muted_flag.load(Ordering::Relaxed);
            session.mic_muted_flag.store(!current, Ordering::Relaxed);
        }
        Ok(self.status())
    }

    /// Records a 6-second microphone calibration clip and stores the user's local 52-D voiceprint.
    pub fn enroll_voiceprint(
        &self,
        app: AppHandle,
        db: Arc<Database>,
        settings: AppSettings,
    ) -> Result<UserVoiceProfileSummary> {
        if self.status().is_recording {
            return Err(anyhow!(
                "Detén la grabación actual antes de calibrar tu huella de voz."
            ));
        }

        if audio::mic_permission_status() == "not_determined" {
            let _ = audio::ensure_mic_permission_requested();
        }

        let (tx, rx): (Sender<AudioPacket>, Receiver<AudioPacket>) = mpsc::channel();
        let mic = MicCapture::start(settings.mic_device_name.as_deref(), tx)?;
        let enrolled_mic_name = mic.device_name().to_string();
        let mut resampler = StreamingResampler::new(TARGET_SAMPLE_RATE as f64);

        let total_secs = 6.0f32;
        let start = Instant::now();
        let mut all_samples: Vec<f32> = Vec::with_capacity((TARGET_SAMPLE_RATE as usize) * 7);
        let mut voiced_samples: Vec<f32> = Vec::with_capacity((TARGET_SAMPLE_RATE as usize) * 7);
        let mut last_emit = Instant::now() - Duration::from_millis(200);
        let mut recent_rms = 0.0f32;

        while start.elapsed().as_secs_f32() < total_secs {
            if let Ok(pkt) = rx.recv_timeout(Duration::from_millis(50)) {
                let s16 = resampler.push(&pkt.samples, pkt.sample_rate);
                if s16.is_empty() {
                    continue;
                }
                let rms = compute_rms(&s16);
                recent_rms = recent_rms * 0.45 + rms * 0.55;
                all_samples.extend_from_slice(&s16);
                if rms >= 0.008 {
                    voiced_samples.extend_from_slice(&s16);
                }
            }
            if last_emit.elapsed() >= Duration::from_millis(90) {
                last_emit = Instant::now();
                let _ = app.emit(
                    "voiceprint:progress",
                    VoiceprintEnrollProgress {
                        elapsed_secs: start.elapsed().as_secs_f32().min(total_secs),
                        total_secs,
                        level: (recent_rms * 7.5).min(1.0),
                        speech_secs: voiced_samples.len() as f32 / TARGET_SAMPLE_RATE as f32,
                        done: false,
                    },
                );
            }
        }

        drop(mic);

        let speech_secs = voiced_samples.len() as f32 / TARGET_SAMPLE_RATE as f32;
        if speech_secs < 1.0 {
            let _ = app.emit(
                "voiceprint:progress",
                VoiceprintEnrollProgress {
                    elapsed_secs: total_secs,
                    total_secs,
                    level: 0.0,
                    speech_secs,
                    done: true,
                },
            );
            return Err(anyhow!(
                "No se detectó suficiente voz en el micrófono ({:.1}s). Habla normalmente durante la calibración e intenta de nuevo.",
                speech_secs
            ));
        }

        let fp = extract_voice_fingerprint(&voiced_samples);
        if fp.embedding.iter().all(|&v| v == 0.0) {
            return Err(anyhow!(
                "No se pudo extraer la huella acústica. Verifica que tu micrófono esté activo."
            ));
        }
        let rms_baseline = compute_active_rms(&voiced_samples);

        let profile = UserVoiceProfile {
            embedding: fp.embedding,
            pitch_hz: fp.pitch_hz,
            rms_baseline,
            sample_secs: speech_secs,
            enrolled_at: Utc::now().to_rfc3339(),
            mic_device_name: Some(enrolled_mic_name),
        };
        db.save_user_voice_profile(&profile)?;

        let _ = app.emit(
            "voiceprint:progress",
            VoiceprintEnrollProgress {
                elapsed_secs: total_secs,
                total_secs,
                level: 0.0,
                speech_secs,
                done: true,
            },
        );

        db.get_user_voice_profile_summary()
    }

    pub fn stop(&self, db: &Database) -> Result<RecordingStatus> {
        let taken = {
            let mut guard = self.active.lock().unwrap();
            guard.take()
        };

        if let Some(mut session) = taken {
            let elapsed = compute_elapsed(&session);
            session.stop_flag.store(true, Ordering::Relaxed);

            if let Some(handle) = session.coordinator_thread.take() {
                let _ = handle.join();
            }
            if let Some(handle) = session.worker_thread.take() {
                let _ = handle.join();
            }

            let existing_dur = db
                .get_meeting_detail(&session.meeting_id)
                .map(|d| d.meeting.duration_secs)
                .unwrap_or(0.0);

            let _ = db.set_meeting_recording_state(
                &session.meeting_id,
                "completed",
                Some(existing_dur.max(elapsed)),
                session.audio_path.as_deref(),
            );
        }

        Ok(self.status())
    }
}

fn set_live_warning(app: &AppHandle, slot: &Arc<Mutex<Option<String>>>, message: String) {
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(message.clone());
    }
    let _ = app.emit("recording:warning", &message);
}

fn compute_elapsed(session: &ActiveSession) -> f64 {
    let total = session.started_instant.elapsed().as_secs_f64();
    let current_pause = session
        .pause_started
        .map(|p| p.elapsed().as_secs_f64())
        .unwrap_or(0.0);
    (total - session.paused_accum_secs - current_pause).max(0.0)
}
