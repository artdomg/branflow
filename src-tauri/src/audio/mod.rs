use std::ffi::{c_void, CStr};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Mono f32 PCM samples at `sample_rate`.
    pub samples: Vec<f32>,
    pub sample_rate: f64,
}

// =========================================================================
// Anti-Aliased Stateful Polyphase Windowed-Sinc Resampler (to 16 kHz mono)
// =========================================================================

const RESAMPLER_PHASES: usize = 128;

/// Continuous, click-free polyphase Blackman-windowed sinc resampler.
/// Maintains phase and sample history across arbitrary audio callback sizes (e.g., 256 / 512 frames)
/// and applies a sharp anti-aliasing low-pass filter (~7.2 kHz for 16 kHz output) before decimation,
/// adapting seamlessly if the input device changes sample rate mid-call (e.g., AirPods 48 kHz -> 24 kHz).
pub struct StreamingResampler {
    target_rate: f64,
    src_rate: f64,
    ratio: f64,
    half_taps: usize,
    kernels: Vec<Vec<f32>>,
    buf: Vec<f32>,
    pos: f64,
}

impl StreamingResampler {
    pub fn new(target_rate: f64) -> Self {
        Self {
            target_rate,
            src_rate: 0.0,
            ratio: 1.0,
            half_taps: 0,
            kernels: Vec::new(),
            buf: Vec::new(),
            pos: 0.0,
        }
    }

    fn configure_for_rate(&mut self, src_rate: f64) {
        self.src_rate = src_rate;
        self.ratio = src_rate / self.target_rate;
        self.buf.clear();

        if (src_rate - self.target_rate).abs() < 1.0 {
            self.half_taps = 0;
            self.kernels.clear();
            self.pos = 0.0;
            return;
        }

        // Cutoff at 0.45 * target Nyquist (~7.2 kHz for 16 kHz output) prevents aliasing foldback
        let fc = if self.ratio > 1.0 {
            0.45 / self.ratio
        } else {
            0.45
        };
        let half_taps = (8.0 * self.ratio.max(1.0)).ceil().clamp(16.0, 48.0) as usize;
        let tap_len = 2 * half_taps + 1;
        let win_radius = half_taps as f64 + 1.0;

        let mut kernels = Vec::with_capacity(RESAMPLER_PHASES);
        for p in 0..RESAMPLER_PHASES {
            let frac = p as f64 / RESAMPLER_PHASES as f64;
            let mut taps = Vec::with_capacity(tap_len);
            let mut sum = 0.0f64;
            for j in 0..tap_len {
                let offset = j as isize - half_taps as isize;
                let d = offset as f64 - frac;
                let sinc = if d.abs() < 1e-9 {
                    2.0 * fc
                } else {
                    (2.0 * std::f64::consts::PI * fc * d).sin() / (std::f64::consts::PI * d)
                };
                let u = d / win_radius;
                let win = if u.abs() >= 1.0 {
                    0.0
                } else {
                    0.42 + 0.50 * (std::f64::consts::PI * u).cos()
                        + 0.08 * (2.0 * std::f64::consts::PI * u).cos()
                };
                let val = sinc * win;
                taps.push(val);
                sum += val;
            }
            let norm = if sum.abs() > 1e-12 { 1.0 / sum } else { 1.0 };
            kernels.push(taps.into_iter().map(|v| (v * norm) as f32).collect());
        }

        self.half_taps = half_taps;
        self.kernels = kernels;
        // Seed causal zero-history so output aligns with sample 0 cleanly without startup click
        self.buf.resize(half_taps, 0.0);
        self.pos = half_taps as f64;
    }

    pub fn push(&mut self, input: &[f32], src_rate: f64) -> Vec<f32> {
        if input.is_empty() || src_rate <= 100.0 {
            return Vec::new();
        }
        if (src_rate - self.src_rate).abs() >= 1.0 {
            self.configure_for_rate(src_rate);
        }
        if self.half_taps == 0 {
            return input.to_vec();
        }

        self.buf.extend_from_slice(input);
        let est_out = ((input.len() as f64) / self.ratio).ceil() as usize + 2;
        let mut out = Vec::with_capacity(est_out);

        let ht = self.half_taps;
        let buf_len = self.buf.len();

        while (self.pos.floor() as usize) + ht + 1 < buf_len {
            let mut idx = self.pos.floor() as usize;
            let mut phase = ((self.pos - idx as f64) * RESAMPLER_PHASES as f64).round() as usize;
            if phase >= RESAMPLER_PHASES {
                idx += 1;
                phase = 0;
            }
            if idx + ht >= buf_len {
                break;
            }
            let kernel = &self.kernels[phase];
            let slice = &self.buf[idx - ht..=idx + ht];
            let mut acc = 0.0f32;
            for (&s, &k) in slice.iter().zip(kernel.iter()) {
                acc += s * k;
            }
            out.push(acc);
            self.pos += self.ratio;
        }

        // Compact consumed history while keeping `ht` lookback samples
        let floor_pos = self.pos.floor() as usize;
        if floor_pos > ht + 256 {
            let drop_n = floor_pos - ht;
            self.buf.drain(0..drop_n);
            self.pos -= drop_n as f64;
        }

        out
    }

    /// Flushes the final filter tail (used for offline whole-file resampling).
    pub fn flush(&mut self) -> Vec<f32> {
        if self.half_taps == 0 || self.buf.len() <= self.half_taps {
            return Vec::new();
        }
        let pad = vec![0.0f32; self.half_taps + 2];
        let sr = self.src_rate;
        self.push(&pad, sr)
    }
}

/// Anti-aliased windowed-sinc resampler from arbitrary sample rate to 16 kHz mono f32.
pub fn resample_to_16k(input: &[f32], src_rate: f64) -> Vec<f32> {
    if input.is_empty() || src_rate <= 100.0 {
        return Vec::new();
    }
    if (src_rate - TARGET_SAMPLE_RATE as f64).abs() < 1.0 {
        return input.to_vec();
    }
    let mut r = StreamingResampler::new(TARGET_SAMPLE_RATE as f64);
    let mut out = r.push(input, src_rate);
    out.extend(r.flush());
    let expected = ((input.len() as f64) / (src_rate / TARGET_SAMPLE_RATE as f64)).round() as usize;
    if out.len() > expected {
        out.truncate(expected);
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
    device_name: String,
    sample_rate: f64,
    stream_failed: Arc<AtomicBool>,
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

        let stream_failed = Arc::new(AtomicBool::new(false));
        let err_flag = stream_failed.clone();
        let err_dev = device_name.clone();
        let err_fn = move |err| {
            log::error!("Error en stream de microfono ({}): {}", err_dev, err);
            err_flag.store(true, Ordering::Relaxed);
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

        log::info!(
            "MicCapture iniciado: '{}' ({:.0} Hz, {} ch)",
            device_name,
            sample_rate,
            channels
        );

        Ok(Self {
            _stream: stream,
            device_name,
            sample_rate,
            stream_failed,
        })
    }

    pub fn has_failed(&self) -> bool {
        self.stream_failed.load(Ordering::Relaxed)
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    #[allow(dead_code)]
    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }
}

fn push_mic_samples(
    interleaved: &[f32],
    channels: usize,
    sample_rate: f64,
    tx: &Arc<Mutex<Sender<AudioPacket>>>,
) {
    if interleaved.is_empty() {
        return;
    }
    let channels = channels.max(1);
    let mono: Vec<f32> = if channels == 1 {
        interleaved.to_vec()
    } else {
        interleaved
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    if mono.is_empty() {
        return;
    }
    if let Ok(guard) = tx.lock() {
        let _ = guard.send(AudioPacket {
            source: AudioSource::Mic,
            samples: mono,
            sample_rate,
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
        pub fn cn_system_tap_needs_restart(handle: *mut CNSystemTapHandle) -> bool;
        pub fn cn_system_tap_callback_count(handle: *mut CNSystemTapHandle) -> u64;
        pub fn cn_system_tap_current_sample_rate(handle: *mut CNSystemTapHandle) -> f64;
        pub fn cn_is_default_output_headphones() -> bool;
        pub fn cn_default_input_device_signature() -> *mut c_char;
        pub fn cn_list_audio_processes_json() -> *mut c_char;
        pub fn cn_free_cstr(ptr: *mut c_char);
        pub fn cn_mic_permission_status() -> i32;
        pub fn cn_request_mic_permission() -> i32;
        pub fn cn_system_memory_bytes() -> u64;
        pub fn cn_system_chip_name() -> *mut c_char;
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
        if let Ok(guard) = ctx.tx.lock() {
            let _ = guard.send(AudioPacket {
                source: AudioSource::System,
                samples: slice.to_vec(),
                sample_rate,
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

        let live_sr = unsafe { macos_ffi::cn_system_tap_current_sample_rate(handle) };
        log::info!(
            "SystemAudioTap iniciado (target={}, sample_rate={:.0} Hz)",
            target_process_object_id,
            live_sr
        );

        Ok(Self { handle, ctx_ptr })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start(_target_process_object_id: u32, _tx: Sender<AudioPacket>) -> Result<Self> {
        Err(anyhow!(
            "La captura nativa sin driver virtual esta disponible en macOS 14.2+."
        ))
    }

    pub fn needs_restart(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            if self.handle.is_null() {
                return false;
            }
            unsafe { macos_ffi::cn_system_tap_needs_restart(self.handle) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    pub fn callback_count(&self) -> u64 {
        #[cfg(target_os = "macos")]
        {
            if self.handle.is_null() {
                return 0;
            }
            unsafe { macos_ffi::cn_system_tap_callback_count(self.handle) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            0
        }
    }

    #[allow(dead_code)]
    pub fn current_sample_rate(&self) -> f64 {
        #[cfg(target_os = "macos")]
        {
            if self.handle.is_null() {
                return 0.0;
            }
            unsafe { macos_ffi::cn_system_tap_current_sample_rate(self.handle) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            0.0
        }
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

pub fn is_default_output_headphones() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { macos_ffi::cn_is_default_output_headphones() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn default_input_device_signature() -> String {
    #[cfg(target_os = "macos")]
    {
        unsafe {
            let ptr = macos_ffi::cn_default_input_device_signature();
            if ptr.is_null() {
                return String::new();
            }
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            macos_ffi::cn_free_cstr(ptr);
            s
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        String::new()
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

pub fn ensure_mic_permission_requested() -> String {
    #[cfg(target_os = "macos")]
    {
        match unsafe { macos_ffi::cn_request_mic_permission() } {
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

pub fn system_memory_gb() -> u32 {
    #[cfg(target_os = "macos")]
    {
        let bytes = unsafe { macos_ffi::cn_system_memory_bytes() };
        if bytes > 0 {
            return ((bytes as f64) / (1024.0 * 1024.0 * 1024.0)).round() as u32;
        }
    }
    16
}

pub fn system_chip_name() -> String {
    #[cfg(target_os = "macos")]
    {
        unsafe {
            let ptr = macos_ffi::cn_system_chip_name();
            if !ptr.is_null() {
                let s = CStr::from_ptr(ptr).to_string_lossy().trim().to_string();
                macos_ffi::cn_free_cstr(ptr);
                if !s.is_empty() {
                    return s;
                }
            }
        }
    }
    if std::env::consts::ARCH == "aarch64" {
        "Apple Silicon".to_string()
    } else {
        std::env::consts::ARCH.to_string()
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
        .env("PATH", crate::integrations::enriched_path())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn streaming_resampler_is_click_free_across_512_frame_packets_at_48k_and_24k() {
        for &src_rate in &[48_000.0f64, 24_000.0f64, 44_100.0f64] {
            let total_src = (src_rate as usize) * 2; // 2 seconds
            let input: Vec<f32> = (0..total_src)
                .map(|i| (2.0 * PI * 440.0 * i as f32 / src_rate as f32).sin() * 0.6)
                .collect();

            let mut r_stream = StreamingResampler::new(16_000.0);
            let mut streamed = Vec::new();
            for chunk in input.chunks(512) {
                streamed.extend(r_stream.push(chunk, src_rate));
            }
            streamed.extend(r_stream.flush());

            let whole = resample_to_16k(&input, src_rate);
            let n = streamed.len().min(whole.len());
            // Exact length (~32,000 samples for 2s at 16 kHz, no dropped fractional samples!)
            assert!(
                (n as i64 - 32_000).abs() <= 4,
                "Expected ~32000 samples for {} Hz, got {}",
                src_rate,
                n
            );
            // Bit-identical interior between packet-streamed and whole-buffer resampling
            let max_diff = streamed[..n]
                .iter()
                .zip(whole[..n].iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(
                max_diff < 1e-5,
                "Packet chunking introduced discontinuity at {} Hz (max_diff={})",
                src_rate,
                max_diff
            );
        }
    }

    #[test]
    fn streaming_resampler_suppresses_aliasing_above_nyquist() {
        // 14 kHz tone at 48 kHz is above 16 kHz Nyquist (8 kHz); naive linear resampling aliases it to 2 kHz.
        let src_rate = 48_000.0f64;
        let n = 48_000usize;
        let high_tone: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * 14_000.0 * i as f32 / src_rate as f32).sin())
            .collect();
        let out = resample_to_16k(&high_tone, src_rate);
        // Ignore tiny edge transients; steady-state aliased energy must be < -45 dB (< 0.006 RMS)
        let steady = &out[200..out.len() - 200];
        let aliased_rms = compute_rms(steady);
        assert!(
            aliased_rms < 0.006,
            "14 kHz tone should be strongly rejected before 16 kHz decimation (rms={})",
            aliased_rms
        );

        // Meanwhile a 1 kHz speech-band tone should pass through at full amplitude
        let pass_tone: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * 1_000.0 * i as f32 / src_rate as f32).sin())
            .collect();
        let out_pass = resample_to_16k(&pass_tone, src_rate);
        let pass_rms = compute_rms(&out_pass[200..out_pass.len() - 200]);
        assert!(
            (pass_rms - 0.7071).abs() < 0.02,
            "1 kHz passband tone should preserve amplitude (rms={})",
            pass_rms
        );
    }

    #[test]
    fn streaming_resampler_handles_mid_stream_rate_switch() {
        let mut r = StreamingResampler::new(16_000.0);
        let sig_48k: Vec<f32> = (0..24_000)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
            .collect();
        let out1 = r.push(&sig_48k, 48_000.0);
        // Simulate AirPods switching from 48 kHz A2DP to 24 kHz HFP mid-call
        let sig_24k: Vec<f32> = (0..12_000)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 24_000.0).sin() * 0.5)
            .collect();
        let out2 = r.push(&sig_24k, 24_000.0);

        assert!((out1.len() as i64 - 8_000).abs() < 40);
        assert!((out2.len() as i64 - 8_000).abs() < 40);
    }
}
