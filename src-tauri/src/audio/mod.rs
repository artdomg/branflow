use std::ffi::{c_void, CStr};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Deserialize;

use crate::models::{ActiveCallApp, AudioDeviceInfo};

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSource {
    Mic,
    System,
}

impl AudioSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            AudioSource::Mic => "mic",
            AudioSource::System => "system",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioPacket {
    pub source: AudioSource,
    pub samples_16k: Vec<f32>,
    pub rms: f32,
}

/// Linear resampler from arbitrary sample rate to 16 kHz mono f32.
pub fn resample_to_16k(input: &[f32], src_rate: f64) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    if (src_rate - TARGET_SAMPLE_RATE as f64).abs() < 1.0 {
        return input.to_vec();
    }
    let ratio = src_rate / TARGET_SAMPLE_RATE as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    if out_len == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = input[idx.min(input.len() - 1)];
        let s1 = input[(idx + 1).min(input.len() - 1)];
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

pub fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    if let Ok(iter) = host.input_devices() {
        for dev in iter {
            if let Ok(name) = dev.name() {
                devices.push(AudioDeviceInfo {
                    is_default: name == default_name,
                    name,
                });
            }
        }
    }
    devices
}

pub struct MicCapture {
    _stream: cpal::Stream,
    #[allow(dead_code)]
    pub device_name: String,
}

// cpal::Stream on macOS CoreAudio is safe to drop from controller thread wrapped in Mutex
unsafe impl Send for MicCapture {}

impl MicCapture {
    pub fn start(
        preferred_device_name: Option<&str>,
        tx: Sender<AudioPacket>,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = if let Some(wanted) = preferred_device_name.filter(|s| !s.is_empty()) {
            host.input_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(wanted)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| anyhow!("No se encontro ningun microfono disponible en el sistema."))?;

        let device_name = device.name().unwrap_or_else(|_| "Microfono".to_string());
        let supported_config = device
            .default_input_config()
            .context("No se pudo obtener la configuracion del microfono")?;

        let sample_rate = supported_config.sample_rate().0 as f64;
        let channels = supported_config.channels() as usize;
        let sample_format = supported_config.sample_format();
        let config: cpal::StreamConfig = supported_config.into();

        let err_fn = |err| {
            log::error!("Error en stream de microfono: {}", err);
        };

        let tx_arc = Arc::new(Mutex::new(tx));

        let stream = match sample_format {
            cpal::SampleFormat::F32 => {
                let tx_c = tx_arc.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        push_mic_samples(data, channels, sample_rate, &tx_c);
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::I16 => {
                let tx_c = tx_arc.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let floats: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                        push_mic_samples(&floats, channels, sample_rate, &tx_c);
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::U16 => {
                let tx_c = tx_arc.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        let floats: Vec<f32> =
                            data.iter().map(|&s| (s as f32 / 32768.0) - 1.0).collect();
                        push_mic_samples(&floats, channels, sample_rate, &tx_c);
                    },
                    err_fn,
                    None,
                )?
            }
            other => {
                return Err(anyhow!("Formato de audio de microfono no soportado: {:?}", other));
            }
        };

        stream
            .play()
            .context("No se pudo iniciar la captura de microfono")?;

        Ok(Self {
            _stream: stream,
            device_name,
        })
    }
}

fn push_mic_samples(
    interleaved: &[f32],
    channels: usize,
    sample_rate: f64,
    tx: &Arc<Mutex<Sender<AudioPacket>>>,
) {
    let channels = channels.max(1);
    let mono: Vec<f32> = if channels == 1 {
        interleaved.to_vec()
    } else {
        interleaved
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    let samples_16k = resample_to_16k(&mono, sample_rate);
    if samples_16k.is_empty() {
        return;
    }
    let rms = compute_rms(&samples_16k);
    if let Ok(guard) = tx.lock() {
        let _ = guard.send(AudioPacket {
            source: AudioSource::Mic,
            samples_16k,
            rms,
        });
    }
}

// =========================================================================
// macOS Native Core Audio Process Tap (System Audio without Bots/BlackHole)
// =========================================================================

#[cfg(target_os = "macos")]
mod macos_ffi {
    use std::ffi::{c_char, c_void};

    #[repr(C)]
    pub struct CNSystemTapHandle {
        _private: [u8; 0],
    }

    pub type CNAudioCallback =
        extern "C" fn(samples: *const f32, count: u32, sample_rate: f64, user_data: *mut c_void);

    extern "C" {
        pub fn cn_system_tap_start(
            target_process_object_id: u32,
            callback: CNAudioCallback,
            user_data: *mut c_void,
            out_error_code: *mut i32,
        ) -> *mut CNSystemTapHandle;
        pub fn cn_system_tap_stop(handle: *mut CNSystemTapHandle);
        pub fn cn_list_audio_processes_json() -> *mut c_char;
        pub fn cn_free_cstr(ptr: *mut c_char);
        pub fn cn_mic_permission_status() -> i32;
    }
}

#[cfg(target_os = "macos")]
struct TapCallbackContext {
    tx: Mutex<Sender<AudioPacket>>,
}

#[cfg(target_os = "macos")]
extern "C" fn system_tap_audio_trampoline(
    samples: *const f32,
    count: u32,
    sample_rate: f64,
    user_data: *mut c_void,
) {
    if samples.is_null() || count == 0 || user_data.is_null() {
        return;
    }
    unsafe {
        let ctx = &*(user_data as *const TapCallbackContext);
        let slice = std::slice::from_raw_parts(samples, count as usize);
        let samples_16k = resample_to_16k(slice, sample_rate);
        if samples_16k.is_empty() {
            return;
        }
        let rms = compute_rms(&samples_16k);
        if let Ok(guard) = ctx.tx.lock() {
            let _ = guard.send(AudioPacket {
                source: AudioSource::System,
                samples_16k,
                rms,
            });
        }
    }
}

pub struct SystemAudioTap {
    #[cfg(target_os = "macos")]
    handle: *mut macos_ffi::CNSystemTapHandle,
    #[cfg(target_os = "macos")]
    ctx_ptr: *mut TapCallbackContext,
}

unsafe impl Send for SystemAudioTap {}

impl SystemAudioTap {
    #[cfg(target_os = "macos")]
    pub fn start(target_process_object_id: u32, tx: Sender<AudioPacket>) -> Result<Self> {
        let ctx = Box::new(TapCallbackContext { tx: Mutex::new(tx) });
        let ctx_ptr = Box::into_raw(ctx);
        let mut err_code: i32 = 0;

        let handle = unsafe {
            macos_ffi::cn_system_tap_start(
                target_process_object_id,
                system_tap_audio_trampoline,
                ctx_ptr as *mut c_void,
                &mut err_code,
            )
        };

        if handle.is_null() {
            unsafe {
                drop(Box::from_raw(ctx_ptr));
            }
            return Err(anyhow!(
                "No se pudo activar la captura de audio del sistema (OSStatus {}). Verifica el permiso 'Audio del sistema' en Ajustes del Sistema > Privacidad y seguridad.",
                err_code
            ));
        }

        Ok(Self { handle, ctx_ptr })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start(_target_process_object_id: u32, _tx: Sender<AudioPacket>) -> Result<Self> {
        Err(anyhow!(
            "La captura nativa sin driver virtual esta disponible en macOS 14.2+."
        ))
    }
}

impl Drop for SystemAudioTap {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            if !self.handle.is_null() {
                macos_ffi::cn_system_tap_stop(self.handle);
                self.handle = std::ptr::null_mut();
            }
            if !self.ctx_ptr.is_null() {
                drop(Box::from_raw(self.ctx_ptr));
                self.ctx_ptr = std::ptr::null_mut();
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAudioProc {
    pid: i32,
    object_id: u32,
    bundle_id: String,
    is_output_active: bool,
    is_input_active: bool,
}

pub fn list_active_call_apps() -> Vec<ActiveCallApp> {
    #[cfg(target_os = "macos")]
    {
        let json_str = unsafe {
            let ptr = macos_ffi::cn_list_audio_processes_json();
            if ptr.is_null() {
                return Vec::new();
            }
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            macos_ffi::cn_free_cstr(ptr);
            s
        };

        let raw_procs: Vec<RawAudioProc> = serde_json::from_str(&json_str).unwrap_or_default();
        let mut apps = Vec::new();

        for p in raw_procs {
            if let Some((display_name, platform)) = classify_call_bundle(&p.bundle_id) {
                apps.push(ActiveCallApp {
                    pid: p.pid,
                    object_id: p.object_id,
                    bundle_id: p.bundle_id,
                    display_name: display_name.to_string(),
                    platform: platform.to_string(),
                    is_output_active: p.is_output_active,
                    is_input_active: p.is_input_active,
                });
            }
        }
        apps
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

pub fn mic_permission_status() -> String {
    #[cfg(target_os = "macos")]
    {
        match unsafe { macos_ffi::cn_mic_permission_status() } {
            3 => "authorized".to_string(),
            2 => "denied".to_string(),
            1 => "restricted".to_string(),
            _ => "not_determined".to_string(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        "authorized".to_string()
    }
}

fn classify_call_bundle(bundle_id: &str) -> Option<(&'static str, &'static str)> {
    let lower = bundle_id.to_lowercase();
    if lower.contains("zoom") {
        Some(("Zoom", "zoom"))
    } else if lower.contains("teams") {
        Some(("Microsoft Teams", "teams"))
    } else if lower.contains("slack") {
        Some(("Slack Huddle", "slack"))
    } else if lower.contains("discord") {
        Some(("Discord", "other"))
    } else if lower.contains("facetime") {
        Some(("FaceTime", "other"))
    } else if lower.contains("webex") {
        Some(("Webex", "other"))
    } else if lower.contains("google.chrome") || lower.contains("chrome.helper") {
        Some(("Google Chrome (Meet)", "google_meet"))
    } else if lower.contains("thebrowser.browser") {
        Some(("Arc (Meet)", "google_meet"))
    } else if lower.contains("brave.browser") {
        Some(("Brave (Meet)", "google_meet"))
    } else if lower.contains("apple.safari") {
        Some(("Safari (Meet)", "google_meet"))
    } else if lower.contains("mozilla.firefox") {
        Some(("Firefox (Meet)", "google_meet"))
    } else if lower.contains("microsoft.edgemac") {
        Some(("Microsoft Edge (Meet)", "google_meet"))
    } else {
        None
    }
}

/// Decodes a local WAV or media file (mp3, m4a, ogg, flac, webm via ffmpeg) into 16 kHz mono f32 samples.
pub fn decode_audio_file_to_16k_mono(path: &Path) -> Result<Vec<f32>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "wav" {
        if let Ok(samples) = decode_wav_direct(path) {
            return Ok(samples);
        }
    }

    // Fallback or non-wav: invoke ffmpeg to convert cleanly to 16kHz mono float32 PCM WAV in temp file
    let tmp_wav = std::env::temp_dir().join(format!(
        "branflow_import_{}.wav",
        uuid::Uuid::new_v4()
    ));

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-i",
            path.to_str().ok_or_else(|| anyhow!("Ruta de archivo invalida"))?,
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_f32le",
            tmp_wav.to_str().unwrap(),
        ])
        .output()
        .context("No se pudo ejecutar ffmpeg para decodificar el archivo de audio")?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        let _ = std::fs::remove_file(&tmp_wav);
        return Err(anyhow!("ffmpeg no pudo leer el audio: {}", stderr));
    }

    let samples = decode_wav_direct(&tmp_wav);
    let _ = std::fs::remove_file(&tmp_wav);
    samples
}

fn decode_wav_direct(path: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;

    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .filter_map(|s| s.ok())
            .collect(),
        hound::SampleFormat::Int => {
            let max_val = (1i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i32>()
                .filter_map(|s| s.ok())
                .map(|s| s as f32 / max_val)
                .collect()
        }
    };

    let mono: Vec<f32> = if channels == 1 {
        interleaved
    } else {
        interleaved
            .chunks_exact(channels)
            .map(|c| c.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    Ok(resample_to_16k(&mono, spec.sample_rate as f64))
}
