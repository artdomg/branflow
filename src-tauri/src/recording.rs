use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use tauri::{AppHandle, Emitter};

use crate::audio::{
    AudioPacket, AudioSource, MicCapture, SystemAudioTap, TARGET_SAMPLE_RATE,
};
use crate::db::Database;
use crate::diarization::{DiarizationMatch, OnlineDiarizer, SpeakerCluster, SpeechChunk, UtteranceSegmenter};
use crate::models::{AppSettings, AudioLevelsEvent, RecordingStatus};
use crate::transcribe::{resolve_active_model_path, SharedWhisperEngine};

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
            let elapsed = compute_elapsed(session);
            RecordingStatus {
                is_recording: true,
                is_paused,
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
        let (job_tx, job_rx): (Sender<WorkerJob>, Receiver<WorkerJob>) = mpsc::channel();

        // Worker thread: Diarization + Whisper-rs transcription + SQLite persistence + Event emission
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
        let local_speaker_id = local_user_speaker.id.clone();

        let worker_thread = thread::spawn(move || {
            let mut diarizer = OnlineDiarizer::new(existing_remote, worker_sensitivity);

            while let Ok(job) = job_rx.recv() {
                let start_ms = initial_offset_ms + job.chunk.start_ms;
                let end_ms = initial_offset_ms + job.chunk.end_ms;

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

                // Run Whisper locally if model is installed
                let Some(ref m_path) = model_path else {
                    continue;
                };

                let current_lang = worker_language.lock().unwrap().clone();
                match worker_whisper.transcribe_chunk(
                    m_path,
                    &job.chunk.samples,
                    &current_lang,
                ) {
                    Ok(Some(text)) => {
                        match worker_db.insert_transcript_segment(
                            &worker_meeting_id,
                            &speaker_id,
                            job.source.as_str(),
                            start_ms,
                            end_ms,
                            &text,
                            0.95,
                        ) {
                            Ok(seg) => {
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
        let coord_audio_path = audio_path.clone();
        let sys_active = system_tap.is_some();
        let mic_active = mic_capture.is_some();
        let initial_elapsed_secs = detail.meeting.duration_secs;

        let coordinator_thread = thread::spawn(move || {
            let mut mic_seg = UtteranceSegmenter::new();
            let mut sys_seg = UtteranceSegmenter::new();
            let mut recent_system_rms: f32 = 0.0;
            let mut recent_mic_rms: f32 = 0.0;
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

                        if let Some(writer) = wav_writer.as_mut() {
                            for &s in &pkt.samples_16k {
                                let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                                let _ = writer.write_sample(clamped);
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

                                let chunks = mic_seg.push(&pkt.samples_16k, likely_echo_bleed);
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
                    let mic_norm = (recent_mic_rms * 7.5).min(1.0);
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
