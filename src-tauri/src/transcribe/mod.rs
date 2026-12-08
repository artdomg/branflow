pub mod cleanup;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

use crate::audio::TARGET_SAMPLE_RATE;
use crate::models::{AppSettings, ModelDownloadProgress, WhisperModelInfo};

pub const SILERO_VAD_FILENAME: &str = "ggml-silero-v5.1.2.bin";
pub const SILERO_VAD_URL: &str =
    "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin";

/// Recommends the ideal local Whisper model based on CPU architecture and unified memory.
pub fn recommend_whisper_model(is_apple_silicon: bool, ram_gb: u32) -> &'static str {
    if is_apple_silicon {
        if ram_gb >= 24 {
            "large-v3"
        } else if ram_gb >= 16 {
            "large-v3-q5"
        } else if ram_gb >= 8 {
            "large-v3-turbo-q5"
        } else {
            "small"
        }
    } else if ram_gb >= 16 {
        "small"
    } else {
        "base"
    }
}

pub fn recommend_whisper_model_for_host() -> &'static str {
    let is_apple_silicon = cfg!(target_os = "macos") && std::env::consts::ARCH == "aarch64";
    let ram_gb = crate::audio::system_memory_gb();
    recommend_whisper_model(is_apple_silicon, ram_gb)
}

pub fn available_models(models_dir: &Path) -> Vec<WhisperModelInfo> {
    let recommended_id = recommend_whisper_model_for_host();
    let catalog = vec![
        (
            "tiny",
            "Whisper Tiny",
            "ggml-tiny.bin",
            75,
            "Ultra ligero y rapido. Ideal para pruebas rapidas o equipos con poca memoria.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
        ),
        (
            "base",
            "Whisper Base",
            "ggml-base.bin",
            148,
            "Muy ligero y rapido para empezar en cualquier equipo.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        ),
        (
            "small",
            "Whisper Small",
            "ggml-small.bin",
            488,
            "Alta precision multilingue con excelente manejo de terminologia tecnica.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        ),
        (
            "large-v3-turbo-q5",
            "Whisper Large v3 Turbo (Q5)",
            "ggml-large-v3-turbo-q5_0.bin",
            574,
            "Rapido y compacto en Apple Silicon (Metal). Buen equilibrio si tienes 8-16 GB de RAM.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
        ),
        (
            "large-v3-turbo-q8",
            "Whisper Large v3 Turbo (Q8)",
            "ggml-large-v3-turbo-q8_0.bin",
            834,
            "Version de 8 bits casi sin perdida de Large v3 Turbo: mas nitido que Q5 y muy veloz.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q8_0.bin",
        ),
        (
            "large-v3-q5",
            "Whisper Large v3 Completo (Q5)",
            "ggml-large-v3-q5_0.bin",
            1031,
            "Decoder completo de 32 capas (vs 4 en Turbo): mucho mejor en Spanglish, acentos y nombres tecnicos.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
        ),
        (
            "large-v3",
            "Whisper Large v3 Completo (F16)",
            "ggml-large-v3.bin",
            2952,
            "Maxima precision posible sin cuantizar (32 capas). Ideal para Apple Silicon con 16+ GB de RAM.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
        ),
    ];

    catalog
        .into_iter()
        .map(|(id, name, filename, size_mb, description, url)| {
            let path = models_dir.join(filename);
            let downloaded =
                path.exists() && path.metadata().map(|m| m.len() > 1_000_000).unwrap_or(false);
            WhisperModelInfo {
                id: id.to_string(),
                name: name.to_string(),
                filename: filename.to_string(),
                size_mb,
                description: description.to_string(),
                download_url: url.to_string(),
                downloaded,
                local_path: if downloaded {
                    Some(path.to_string_lossy().into_owned())
                } else {
                    None
                },
                recommended: id == recommended_id,
            }
        })
        .collect()
}

pub fn resolve_active_model_path(models_dir: &Path, settings: &AppSettings) -> Option<PathBuf> {
    if let Some(custom) = &settings.custom_model_path {
        let p = PathBuf::from(custom);
        if p.exists() {
            return Some(p);
        }
    }

    let models = available_models(models_dir);
    // Prefer the selected model if downloaded
    if let Some(found) = models
        .iter()
        .find(|m| m.id == settings.whisper_model && m.downloaded)
    {
        return found.local_path.as_ref().map(PathBuf::from);
    }

    // Fallback to any downloaded model
    models
        .into_iter()
        .find(|m| m.downloaded)
        .and_then(|m| m.local_path.map(PathBuf::from))
}

pub fn resolve_silero_vad_path(models_dir: &Path) -> Option<PathBuf> {
    let p = models_dir.join(SILERO_VAD_FILENAME);
    if p.exists() && p.metadata().map(|m| m.len() > 500_000).unwrap_or(false) {
        Some(p)
    } else {
        None
    }
}

/// Ensures the tiny (~885 KB) Silero VAD GGML model is cached locally so Whisper strips
/// non-speech noise/silence cleanly before decoding. Safe to call in background on startup.
pub async fn ensure_silero_vad_model(models_dir: PathBuf) -> Result<PathBuf> {
    if let Some(existing) = resolve_silero_vad_path(&models_dir) {
        return Ok(existing);
    }

    std::fs::create_dir_all(&models_dir)?;
    let final_path = models_dir.join(SILERO_VAD_FILENAME);
    let part_path = models_dir.join(format!("{}.part", SILERO_VAD_FILENAME));

    let client = reqwest::Client::builder()
        .user_agent("BranFlow/0.1")
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(60))
        .build()?;

    let resp = client
        .get(SILERO_VAD_URL)
        .send()
        .await
        .context("No se pudo descargar Silero VAD")?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "Silero VAD devolvio HTTP {}",
            resp.status()
        ));
    }

    let bytes = resp.bytes().await?;
    if bytes.len() < 500_000 {
        return Err(anyhow!("Archivo Silero VAD incompleto ({} bytes)", bytes.len()));
    }

    tokio::fs::write(&part_path, &bytes).await?;
    tokio::fs::rename(&part_path, &final_path).await?;
    log::info!(
        "Silero VAD descargado en {:?} ({} bytes)",
        final_path,
        bytes.len()
    );
    Ok(final_path)
}

pub async fn download_whisper_model(
    app: AppHandle,
    models_dir: PathBuf,
    model_id: String,
) -> Result<String> {
    std::fs::create_dir_all(&models_dir)?;

    // Also opportunistically fetch Silero VAD (~885 KB) in background
    let vad_dir = models_dir.clone();
    tokio::spawn(async move {
        let _ = ensure_silero_vad_model(vad_dir).await;
    });

    let models = available_models(&models_dir);
    let target = models
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| anyhow!("Modelo desconocido: {}", model_id))?;

    let final_path = models_dir.join(&target.filename);
    let part_path = models_dir.join(format!("{}.part", &target.filename));

    let client = reqwest::Client::builder()
        .user_agent("BranFlow/0.1")
        .build()?;

    let resp = client
        .get(&target.download_url)
        .send()
        .await
        .context("Error al conectar con Hugging Face para descargar el modelo Whisper")?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "No se pudo descargar el modelo (HTTP {})",
            resp.status()
        ));
    }

    let total_bytes = resp
        .content_length()
        .unwrap_or(target.size_mb as u64 * 1024 * 1024);

    let mut file = tokio::fs::File::create(&part_path).await?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emitted_pct: i32 = -1;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("Error durante la descarga del modelo")?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;

        let pct = ((downloaded as f64 / total_bytes.max(1) as f64) * 100.0).min(99.9) as f32;
        let pct_int = pct.floor() as i32;
        if pct_int != last_emitted_pct {
            last_emitted_pct = pct_int;
            let _ = app.emit(
                "model:download-progress",
                ModelDownloadProgress {
                    model_id: model_id.clone(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: pct,
                    done: false,
                    error: None,
                },
            );
        }
    }

    file.flush().await?;
    drop(file);

    tokio::fs::rename(&part_path, &final_path).await?;

    let _ = app.emit(
        "model:download-progress",
        ModelDownloadProgress {
            model_id: model_id.clone(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 100.0,
            done: true,
            error: None,
        },
    );

    Ok(final_path.to_string_lossy().into_owned())
}

/// Builds a compact conditioning prompt for Whisper combining meeting title,
/// custom glossary/vocabulary terms, and high-confidence trailing words of the recent transcript.
pub fn build_whisper_prompt(
    meeting_title: &str,
    custom_vocabulary: &str,
    recent_tail: &str,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let title = meeting_title.trim();
    if !title.is_empty()
        && !title.eq_ignore_ascii_case("nueva llamada")
        && !title.eq_ignore_ascii_case("new call")
    {
        parts.push(title.to_string());
    }

    let vocab_terms: Vec<&str> = custom_vocabulary
        .split(|c: char| c == ',' || c == '\n' || c == ';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(28)
        .collect();
    if !vocab_terms.is_empty() {
        parts.push(vocab_terms.join(", "));
    }

    let tail = recent_tail.trim();
    if !tail.is_empty() {
        // Keep only the last ~120 chars of high-confidence context to prevent prompt drift/poisoning
        let tail_chars: Vec<char> = tail.chars().collect();
        let tail_slice: String = if tail_chars.len() > 120 {
            tail_chars[tail_chars.len() - 120..].iter().collect()
        } else {
            tail.to_string()
        };
        parts.push(tail_slice);
    }

    parts.join(". ")
}

/// Preprocesses 16 kHz mono audio before Whisper:
/// 1. Removes DC offset
/// 2. Applies an 80 Hz high-pass filter to eliminate fan/desk rumble
/// 3. Normalizes active speech loudness using the 85th percentile of voiced frames
///    (immune to single loud keyboard clicks/coughs that previously crushed speech gain)
/// 4. Adds compact 120 ms silent margins with smooth tanh peak limiting
pub fn preprocess_audio_for_whisper(samples_16k: &[f32]) -> Vec<f32> {
    if samples_16k.is_empty() {
        return Vec::new();
    }

    // 1. DC offset removal
    let mean = samples_16k.iter().map(|&s| s as f64).sum::<f64>() / samples_16k.len() as f64;

    // 2. First-order 80 Hz high-pass filter at 16 kHz (RC = 1/(2*pi*80), alpha ≈ 0.9695)
    let alpha = 0.9695f32;
    let mut filtered = Vec::with_capacity(samples_16k.len());
    let mut prev_x = 0.0f32;
    let mut prev_y = 0.0f32;
    for &raw in samples_16k {
        let x = raw - mean as f32;
        let y = alpha * (prev_y + x - prev_x);
        prev_x = x;
        prev_y = y;
        filtered.push(y);
    }

    // 3. Measure active-speech RMS over 20ms frames using 85th percentile (click-resistant!)
    let frame_len = 320usize;
    let mut active_frames: Vec<f32> = Vec::new();
    let mut max_rms = 0.0f32;
    for frame in filtered.chunks(frame_len) {
        if frame.is_empty() {
            continue;
        }
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        if rms > max_rms {
            max_rms = rms;
        }
        if rms >= 0.004 {
            active_frames.push(rms);
        }
    }

    let ref_rms = if !active_frames.is_empty() {
        active_frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        // Use 75th-85th percentile so isolated spikes (keyboard click) don't attenuate speech
        let idx = ((active_frames.len() - 1) * 80) / 100;
        active_frames[idx]
    } else {
        max_rms
    };

    // Only apply gain when genuine speech energy is present (avoid boosting pure room hiss)
    let gain = if ref_rms >= 0.005 {
        (0.125 / ref_rms).clamp(0.65, 4.5)
    } else {
        1.0
    };

    // 4. Pad with compact 120ms silence on both ends + soft peak limiting via tanh
    let pad_samples = ((TARGET_SAMPLE_RATE as usize) * 120) / 1000;
    let mut out = Vec::with_capacity(filtered.len() + pad_samples * 2);
    out.resize(pad_samples, 0.0);
    for s in filtered {
        let scaled = s * gain;
        // Soft-knee limiter above 0.85 to preserve dynamics without harsh clipping
        let limited = if scaled.abs() > 0.85 {
            scaled.signum() * (0.85 + 0.13 * ((scaled.abs() - 0.85) / 0.15).tanh())
        } else {
            scaled
        };
        out.push(limited.clamp(-0.98, 0.98));
    }
    out.resize(out.len() + pad_samples, 0.0);
    out
}

struct LoadedModel {
    path: PathBuf,
    ctx: WhisperContext,
}

struct LoadedVad {
    path: PathBuf,
    ctx: WhisperVadContext,
}

pub struct WhisperEngine {
    loaded: Mutex<Option<LoadedModel>>,
    vad: Mutex<Option<LoadedVad>>,
}

impl WhisperEngine {
    pub fn new() -> Self {
        whisper_rs::install_logging_hooks();
        Self {
            loaded: Mutex::new(None),
            vad: Mutex::new(None),
        }
    }

    /// Explicitly drops loaded Whisper and Silero VAD contexts (freeing Metal residency sets
    /// cleanly before process exit so ggml-metal doesn't abort during C++ static teardown).
    pub fn unload(&self) {
        if let Ok(mut guard) = self.loaded.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.vad.lock() {
            guard.take();
        }
    }

    pub fn ensure_loaded(&self, model_path: &Path) -> Result<()> {
        let mut guard = self.loaded.lock().unwrap();
        if let Some(existing) = guard.as_ref() {
            if existing.path == model_path {
                return Ok(());
            }
        }

        let mut ctx_params = WhisperContextParameters::default();
        ctx_params.use_gpu(true);
        ctx_params.flash_attn(true);

        let path_str = model_path
            .to_str()
            .ok_or_else(|| anyhow!("Ruta de modelo Whisper invalida"))?;
        let ctx = WhisperContext::new_with_params(path_str, ctx_params)
            .map_err(|e| anyhow!("No se pudo cargar el modelo Whisper {:?}: {}", model_path, e))?;

        log::info!("Modelo Whisper cargado con Metal + FlashAttn: {:?}", model_path);

        *guard = Some(LoadedModel {
            path: model_path.to_path_buf(),
            ctx,
        });
        Ok(())
    }

    /// Runs Silero neural VAD on preprocessed 16 kHz audio to reject non-speech noise (typing, clicks, hum)
    /// and trim dead leading/trailing silence before Whisper decoding.
    /// Returns `Some(vec![])` if neural VAD confirmed zero speech, `Some(trimmed)` if speech found,
    /// or `None` if VAD could not run (caller falls back gracefully to original audio).
    fn filter_with_silero_vad(&self, vad_path: &Path, samples_16k: &[f32]) -> Option<Vec<f32>> {
        let mut guard = self.vad.lock().ok()?;
        let needs_load = guard
            .as_ref()
            .map(|v| v.path != vad_path)
            .unwrap_or(true);
        if needs_load {
            let path_str = vad_path.to_str()?;
            let mut params = WhisperVadContextParams::new();
            params.set_n_threads(2);
            params.set_use_gpu(false);
            match WhisperVadContext::new(path_str, params) {
                Ok(ctx) => {
                    log::info!("Silero VAD inicializado desde {:?}", vad_path);
                    *guard = Some(LoadedVad {
                        path: vad_path.to_path_buf(),
                        ctx,
                    });
                }
                Err(e) => {
                    log::warn!("No se pudo cargar Silero VAD {:?}: {:?}", vad_path, e);
                    return None;
                }
            }
        }

        let loaded_vad = guard.as_mut()?;
        let mut vad_params = WhisperVadParams::new();
        vad_params.set_threshold(0.35);
        vad_params.set_min_speech_duration(200);
        vad_params.set_min_silence_duration(300);
        vad_params.set_speech_pad(220);
        vad_params.set_samples_overlap(0.1);

        let segments = match loaded_vad.ctx.segments_from_samples(vad_params, samples_16k) {
            Ok(segs) => segs,
            Err(e) => {
                log::warn!("Silero VAD fallo en segmento: {:?}", e);
                return None;
            }
        };

        let n = segments.num_segments();
        if n <= 0 {
            return Some(Vec::new());
        }

        // Convert centisecond timestamps (1 cs = 160 samples at 16 kHz) and merge small gaps (< 600ms)
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let len = samples_16k.len();
        let merge_gap = (TARGET_SAMPLE_RATE as usize * 600) / 1000;
        for seg in segments {
            let s = ((seg.start * 160.0).floor().max(0.0) as usize).min(len);
            let e = ((seg.end * 160.0).ceil().max(0.0) as usize).min(len);
            if e <= s {
                continue;
            }
            if let Some(last) = spans.last_mut() {
                if s <= last.1 + merge_gap {
                    last.1 = last.1.max(e);
                    continue;
                }
            }
            spans.push((s, e));
        }

        if spans.is_empty() {
            return Some(Vec::new());
        }

        let pad_samples = ((TARGET_SAMPLE_RATE as usize) * 120) / 1000;
        let mut out = Vec::with_capacity(samples_16k.len());
        out.resize(pad_samples, 0.0);
        for (idx, (s, e)) in spans.iter().enumerate() {
            if idx > 0 {
                out.resize(out.len() + pad_samples, 0.0);
            }
            out.extend_from_slice(&samples_16k[*s..*e]);
        }
        out.resize(out.len() + pad_samples, 0.0);
        Some(out)
    }

    /// Transcribes a 16 kHz mono f32 speech chunk locally using Whisper.cpp (Metal accelerated on macOS).
    /// Returns `Ok(Some((cleaned_text, confidence)))` or `Ok(None)` when silence/hallucination is detected.
    pub fn transcribe_chunk(
        &self,
        model_path: &Path,
        vad_path: Option<&Path>,
        samples_16k: &[f32],
        language: &str,
        initial_prompt: Option<&str>,
    ) -> Result<Option<(String, f32)>> {
        if samples_16k.len() < 3200 {
            return Ok(None);
        }

        let prepared = preprocess_audio_for_whisper(samples_16k);
        if prepared.is_empty() {
            return Ok(None);
        }

        let audio_for_whisper = if let Some(vp) = vad_path {
            match self.filter_with_silero_vad(vp, &prepared) {
                Some(trimmed) if trimmed.len() < 3200 => return Ok(None),
                Some(trimmed) => trimmed,
                None => prepared,
            }
        } else {
            prepared
        };

        self.ensure_loaded(model_path)?;

        let guard = self.loaded.lock().unwrap();
        let loaded = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Modelo Whisper no cargado"))?;

        let mut state = loaded
            .ctx
            .create_state()
            .map_err(|e| anyhow!("No se pudo crear estado Whisper: {}", e))?;

        let n_threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(4, 6) as i32)
            .unwrap_or(4);

        // BeamSearch (beam_size=4) + calibrated thresholds for high accuracy without dropping valid turns
        let mut params = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: 4,
            patience: -1.0,
        });
        params.set_n_threads(n_threads);
        params.set_translate(false);
        params.set_no_context(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);
        params.set_temperature(0.0);
        params.set_temperature_inc(0.2);
        params.set_entropy_thold(2.4);
        params.set_logprob_thold(-1.0);
        params.set_no_speech_thold(0.75);

        if let Some(prompt) = initial_prompt.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            params.set_initial_prompt(prompt);
        }

        if language == "auto" || language.trim().is_empty() {
            params.set_language(None);
        } else {
            params.set_language(Some(language));
        }

        state
            .full(params, &audio_for_whisper)
            .map_err(|e| anyhow!("Error al transcribir segmento: {}", e))?;

        let num_segments = state.full_n_segments();
        let mut combined = String::new();
        let mut prob_sum = 0.0f32;
        let mut prob_count = 0usize;

        for i in 0..num_segments {
            let Some(seg) = state.get_segment(i) else {
                continue;
            };
            let no_speech = seg.no_speech_probability();

            // Compute average token probability for confidence filtering
            let n_tok = seg.n_tokens();
            let mut seg_prob_sum = 0.0f32;
            let mut seg_prob_n = 0usize;
            for t in 0..n_tok {
                if let Some(tok) = seg.get_token(t) {
                    let p = tok.token_probability();
                    if p > 0.0 {
                        seg_prob_sum += p;
                        seg_prob_n += 1;
                    }
                }
            }
            let avg_seg_prob = if seg_prob_n > 0 {
                seg_prob_sum / seg_prob_n as f32
            } else {
                0.75
            };

            // Reject noise hallucinations without blindly discarding high-confidence large-v3-turbo speech
            let likely_silence_hallucination = (no_speech > 0.85 && avg_seg_prob < 0.65)
                || (no_speech > 0.65 && avg_seg_prob < 0.35)
                || avg_seg_prob < 0.15;
            if likely_silence_hallucination {
                continue;
            }

            if let Ok(piece) = seg.to_str_lossy() {
                combined.push_str(piece.as_ref());
                combined.push(' ');
                prob_sum += avg_seg_prob;
                prob_count += 1;
            }
        }

        let cleaned = clean_whisper_output(&combined);
        if cleaned.is_empty() {
            Ok(None)
        } else {
            let confidence = if prob_count > 0 {
                (prob_sum / prob_count as f32).clamp(0.1, 0.99)
            } else {
                0.85
            };
            Ok(Some((cleaned, confidence)))
        }
    }
}

pub fn clean_whisper_output(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Collapse repeated whitespace first
    let normalized = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // Ignore punctuation-only output
    if !normalized.chars().any(|c| c.is_alphanumeric()) {
        return String::new();
    }

    // Filter out common Whisper silence / YouTube subtitle / music hallucinations
    let lower = normalized.to_lowercase();
    let exact_or_short_hallucinations = [
        "[blank_audio]",
        "[música]",
        "[musica]",
        "[music]",
        "(música)",
        "(musica)",
        "(music)",
        "[aplausos]",
        "[applause]",
        "[silencio]",
        "[silence]",
        "[risas]",
        "[laughter]",
        "subtítulos por",
        "subtitulos por",
        "subtítulos realizados",
        "subtitulos realizados",
        "gracias por ver",
        "gracias por acompañarnos",
        "suscríbete",
        "suscribete",
        "amara.org",
        "thank you for watching",
        "thanks for watching",
        "please subscribe",
        "mbc 뉴스",
        "♪",
    ];

    for h in exact_or_short_hallucinations {
        if lower == h || (lower.len() < 56 && lower.contains(h)) {
            return String::new();
        }
    }

    // Reject degenerate Whisper repetition loops (e.g. "gracias gracias gracias gracias")
    if is_repetitive_hallucination(&normalized) {
        return String::new();
    }

    normalized
}

/// Strips duplicate leading words from `next_text` that already appeared at the end of `prev_text`
/// when two consecutive speech chunks overlapped (e.g. 400ms overlap at a 24s hard split).
pub fn deduplicate_overlap_prefix(prev_text: &str, next_text: &str) -> String {
    let normalize_word = |w: &str| -> String {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };

    let prev_words: Vec<String> = prev_text
        .split_whitespace()
        .map(&normalize_word)
        .filter(|w| !w.is_empty())
        .collect();
    let next_raw: Vec<&str> = next_text.split_whitespace().collect();
    let next_norm: Vec<String> = next_raw.iter().map(|w| normalize_word(w)).collect();

    if prev_words.is_empty() || next_raw.is_empty() {
        return next_text.trim().to_string();
    }

    let max_k = prev_words.len().min(next_raw.len()).min(6);
    let mut matched_k = 0usize;
    for k in (1..=max_k).rev() {
        let prev_suffix = &prev_words[prev_words.len() - k..];
        let next_prefix = &next_norm[..k];
        if next_prefix.iter().all(|w| !w.is_empty()) && prev_suffix == next_prefix {
            matched_k = k;
            break;
        }
    }

    if matched_k == 0 {
        return next_text.trim().to_string();
    }

    let remaining = next_raw[matched_k..].join(" ");
    let trimmed = remaining
        .trim_start_matches(|c: char| matches!(c, ',' | ';' | ':' | '.' | '-' | '—' | ' '))
        .trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Capitalize first letter if stripping left a lowercase sentence continuation
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => {
            format!("{}{}", first.to_uppercase(), chars.as_str())
        }
        _ => trimmed.to_string(),
    }
}

fn is_repetitive_hallucination(text: &str) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();

    if words.len() < 4 {
        return false;
    }

    // 1. Same single word repeated consecutively: reject only when it dominates the turn
    // (or runs 6+ times), so natural speech like "sí, sí, sí, sí, entonces vamos a..." isn't lost!
    let mut run = 1usize;
    let mut max_run = 1usize;
    for i in 1..words.len() {
        if words[i] == words[i - 1] {
            run += 1;
            if run > max_run {
                max_run = run;
            }
        } else {
            run = 1;
        }
    }
    if max_run >= 6 || (max_run >= 4 && max_run * 2 >= words.len()) {
        return true;
    }

    // 2. Repeated 2-word or 3-word n-gram loop covering most of the output
    for n in [2usize, 3usize] {
        if words.len() >= n * 3 {
            let mut repeats = 0usize;
            let mut idx = 0usize;
            while idx + n * 2 <= words.len() {
                if words[idx..idx + n] == words[idx + n..idx + n * 2] {
                    repeats += 1;
                    idx += n;
                } else {
                    idx += 1;
                }
            }
            if repeats >= 2 && (repeats + 1) * n * 10 >= words.len() * 6 {
                return true;
            }
        }
    }

    false
}

pub type SharedWhisperEngine = Arc<WhisperEngine>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preprocess_normalizes_quiet_speech_and_ignores_isolated_click() {
        // Quiet 440 Hz tone (~0.015 RMS) with DC offset + a single loud keyboard click spike
        let sr = 16000;
        let mut samples: Vec<f32> = (0..sr)
            .map(|i| 0.05 + 0.02 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin())
            .collect();
        // Inject 10ms loud click spike at start
        for s in &mut samples[100..260] {
            *s = 0.95;
        }
        let processed = preprocess_audio_for_whisper(&samples);
        assert!(processed.len() > samples.len());
        let mean = processed.iter().sum::<f32>() / processed.len() as f32;
        assert!(mean.abs() < 0.02, "DC offset should be removed (mean={})", mean);
        // Check steady speech region (second half) was still amplified cleanly despite the spike!
        let tail = &processed[processed.len() / 2..processed.len() - 2500];
        let tail_rms = (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt();
        assert!(
            tail_rms > 0.05,
            "Speech loudness should not be crushed by an isolated click (tail_rms={})",
            tail_rms
        );
    }

    #[test]
    fn filters_whisper_hallucinations_without_dropping_natural_sentences() {
        assert_eq!(
            clean_whisper_output("Subtítulos realizados por la comunidad de Amara.org"),
            ""
        );
        assert_eq!(
            clean_whisper_output("gracias, gracias, gracias, gracias"),
            ""
        );
        assert_eq!(
            clean_whisper_output("you know you know you know you know"),
            ""
        );
        // Natural sentence with brief verbal repetition must NOT be discarded
        assert_eq!(
            clean_whisper_output(
                "Sí, sí, sí, sí, totalmente de acuerdo, revisamos el deploy mañana a las diez."
            ),
            "Sí, sí, sí, sí, totalmente de acuerdo, revisamos el deploy mañana a las diez."
        );
        assert_eq!(
            clean_whisper_output("Perfecto, revisamos el deploy mañana a las diez."),
            "Perfecto, revisamos el deploy mañana a las diez."
        );
    }

    #[test]
    fn builds_compact_initial_prompt_with_glossary_and_tail() {
        let p = build_whisper_prompt(
            "Sync BranFlow",
            "BranFlow, Linear, PR, deploy",
            "Confirmamos que el deploy sale el jueves.",
        );
        assert!(p.contains("Sync BranFlow"));
        assert!(p.contains("BranFlow, Linear, PR, deploy"));
        assert!(p.contains("deploy sale el jueves"));
    }

    #[test]
    fn recommends_whisper_model_based_on_hardware_specs() {
        assert_eq!(recommend_whisper_model(true, 32), "large-v3");
        assert_eq!(recommend_whisper_model(true, 24), "large-v3");
        assert_eq!(recommend_whisper_model(true, 16), "large-v3-q5");
        assert_eq!(recommend_whisper_model(true, 8), "large-v3-turbo-q5");
        assert_eq!(recommend_whisper_model(false, 16), "small");
        assert_eq!(recommend_whisper_model(false, 8), "base");
    }

    #[test]
    fn deduplicates_overlapping_boundary_words_cleanly() {
        assert_eq!(
            deduplicate_overlap_prefix(
                "Entonces revisamos el deploy mañana",
                "el deploy mañana a las diez en punto."
            ),
            "A las diez en punto."
        );
        assert_eq!(
            deduplicate_overlap_prefix(
                "We should ship the fix today.",
                "Today, we also update the docs."
            ),
            "We also update the docs."
        );
        assert_eq!(
            deduplicate_overlap_prefix("Perfecto gracias", "Perfecto, gracias."),
            ""
        );
        assert_eq!(
            deduplicate_overlap_prefix("Primera frase completa.", "Segunda frase distinta."),
            "Segunda frase distinta."
        );
    }
}
