use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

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
            let downloaded = path.exists() && path.metadata().map(|m| m.len() > 1_000_000).unwrap_or(false);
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
    pub fn transcribe_chunk(
        &self,
        model_path: &Path,
        samples_16k: &[f32],
        language: &str,
    ) -> Result<Option<String>> {
        if samples_16k.len() < 4000 {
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

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(4);
        params.set_translate(false);
        params.set_no_context(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);

        if language == "auto" || language.trim().is_empty() {
            params.set_language(None);
        } else {
            params.set_language(Some(language));
        }

        state
            .full(params, samples_16k)
            .map_err(|e| anyhow!("Error al transcribir segmento: {}", e))?;

        let num_segments = state.full_n_segments();
        let mut combined = String::new();
        for i in 0..num_segments {
            if let Some(seg) = state.get_segment(i) {
                if let Ok(piece) = seg.to_str_lossy() {
                    combined.push_str(piece.as_ref());
                    combined.push(' ');
                }
            }
        }

        let cleaned = clean_whisper_output(&combined);
        if cleaned.is_empty() {
            Ok(None)
        } else {
            Ok(Some(cleaned))
        }
    }
}

fn clean_whisper_output(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Filter out common Whisper silence/music hallucinations
    let lower = trimmed.to_lowercase();
    let hallucinations = [
        "[blank_audio]",
        "[música]",
        "[musica]",
        "[music]",
        "(música)",
        "(musica)",
        "(music)",
        "[aplausos]",
        "[silencio]",
        "[silence]",
        "subtítulos por",
        "subtitulos por",
        "gracias por ver",
        "suscríbete",
        "amara.org",
        "thank you for watching",
    ];

    for h in hallucinations {
        if lower == h || (lower.len() < 42 && lower.contains(h)) {
            return String::new();
        }
    }

    // Collapse repeated whitespace
    let normalized = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // Ignore punctuation-only output
    if !normalized.chars().any(|c| c.is_alphanumeric()) {
        return String::new();
    }

    normalized
}

pub type SharedWhisperEngine = Arc<WhisperEngine>;
