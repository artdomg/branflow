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
    AudioPacket, AudioSource, MicCapture, SystemAudioTap, TARGET_SAMPLE_RATE,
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
use crate::transcribe::{build_whisper_prompt, resolve_active_model_path, SharedWhisperEngine};

struct WorkerJob {
    source: AudioSource,
    chunk: SpeechChunk,
}

struct ActiveSession {
    meeting_id: String,
    started_instant: Instant,
    paused_accum_secs: f64,
    pause_started: Option<Instant>,
    paused_flag: Arc<AtomicBool>,
    mic_muted_flag: Arc<AtomicBool>,
    filtered_mic_count: Arc<AtomicU32>,
    stop_flag: Arc<AtomicBool>,
    active_language: Arc<Mutex<String>>,
    _mic_capture: Option<MicCapture>,
    _system_tap: Option<SystemAudioTap>,
    system_audio_active: bool,
    mic_active: bool,
    whisper_ready: bool,
    warning: Option<String>,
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
            let elapsed = compute_elapsed(session);
            RecordingStatus {
                is_recording: true,
                is_paused,
                mic_muted,
                filtered_mic_count,
                meeting_id: Some(session.meeting_id.clone()),
                elapsed_secs: elapsed,
                system_audio_active: session.system_audio_active,
                mic_active: session.mic_active,
                whisper_ready: session.whisper_ready,
                warning: session.warning.clone(),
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

        // 1. Start Microphone capture (Local user "Tu")
        let mic_capture = if settings.capture_microphone {
            match MicCapture::start(settings.mic_device_name.as_deref(), packet_tx.clone()) {
                Ok(cap) => Some(cap),
                Err(e) => {
                    warnings.push(format!("Microfono: {}", e));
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
                    warnings.push(format!("Audio del sistema: {}", e));
                    None
                }
            }
        } else {
            None
        };

        // Drop extra sender copy so channel closes cleanly when captures drop
        drop(packet_tx);

        if mic_capture.is_none() && system_tap.is_none() {
            return Err(anyhow!(
                "No se pudo iniciar ninguna fuente de audio. {}",
                warnings.join(" | ")
            ));
        }

        let model_path = resolve_active_model_path(&models_dir, &settings);
        let whisper_ready = model_path.is_some();
        if !whisper_ready {
            warnings.push(
                "No hay ningun modelo Whisper descargado todavia. Descarga Whisper Base en Ajustes para transcribir automaticamente."
                    .to_string(),
            );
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
        let (job_tx, job_rx): (Sender<WorkerJob>, Receiver<WorkerJob>) = mpsc::channel();

        // Worker thread: Voiceprint verification + Diarization + Whisper-rs transcription + SQLite persistence
        let worker_app = app.clone();
        let worker_db = db.clone();
        let worker_whisper = whisper.clone();
        let worker_meeting_id = meeting_id.clone();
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
        let worker_voice_profile = if worker_voice_filter_enabled {
            db.get_user_voice_profile().ok().flatten()
        } else {
            None
        };
        let worker_filtered_count = filtered_mic_count.clone();
        let worker_meeting_title = detail.meeting.title.clone();
        let worker_custom_vocab = settings.custom_vocabulary.clone();
        let initial_recent_tail: String = detail
            .segments
            .iter()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let local_speaker_id = local_user_speaker.id.clone();

        let worker_thread = thread::spawn(move || {
            let mut diarizer = OnlineDiarizer::new(existing_remote, worker_sensitivity);
            let mut recent_tail = initial_recent_tail;

            while let Ok(job) = job_rx.recv() {
                let start_ms = initial_offset_ms + job.chunk.start_ms;
                let end_ms = initial_offset_ms + job.chunk.end_ms;

                // Personal Voiceprint Gate ("Solo mi voz"):
                // If enrolled & enabled, reject non-owner voices captured by the local mic
                // (e.g. someone else talking in the room while muted on Zoom/Google Meet).
                if matches!(job.source, AudioSource::Mic) {
                    if let Some(ref profile) = worker_voice_profile {
                        let check = verify_speaker_voiceprint(
                            &job.chunk.samples,
                            profile,
                            worker_voice_strictness,
                        );
                        if !check.matched {
                            log::debug!(
                                "Filtered non-owner mic speech (score={:.3}, rms={:.4})",
                                check.score,
                                check.chunk_rms
                            );
                            worker_filtered_count.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }
                }

                // Determine speaker ID
                let speaker_id = match job.source {
                    AudioSource::Mic => local_speaker_id.clone(),
                    AudioSource::System => {
                        match diarizer.identify(&job.chunk.samples) {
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
                            } => {
                                match worker_db.create_remote_speaker(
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
                                        let _ = worker_app.emit(
                                            "meeting:speakers-updated",
                                            &worker_meeting_id,
                                        );
                                        created.id
                                    }
                                    Err(e) => {
                                        log::error!("Error creando hablante remoto: {}", e);
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                };

                // Run Whisper locally if model is installed, conditioned on meeting title + glossary + rolling context
                let Some(ref m_path) = model_path else {
                    continue;
                };

                let current_lang = worker_language.lock().unwrap().clone();
                let prompt = build_whisper_prompt(
                    &worker_meeting_title,
                    &worker_custom_vocab,
                    &recent_tail,
                );
                let prompt_opt = if prompt.is_empty() {
                    None
                } else {
                    Some(prompt.as_str())
                };

                match worker_whisper.transcribe_chunk(
                    m_path,
                    &job.chunk.samples,
                    &current_lang,
                    prompt_opt,
                ) {
                    Ok(Some((text, confidence))) => {
                        match worker_db.insert_transcript_segment(
                            &worker_meeting_id,
                            &speaker_id,
                            job.source.as_str(),
                            start_ms,
                            end_ms,
                            &text,
                            confidence,
                        ) {
                            Ok(seg) => {
                                // Keep rolling tail concise (~220 chars) for next chunk conditioning
                                if !recent_tail.is_empty() {
                                    recent_tail.push(' ');
                                }
                                recent_tail.push_str(&text);
                                let chars: Vec<char> = recent_tail.chars().collect();
                                if chars.len() > 220 {
                                    recent_tail = chars[chars.len() - 220..].iter().collect();
                                }
                                let _ = worker_app.emit("transcript:segment", &seg);
                            }
                            Err(e) => {
                                log::error!("Error guardando segmento en SQLite: {}", e);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        log::error!("Error en transcripcion Whisper: {}", e);
                    }
                }
            }
        });

        // Coordinator thread: receives dual-channel audio packets, performs echo/bleed gating,
        // runs independent VAD segmenters, emits live audio levels, and writes optional WAV.
        let coord_app = app.clone();
        let coord_meeting_id = meeting_id.clone();
        let coord_stop = stop_flag.clone();
        let coord_paused = paused_flag.clone();
        let coord_mic_muted = mic_muted_flag.clone();
        let coord_filtered_count = filtered_mic_count.clone();
        let coord_proximity_gate = settings.mic_proximity_gate.clamp(0.0, 0.08);
        let coord_audio_path = audio_path.clone();
        let sys_active = system_tap.is_some();
        let mic_active = mic_capture.is_some();
        let initial_elapsed_secs = detail.meeting.duration_secs;

        let coordinator_thread = thread::spawn(move || {
            let mut mic_seg = UtteranceSegmenter::new();
            let mut sys_seg = UtteranceSegmenter::new();
            let mut recent_system_rms: f32 = 0.0;
            let mut recent_mic_rms: f32 = 0.0;
            let mut was_mic_muted = false;
            let mut last_sys_peak_at = Instant::now() - Duration::from_secs(10);
            let mut last_level_emit = Instant::now();
            let session_start = Instant::now();

            let mut wav_writer = coord_audio_path.as_ref().and_then(|p| {
                let spec = hound::WavSpec {
                    channels: 1,
                    sample_rate: TARGET_SAMPLE_RATE,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                };
                hound::WavWriter::create(p, spec).ok()
            });

            while !coord_stop.load(Ordering::Relaxed) {
                match packet_rx.recv_timeout(Duration::from_millis(60)) {
                    Ok(pkt) => {
                        if coord_paused.load(Ordering::Relaxed) {
                            continue;
                        }

                        let mic_muted_now = coord_mic_muted.load(Ordering::Relaxed);
                        if mic_muted_now && !was_mic_muted {
                            // Flush any clean phrase spoken right before muting
                            if let Some(chunk) = mic_seg.flush() {
                                let _ = job_tx.send(WorkerJob {
                                    source: AudioSource::Mic,
                                    chunk,
                                });
                            }
                        }
                        was_mic_muted = mic_muted_now;

                        if let Some(writer) = wav_writer.as_mut() {
                            if !(matches!(pkt.source, AudioSource::Mic) && mic_muted_now) {
                                for &s in &pkt.samples_16k {
                                    let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                                    let _ = writer.write_sample(clamped);
                                }
                            }
                        }

                        match pkt.source {
                            AudioSource::System => {
                                recent_system_rms = recent_system_rms * 0.55 + pkt.rms * 0.45;
                                if pkt.rms > 0.014 {
                                    last_sys_peak_at = Instant::now();
                                }
                                let chunks = sys_seg.push(&pkt.samples_16k, false);
                                for chunk in chunks {
                                    let _ = job_tx.send(WorkerJob {
                                        source: AudioSource::System,
                                        chunk,
                                    });
                                }
                            }
                            AudioSource::Mic => {
                                if mic_muted_now {
                                    recent_mic_rms = 0.0;
                                    let _ = mic_seg.push(&pkt.samples_16k, true);
                                    continue;
                                }

                                recent_mic_rms = recent_mic_rms * 0.55 + pkt.rms * 0.45;

                                // Acoustic echo/bleed suppression:
                                // If remote system audio was actively playing in the last 180ms
                                // and mic energy is weaker than the system output, suppress speaker bleed
                                // so remote voices aren't double-transcribed as "Tu".
                                let sys_recently_active =
                                    last_sys_peak_at.elapsed() < Duration::from_millis(180);
                                let likely_echo_bleed = sys_recently_active
                                    && recent_system_rms > 0.018
                                    && pkt.rms < recent_system_rms * 0.65;

                                // Optional proximity noise gate to ignore distant/quiet room speech
                                let below_proximity_gate = coord_proximity_gate > 0.001
                                    && pkt.rms < coord_proximity_gate;

                                let chunks = mic_seg.push(
                                    &pkt.samples_16k,
                                    likely_echo_bleed || below_proximity_gate,
                                );
                                for chunk in chunks {
                                    let _ = job_tx.send(WorkerJob {
                                        source: AudioSource::Mic,
                                        chunk,
                                    });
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
                            system_tap_active: sys_active,
                            mic_active,
                            mic_muted: mic_muted_now,
                            filtered_mic_count: coord_filtered_count.load(Ordering::Relaxed),
                        },
                    );
                }
            }

            // Flush any unfinished utterances on stop
            if let Some(chunk) = mic_seg.flush() {
                let _ = job_tx.send(WorkerJob {
                    source: AudioSource::Mic,
                    chunk,
                });
            }
            if let Some(chunk) = sys_seg.flush() {
                let _ = job_tx.send(WorkerJob {
                    source: AudioSource::System,
                    chunk,
                });
            }
            drop(job_tx);
            if let Some(writer) = wav_writer {
                let _ = writer.finalize();
            }
        });

        let warning = if warnings.is_empty() {
            None
        } else {
            Some(warnings.join(" · "))
        };

        let session = ActiveSession {
            meeting_id: meeting_id.clone(),
            started_instant: Instant::now(),
            paused_accum_secs: 0.0,
            pause_started: None,
            paused_flag,
            mic_muted_flag,
            filtered_mic_count,
            stop_flag,
            active_language,
            _mic_capture: mic_capture,
            _system_tap: system_tap,
            system_audio_active: sys_active,
            mic_active,
            whisper_ready,
            warning,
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

        let (tx, rx): (Sender<AudioPacket>, Receiver<AudioPacket>) = mpsc::channel();
        let mic = MicCapture::start(settings.mic_device_name.as_deref(), tx)?;

        let total_secs = 6.0f32;
        let start = Instant::now();
        let mut all_samples: Vec<f32> = Vec::with_capacity((TARGET_SAMPLE_RATE as usize) * 7);
        let mut voiced_samples: Vec<f32> = Vec::with_capacity((TARGET_SAMPLE_RATE as usize) * 7);
        let mut last_emit = Instant::now() - Duration::from_millis(200);
        let mut recent_rms = 0.0f32;

        while start.elapsed().as_secs_f32() < total_secs {
            if let Ok(pkt) = rx.recv_timeout(Duration::from_millis(50)) {
                recent_rms = recent_rms * 0.45 + pkt.rms * 0.55;
                all_samples.extend_from_slice(&pkt.samples_16k);
                if pkt.rms >= 0.012 {
                    voiced_samples.extend_from_slice(&pkt.samples_16k);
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
            // Drop hardware capture handles first so packet channel closes promptly
            drop(session._mic_capture.take());
            drop(session._system_tap.take());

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

fn compute_elapsed(session: &ActiveSession) -> f64 {
    let total = session.started_instant.elapsed().as_secs_f64();
    let current_pause = session
        .pause_started
        .map(|p| p.elapsed().as_secs_f64())
        .unwrap_or(0.0);
    (total - session.paused_accum_secs - current_pause).max(0.0)
}
