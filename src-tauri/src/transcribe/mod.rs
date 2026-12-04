pub mod cleanup;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::audio::TARGET_SAMPLE_RATE;
use crate::models::{AppSettings, ModelDownloadProgress, WhisperModelInfo};

pub fn available_models(models_dir: &Path) -> Vec<WhisperModelInfo> {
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
            "Whisper Base (Recomendado)",
            "ggml-base.bin",
            148,
            "Equilibrio optimo entre velocidad en tiempo real y precision en espanol e ingles.",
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
            "Maxima calidad en Apple Silicon (Metal) con gran velocidad y precision en espanol.",
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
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

pub async fn download_whisper_model(
    app: AppHandle,
    models_dir: PathBuf,
    model_id: String,
) -> Result<String> {
    std::fs::create_dir_all(&models_dir)?;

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
/// custom glossary/vocabulary terms, and the trailing words of the recent transcript.
pub fn build_whisper_prompt(
    meeting_title: &str,
    custom_vocabulary: &str,
    recent_tail: &str,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let title = meeting_title.trim();
    if !title.is_empty() && !title.eq_ignore_ascii_case("nueva llamada") && !title.eq_ignore_ascii_case("new call") {
        parts.push(title.to_string());
    }

    let vocab_terms: Vec<&str> = custom_vocabulary
        .split(|c: char| c == ',' || c == '\n' || c == ';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(24)
        .collect();
    if !vocab_terms.is_empty() {
        parts.push(vocab_terms.join(", "));
    }

    let tail = recent_tail.trim();
    if !tail.is_empty() {
        // Keep only the last ~150 chars so Whisper focuses on immediate conversational continuity
        let tail_chars: Vec<char> = tail.chars().collect();
        let tail_slice: String = if tail_chars.len() > 150 {
            tail_chars[tail_chars.len() - 150..].iter().collect()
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
/// 3. Normalizes active speech loudness to ~-18 dBFS with smooth tanh peak limiting
/// 4. Adds 240 ms silent margins so Whisper's encoder doesn't clip boundary words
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

    // 3. Measure active-speech RMS over 20ms frames and normalize toward -18 dBFS (0.125)
    let frame_len = 320usize;
    let mut max_rms = 0.0f32;
    let mut frame_rms = Vec::new();
    for frame in filtered.chunks(frame_len) {
        if frame.is_empty() {
            continue;
        }
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        if rms > max_rms {
            max_rms = rms;
        }
        frame_rms.push(rms);
    }

    let thresh = (max_rms * 0.25).max(0.005);
    let mut active_sq = 0.0f64;
    let mut active_n = 0usize;
    for r in frame_rms {
        if r >= thresh {
            active_sq += (r as f64) * (r as f64);
            active_n += 1;
        }
    }
    let active_rms = if active_n > 0 {
        (active_sq / active_n as f64).sqrt() as f32
    } else {
        max_rms
    };

    // Only apply meaningful gain when genuine speech is present (avoid boosting pure silence)
    let gain = if active_rms >= 0.006 {
        (0.125 / active_rms).clamp(0.5, 6.5)
    } else {
        1.0
    };

    // 4. Pad with 240ms of silence on both ends + soft peak limiting via tanh
    let pad_samples = ((TARGET_SAMPLE_RATE as usize) * 240) / 1000;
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

pub struct WhisperEngine {
    loaded: Mutex<Option<LoadedModel>>,
}

impl WhisperEngine {
    pub fn new() -> Self {
        Self {
            loaded: Mutex::new(None),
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

        let path_str = model_path
            .to_str()
            .ok_or_else(|| anyhow!("Ruta de modelo Whisper invalida"))?;
        let ctx = WhisperContext::new_with_params(path_str, ctx_params)
            .map_err(|e| anyhow!("No se pudo cargar el modelo Whisper {:?}: {}", model_path, e))?;

        *guard = Some(LoadedModel {
            path: model_path.to_path_buf(),
            ctx,
        });
        Ok(())
    }

    /// Transcribes a 16 kHz mono f32 speech chunk locally using Whisper.cpp (Metal accelerated on macOS).
    /// Returns `Ok(Some((cleaned_text, confidence)))` or `Ok(None)` when silence/hallucination is detected.
    pub fn transcribe_chunk(
        &self,
        model_path: &Path,
        samples_16k: &[f32],
        language: &str,
        initial_prompt: Option<&str>,
    ) -> Result<Option<(String, f32)>> {
        if samples_16k.len() < 4800 {
            return Ok(None);
        }

        let prepared = preprocess_audio_for_whisper(samples_16k);
        if prepared.is_empty() {
            return Ok(None);
        }

        self.ensure_loaded(model_path)?;

        let guard = self.loaded.lock().unwrap();
        let loaded = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Modelo Whisper no cargado"))?;

        let mut state = loaded
            .ctx
            .create_state()
            .map_err(|e| anyhow!("No se pudo crear estado Whisper: {}", e))?;

        // BeamSearch (beam_size=4) + quality thresholds dramatically reduce garbled output vs greedy
        let mut params = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: 4,
            patience: -1.0,
        });
        params.set_n_threads(4);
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
        params.set_no_speech_thold(0.6);

        if let Some(prompt) = initial_prompt.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            params.set_initial_prompt(prompt);
        }

        if language == "auto" || language.trim().is_empty() {
            params.set_language(None);
        } else {
            params.set_language(Some(language));
        }

        state
            .full(params, &prepared)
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
            if no_speech > 0.68 {
                continue;
            }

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

            // Reject uncertain noise hallucinations (high no_speech combined with low confidence)
            if (no_speech > 0.45 && avg_seg_prob < 0.40) || avg_seg_prob < 0.22 {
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

    // 1. Same single word repeated 4+ times consecutively (e.g. "sí sí sí sí")
    let mut run = 1usize;
    for i in 1..words.len() {
        if words[i] == words[i - 1] {
            run += 1;
            if run >= 4 {
                return true;
            }
        } else {
            run = 1;
        }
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
    fn preprocess_normalizes_quiet_speech_and_adds_padding() {
        // Quiet 440 Hz tone (~0.015 RMS) with DC offset
        let sr = 16000;
        let samples: Vec<f32> = (0..sr)
            .map(|i| 0.05 + 0.02 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin())
            .collect();
        let processed = preprocess_audio_for_whisper(&samples);
        assert!(processed.len() > samples.len());
        let mean = processed.iter().sum::<f32>() / processed.len() as f32;
        assert!(mean.abs() < 0.01, "DC offset should be removed (mean={})", mean);
        let peak = processed.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(peak > 0.08 && peak <= 0.98, "Quiet speech should be amplified cleanly (peak={})", peak);
    }

    #[test]
    fn filters_whisper_hallucinations_and_repetition_loops() {
        assert_eq!(clean_whisper_output("Subtítulos realizados por la comunidad de Amara.org"), "");
        assert_eq!(clean_whisper_output("gracias, gracias, gracias, gracias"), "");
        assert_eq!(clean_whisper_output("you know you know you know you know"), "");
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
}
