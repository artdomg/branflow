use std::collections::VecDeque;
use std::f32::consts::PI;

use rustfft::{num_complex::Complex, FftPlanner};

use crate::audio::TARGET_SAMPLE_RATE;
use crate::models::{UserVoiceProfile, SPEAKER_PALETTE};

pub const EMBEDDING_DIM: usize = 52;

/// Represents a finalized speech utterance ready for speaker identification & transcription.
#[derive(Debug, Clone)]
pub struct SpeechChunk {
    pub samples: Vec<f32>,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Real-time Voice Activity Detector & Utterance Segmenter operating on 16 kHz mono f32 audio.
pub struct UtteranceSegmenter {
    pre_roll: VecDeque<f32>,
    pre_roll_max: usize,
    active_buffer: Vec<f32>,
    in_speech: bool,
    speech_start_ms: i64,
    silence_samples: usize,
    max_silence_samples: usize,
    min_speech_samples: usize,
    soft_max_speech_samples: usize,
    hard_max_speech_samples: usize,
    soft_pause_samples: usize,
    overlap_samples: usize,
    noise_floor: f32,
    total_samples_seen: u64,
}

impl UtteranceSegmenter {
    pub fn new() -> Self {
        let sr = TARGET_SAMPLE_RATE as usize;
        Self {
            pre_roll: VecDeque::with_capacity(sr / 2),
            pre_roll_max: (sr * 350) / 1000,         // 350ms pre-roll preserves initial consonants
            active_buffer: Vec::with_capacity(sr * 16),
            in_speech: false,
            speech_start_ms: 0,
            silence_samples: 0,
            max_silence_samples: (sr * 900) / 1000,  // 900ms pause closes an utterance naturally
            min_speech_samples: (sr * 450) / 1000,   // Keep brief replies ("yes", "ok") while ignoring blips
            soft_max_speech_samples: sr * 14,        // After 14s, split cleanly on a breath/micro-pause
            hard_max_speech_samples: sr * 24,        // Cap at 24s (safely within Whisper's 30s window)
            soft_pause_samples: (sr * 240) / 1000,   // 240ms dip avoids splitting inside stop consonants
            overlap_samples: (sr * 400) / 1000,      // 400ms overlap on hard splits prevents sliced words
            noise_floor: 0.003,
            total_samples_seen: 0,
        }
    }

    pub fn is_in_speech(&self) -> bool {
        self.in_speech
    }

    /// Feeds 16 kHz mono samples and returns zero or more completed speech chunks.
    pub fn push(&mut self, samples: &[f32], gated: bool) -> Vec<SpeechChunk> {
        let mut out = Vec::new();
        // Process in 20ms frames (320 samples at 16 kHz)
        let frame_size = 320usize;

        for frame in samples.chunks(frame_size) {
            let current_ms = ((self.total_samples_seen * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
            self.total_samples_seen += frame.len() as u64;

            let rms = if gated {
                0.0
            } else {
                let sq: f32 = frame.iter().map(|s| s * s).sum();
                (sq / frame.len().max(1) as f32).sqrt()
            };

            // Adaptive noise floor (kept conservative so steady room hum never masks soft voices)
            if !self.in_speech && !gated {
                self.noise_floor = (self.noise_floor * 0.97 + rms * 0.03).clamp(0.0012, 0.009);
            }

            let speech_thresh = (self.noise_floor * 2.4).max(0.006);
            let is_voiced = !gated && rms >= speech_thresh;

            if is_voiced {
                if !self.in_speech {
                    self.in_speech = true;
                    let pre_ms = ((self.pre_roll.len() as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
                    self.speech_start_ms = (current_ms - pre_ms).max(0);
                    self.active_buffer.clear();
                    self.active_buffer.extend(self.pre_roll.iter().copied());
                }
                self.silence_samples = 0;
                self.active_buffer.extend_from_slice(frame);

                if self.active_buffer.len() >= self.hard_max_speech_samples {
                    let end_ms = ((self.total_samples_seen * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
                    let overlap_len = self.overlap_samples.min(self.active_buffer.len());
                    let tail_overlap =
                        self.active_buffer[self.active_buffer.len() - overlap_len..].to_vec();
                    let chunk_samples = std::mem::take(&mut self.active_buffer);
                    out.push(SpeechChunk {
                        samples: chunk_samples,
                        start_ms: self.speech_start_ms,
                        end_ms,
                    });
                    let overlap_ms =
                        ((overlap_len as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
                    self.active_buffer = tail_overlap;
                    self.speech_start_ms = (end_ms - overlap_ms).max(0);
                }
            } else if self.in_speech {
                self.silence_samples += frame.len();
                self.active_buffer.extend_from_slice(frame);

                // Split cleanly on a 240ms breath/micro-pause once past 14s so we don't chop mid-word
                let hit_soft_pause = self.active_buffer.len() >= self.soft_max_speech_samples
                    && self.silence_samples >= self.soft_pause_samples;

                if self.silence_samples >= self.max_silence_samples || hit_soft_pause {
                    if let Some(chunk) = self.finalize_active(current_ms) {
                        out.push(chunk);
                    }
                }
            } else {
                // Keep rolling pre-roll buffer
                for &s in frame {
                    if self.pre_roll.len() >= self.pre_roll_max {
                        self.pre_roll.pop_front();
                    }
                    self.pre_roll.push_back(s);
                }
            }
        }

        out
    }

    pub fn flush(&mut self) -> Option<SpeechChunk> {
        let current_ms = ((self.total_samples_seen * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
        self.finalize_active(current_ms)
    }

    fn finalize_active(&mut self, current_ms: i64) -> Option<SpeechChunk> {
        let trailing_silence = self.silence_samples;
        self.in_speech = false;
        self.silence_samples = 0;
        let mut buf = std::mem::take(&mut self.active_buffer);

        // Trim excessive trailing silence beyond 220ms so Whisper doesn't get dead-air tails
        // that inflate no_speech_probability or trigger subtitle hallucinations.
        let keep_tail = ((TARGET_SAMPLE_RATE as usize) * 220) / 1000;
        let trim = trailing_silence.saturating_sub(keep_tail);
        if trim > 0 && buf.len() > trim + self.min_speech_samples {
            buf.truncate(buf.len() - trim);
        }

        if buf.len() >= self.min_speech_samples {
            let trimmed_ms = ((trim as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
            let end_ms = (current_ms - trimmed_ms).max(self.speech_start_ms + 350);
            Some(SpeechChunk {
                samples: buf,
                start_ms: self.speech_start_ms,
                end_ms,
            })
        } else {
            None
        }
    }
}

/// Offline VAD splitter for imported audio files (returns natural speaker turns).
pub fn split_audio_into_utterances(samples_16k: &[f32]) -> Vec<SpeechChunk> {
    let mut seg = UtteranceSegmenter::new();
    let mut chunks = seg.push(samples_16k, false);
    if let Some(last) = seg.flush() {
        chunks.push(last);
    }
    chunks
}

// =========================================================================
// Pure-Rust Acoustic Voice Fingerprinting (MFCC + Delta + Pitch F0 + Spectral)
// =========================================================================

pub struct VoiceFingerprint {
    pub embedding: Vec<f32>,
    pub pitch_hz: f32,
}

/// Extracts an L2-normalized 52-dimensional acoustic speaker embedding + median pitch (F0 Hz)
/// from 16 kHz mono f32 speech samples.
pub fn extract_voice_fingerprint(samples: &[f32]) -> VoiceFingerprint {
    let sr = TARGET_SAMPLE_RATE as f32;
    let frame_len = 400usize; // 25ms
    let hop_len = 160usize;   // 10ms
    let fft_len = 512usize;
    let n_mels = 26usize;
    let n_mfcc = 16usize;

    if samples.len() < frame_len * 2 {
        return VoiceFingerprint {
            embedding: vec![0.0; EMBEDDING_DIM],
            pitch_hz: 0.0,
        };
    }

    // 1. Pre-emphasis filter
    let mut pre = Vec::with_capacity(samples.len());
    pre.push(samples[0]);
    for i in 1..samples.len() {
        pre.push(samples[i] - 0.97 * samples[i - 1]);
    }

    // Compute overall RMS to filter out silent padding frames
    let global_rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    let active_thresh = (global_rms * 0.35).max(0.006);

    // Precompute Hamming window
    let window: Vec<f32> = (0..frame_len)
        .map(|n| 0.54 - 0.46 * (2.0 * PI * n as f32 / (frame_len - 1) as f32).cos())
        .collect();

    // Precompute Mel filterbank weights (26 filters over 80..7600 Hz)
    let mel_filters = build_mel_filterbank(n_mels, fft_len, sr, 80.0, 7600.0);

    // Precompute DCT-II matrix for c1..c16 (skipping c0 energy for volume invariance)
    let mut dct = vec![vec![0.0f32; n_mels]; n_mfcc];
    for k in 0..n_mfcc {
        let c_idx = (k + 1) as f32;
        for m in 0..n_mels {
            dct[k][m] = (PI * c_idx * (m as f32 + 0.5) / n_mels as f32).cos();
        }
    }

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(fft_len);
    let mut fft_buf = vec![Complex::new(0.0f32, 0.0f32); fft_len];
    let n_bins = fft_len / 2 + 1;

    let mut frame_mfccs: Vec<[f32; 16]> = Vec::new();
    let mut pitches: Vec<f32> = Vec::new();
    let mut centroids: Vec<f32> = Vec::new();
    let mut rolloffs: Vec<f32> = Vec::new();

    let mut pos = 0usize;
    while pos + frame_len <= samples.len() {
        let raw_frame = &samples[pos..pos + frame_len];
        let f_rms = (raw_frame.iter().map(|s| s * s).sum::<f32>() / frame_len as f32).sqrt();

        if f_rms >= active_thresh {
            let pre_frame = &pre[pos..pos + frame_len];
            for i in 0..frame_len {
                fft_buf[i] = Complex::new(pre_frame[i] * window[i], 0.0);
            }
            for i in frame_len..fft_len {
                fft_buf[i] = Complex::new(0.0, 0.0);
            }
            fft.process(&mut fft_buf);

            // Power spectrum
            let mut power = vec![0.0f32; n_bins];
            let mut total_mag = 0.0f32;
            let mut weighted_freq = 0.0f32;
            let bin_hz = sr / fft_len as f32;

            for b in 0..n_bins {
                let re = fft_buf[b].re;
                let im = fft_buf[b].im;
                let p = (re * re + im * im) / fft_len as f32;
                power[b] = p;
                let mag = p.sqrt();
                total_mag += mag;
                weighted_freq += mag * (b as f32 * bin_hz);
            }

            if total_mag > 1e-7 {
                let centroid = weighted_freq / total_mag;
                centroids.push(centroid);

                let target_energy = total_mag * 0.85;
                let mut acc = 0.0f32;
                let mut rolloff_hz = 0.0f32;
                for b in 0..n_bins {
                    acc += power[b].sqrt();
                    if acc >= target_energy {
                        rolloff_hz = b as f32 * bin_hz;
                        break;
                    }
                }
                rolloffs.push(rolloff_hz);
            }

            // Log Mel energies with adaptive spectral floor (prevents log-zero spikes in narrow Mel bins)
            let max_power = power.iter().copied().fold(0.0f32, f32::max);
            let mel_floor = (max_power * 1e-4).max(1e-9);
            let mut log_mels = vec![0.0f32; n_mels];
            for m in 0..n_mels {
                let mut e = 0.0f32;
                for &(bin, w) in &mel_filters[m] {
                    e += power[bin] * w;
                }
                log_mels[m] = e.max(mel_floor).ln();
            }

            // DCT -> 16 MFCCs (c1..c16)
            let mut mfcc = [0.0f32; 16];
            for k in 0..n_mfcc {
                let mut sum = 0.0f32;
                for m in 0..n_mels {
                    sum += log_mels[m] * dct[k][m];
                }
                mfcc[k] = sum;
            }
            frame_mfccs.push(mfcc);

            // Pitch F0 estimation via normalized autocorrelation (70 Hz .. 360 Hz)
            if let Some(f0) = estimate_frame_pitch(raw_frame, sr) {
                pitches.push(f0);
            }
        }

        pos += hop_len;
    }

    if frame_mfccs.is_empty() {
        return VoiceFingerprint {
            embedding: vec![0.0; EMBEDDING_DIM],
            pitch_hz: 0.0,
        };
    }

    let n = frame_mfccs.len() as f32;

    // Mean MFCC (16 dims)
    let mut mean = [0.0f32; 16];
    for f in &frame_mfccs {
        for k in 0..16 {
            mean[k] += f[k];
        }
    }
    for k in 0..16 {
        mean[k] /= n;
    }

    // Std MFCC (16 dims)
    let mut std = [0.0f32; 16];
    for f in &frame_mfccs {
        for k in 0..16 {
            let d = f[k] - mean[k];
            std[k] += d * d;
        }
    }
    for k in 0..16 {
        std[k] = (std[k] / n).sqrt();
    }

    // Mean absolute Delta MFCC (16 dims)
    let mut delta_mean = [0.0f32; 16];
    if frame_mfccs.len() > 2 {
        let count = (frame_mfccs.len() - 2) as f32;
        for i in 1..(frame_mfccs.len() - 1) {
            for k in 0..16 {
                delta_mean[k] += ((frame_mfccs[i + 1][k] - frame_mfccs[i - 1][k]) * 0.5).abs();
            }
        }
        for k in 0..16 {
            delta_mean[k] /= count;
        }
    }

    // Median Pitch & Pitch Std
    let (median_pitch, pitch_std) = if !pitches.is_empty() {
        pitches.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let med = pitches[pitches.len() / 2];
        let pmean = pitches.iter().sum::<f32>() / pitches.len() as f32;
        let pstd = (pitches.iter().map(|p| (p - pmean).powi(2)).sum::<f32>() / pitches.len() as f32)
            .sqrt();
        (med, pstd)
    } else {
        (0.0, 0.0)
    };

    let mean_centroid = if !centroids.is_empty() {
        centroids.iter().sum::<f32>() / centroids.len() as f32
    } else {
        1500.0
    };

    let mean_rolloff = if !rolloffs.is_empty() {
        rolloffs.iter().sum::<f32>() / rolloffs.len() as f32
    } else {
        3200.0
    };

    // Assemble weighted 52-D feature vector
    // Emphasize low/mid vocal-tract MFCCs (c1..c10) and attenuate higher harmonic-ripple coefficients
    let mut vec = Vec::with_capacity(EMBEDDING_DIM);
    for k in 0..16 {
        let weight = if k < 6 {
            1.35
        } else if k < 10 {
            0.95
        } else {
            0.35
        };
        vec.push(mean[k] * weight);
    }
    for k in 0..16 {
        let weight = if k < 10 { 0.40 } else { 0.15 };
        vec.push(std[k] * weight);
    }
    for k in 0..16 {
        let weight = if k < 10 { 0.25 } else { 0.10 };
        vec.push(delta_mean[k] * weight);
    }

    // Pitch & spectral descriptors (4 dims, carefully scaled relative to MFCC magnitudes)
    let log_pitch = if median_pitch > 50.0 {
        ((median_pitch / 150.0).ln()) * 12.0
    } else {
        0.0
    };
    let norm_pitch_std = (pitch_std / 80.0).clamp(0.0, 3.0) * 2.5;
    let norm_centroid = ((mean_centroid - 1500.0) / 1000.0) * 5.0;
    let norm_rolloff = ((mean_rolloff - 3200.0) / 1500.0) * 4.0;

    vec.push(log_pitch);
    vec.push(norm_pitch_std);
    vec.push(norm_centroid);
    vec.push(norm_rolloff);

    l2_normalize(&mut vec);

    VoiceFingerprint {
        embedding: vec,
        pitch_hz: median_pitch,
    }
}

fn estimate_frame_pitch(frame: &[f32], sr: f32) -> Option<f32> {
    let min_lag = (sr / 360.0).floor() as usize; // ~44 samples
    let max_lag = ((sr / 70.0).ceil() as usize).min(frame.len() / 2); // ~200 samples
    if max_lag <= min_lag {
        return None;
    }

    let mean = frame.iter().sum::<f32>() / frame.len() as f32;
    let centered: Vec<f32> = frame.iter().map(|s| s - mean).collect();

    let energy0: f32 = centered.iter().map(|s| s * s).sum();
    if energy0 < 1e-6 {
        return None;
    }

    let mut corrs = vec![0.0f32; max_lag + 1];
    let mut global_max = 0.0f32;

    for lag in min_lag..=max_lag {
        let len = centered.len() - lag;
        let mut dot = 0.0f32;
        let mut e1 = 0.0f32;
        let mut e2 = 0.0f32;
        for i in 0..len {
            let a = centered[i];
            let b = centered[i + lag];
            dot += a * b;
            e1 += a * a;
            e2 += b * b;
        }
        let denom = (e1 * e2).sqrt();
        if denom > 1e-7 {
            let corr = dot / denom;
            corrs[lag] = corr;
            if corr > global_max {
                global_max = corr;
            }
        }
    }

    // Require clear periodicity for voiced pitch
    if global_max < 0.48 {
        return None;
    }

    // McLeod-style key maximum selection: pick the FIRST local peak >= 0.88 * global_max
    // to prevent octave/sub-harmonic jumps (2*T or 3*T) on higher-pitched voices.
    let peak_thresh = (global_max * 0.88).max(0.48);
    let mut best_lag = 0usize;
    for lag in (min_lag + 1)..max_lag {
        let c = corrs[lag];
        if c >= peak_thresh && c >= corrs[lag - 1] && c >= corrs[lag + 1] {
            best_lag = lag;
            break;
        }
    }

    // Fallback to global maximum if peak sits at boundary
    if best_lag == 0 {
        for lag in min_lag..=max_lag {
            if (corrs[lag] - global_max).abs() < 1e-6 {
                best_lag = lag;
                break;
            }
        }
    }

    if best_lag > 0 {
        Some(sr / best_lag as f32)
    } else {
        None
    }
}

fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0f32.powf(mel / 2595.0) - 1.0)
}

fn build_mel_filterbank(
    n_mels: usize,
    fft_len: usize,
    sr: f32,
    fmin: f32,
    fmax: f32,
) -> Vec<Vec<(usize, f32)>> {
    let mel_min = hz_to_mel(fmin);
    let mel_max = hz_to_mel(fmax);
    let n_points = n_mels + 2;
    let mut bin_points = Vec::with_capacity(n_points);

    for i in 0..n_points {
        let mel = mel_min + (mel_max - mel_min) * (i as f32 / (n_points - 1) as f32);
        let hz = mel_to_hz(mel);
        let bin = ((fft_len as f32 + 1.0) * hz / sr).floor() as usize;
        bin_points.push(bin.min(fft_len / 2));
    }

    let mut filters = Vec::with_capacity(n_mels);
    for m in 0..n_mels {
        let left = bin_points[m];
        let center = bin_points[m + 1];
        let right = bin_points[m + 2];
        let mut weights = Vec::new();

        if center > left {
            for b in left..center {
                let w = (b - left) as f32 / (center - left) as f32;
                if w > 0.0 {
                    weights.push((b, w));
                }
            }
        }
        if right > center {
            for b in center..=right {
                let w = (right - b) as f32 / (right - center) as f32;
                if w > 0.0 {
                    weights.push((b, w));
                }
            }
        }
        filters.push(weights);
    }
    filters
}

pub fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

// =========================================================================
// Online Multi-Speaker Diarizer (for Remote System Audio Channel)
// =========================================================================

#[derive(Debug, Clone)]
pub struct SpeakerCluster {
    pub id: String,
    #[allow(dead_code)]
    pub label: String,
    #[allow(dead_code)]
    pub color: String,
    pub centroid: Vec<f32>,
    pub avg_pitch_hz: f32,
    pub sample_count: usize,
}

#[derive(Debug, Clone)]
pub enum DiarizationMatch {
    Existing {
        speaker_id: String,
        updated_centroid: Vec<f32>,
        updated_pitch_hz: f32,
        sample_count: usize,
        #[allow(dead_code)]
        similarity: f32,
    },
    NewSpeaker {
        suggested_label: String,
        suggested_color: String,
        centroid: Vec<f32>,
        pitch_hz: f32,
    },
}

pub struct OnlineDiarizer {
    clusters: Vec<SpeakerCluster>,
    similarity_threshold: f32,
    max_speakers: usize,
}

impl OnlineDiarizer {
    pub fn new(existing: Vec<SpeakerCluster>, similarity_threshold: f32) -> Self {
        Self {
            clusters: existing,
            similarity_threshold: similarity_threshold.clamp(0.55, 0.94),
            max_speakers: 12,
        }
    }

    pub fn identify(&mut self, samples_16k: &[f32]) -> DiarizationMatch {
        let fp = extract_voice_fingerprint(samples_16k);
        let valid_fp = fp.embedding.iter().any(|&v| v.abs() > 1e-5);

        if !valid_fp {
            if let Some(first) = self.clusters.first() {
                return DiarizationMatch::Existing {
                    speaker_id: first.id.clone(),
                    updated_centroid: first.centroid.clone(),
                    updated_pitch_hz: first.avg_pitch_hz,
                    sample_count: first.sample_count,
                    similarity: 1.0,
                };
            }
        }

        let mut best_idx: Option<usize> = None;
        let mut best_score = -1.0f32;

        for (i, cluster) in self.clusters.iter().enumerate() {
            if cluster.centroid.len() != fp.embedding.len() {
                continue;
            }
            let mut sim = cosine_similarity(&cluster.centroid, &fp.embedding);

            // Pitch sanity adjustment: if both utterances have reliable F0 and differ by > 45%,
            // penalize similarity so distinct pitch registers (e.g. baritone vs soprano) stay cleanly separated.
            if fp.pitch_hz > 60.0 && cluster.avg_pitch_hz > 60.0 {
                let ratio = (fp.pitch_hz / cluster.avg_pitch_hz)
                    .max(cluster.avg_pitch_hz / fp.pitch_hz);
                if ratio > 1.45 {
                    sim -= ((ratio - 1.45) * 0.25).min(0.22);
                } else if ratio < 1.12 {
                    sim += 0.03;
                }
            }

            if sim > best_score {
                best_score = sim;
                best_idx = Some(i);
            }
        }

        let should_match = match best_idx {
            Some(_) => best_score >= self.similarity_threshold || self.clusters.len() >= self.max_speakers,
            None => false,
        };

        if should_match {
            let idx = best_idx.unwrap();
            let cluster = &mut self.clusters[idx];
            let alpha = if cluster.sample_count < 4 { 0.30 } else { 0.16 };
            for (c, &v) in cluster.centroid.iter_mut().zip(fp.embedding.iter()) {
                *c = *c * (1.0 - alpha) + v * alpha;
            }
            l2_normalize(&mut cluster.centroid);
            if fp.pitch_hz > 60.0 {
                cluster.avg_pitch_hz = if cluster.avg_pitch_hz > 60.0 {
                    cluster.avg_pitch_hz * (1.0 - alpha) + fp.pitch_hz * alpha
                } else {
                    fp.pitch_hz
                };
            }
            cluster.sample_count += 1;

            DiarizationMatch::Existing {
                speaker_id: cluster.id.clone(),
                updated_centroid: cluster.centroid.clone(),
                updated_pitch_hz: cluster.avg_pitch_hz,
                sample_count: cluster.sample_count,
                similarity: best_score,
            }
        } else {
            let next_num = self.clusters.len() + 1;
            let color = SPEAKER_PALETTE[(next_num - 1) % SPEAKER_PALETTE.len()].to_string();
            DiarizationMatch::NewSpeaker {
                suggested_label: format!("Participante {}", next_num),
                suggested_color: color,
                centroid: fp.embedding,
                pitch_hz: fp.pitch_hz,
            }
        }
    }

    pub fn register_created_speaker(
        &mut self,
        id: String,
        label: String,
        color: String,
        centroid: Vec<f32>,
        pitch_hz: f32,
    ) {
        self.clusters.push(SpeakerCluster {
            id,
            label,
            color,
            centroid,
            avg_pitch_hz: pitch_hz,
            sample_count: 1,
        });
    }
}

pub struct VoiceVerifyResult {
    pub matched: bool,
    pub score: f32,
    pub chunk_rms: f32,
}

/// Computes the RMS energy over active speech frames (ignoring leading/trailing silence).
pub fn compute_active_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let frame_len = 320usize; // 20ms at 16 kHz
    let mut active_energy = 0.0f64;
    let mut active_count = 0usize;
    let mut max_rms = 0.0f32;
    let mut frame_rms_list = Vec::new();
    for frame in samples.chunks(frame_len) {
        if frame.is_empty() {
            continue;
        }
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        if rms > max_rms {
            max_rms = rms;
        }
        frame_rms_list.push(rms);
    }
    let thresh = (max_rms * 0.25).max(0.006);
    for r in frame_rms_list {
        if r >= thresh {
            active_energy += (r as f64) * (r as f64);
            active_count += 1;
        }
    }
    if active_count == 0 {
        return max_rms;
    }
    (active_energy / active_count as f64).sqrt() as f32
}

/// Verifies whether a microphone speech chunk matches the enrolled local user's voiceprint.
/// Combines 52-D acoustic cosine similarity, F0 pitch consistency, and a gentle far-field check,
/// while automatically relaxing when the user switched to a different microphone (e.g. AirPods vs MacBook mic)
/// so their own voice isn't silently dropped.
pub fn verify_speaker_voiceprint(
    samples: &[f32],
    profile: &UserVoiceProfile,
    strictness: f32,
    active_mic_name: Option<&str>,
) -> VoiceVerifyResult {
    let chunk_rms = compute_active_rms(samples);
    if profile.embedding.len() != EMBEDDING_DIM {
        return VoiceVerifyResult {
            matched: true,
            score: 1.0,
            chunk_rms,
        };
    }

    let fp = extract_voice_fingerprint(samples);
    if fp.embedding.iter().all(|&v| v == 0.0) {
        return VoiceVerifyResult {
            matched: false,
            score: 0.0,
            chunk_rms,
        };
    }

    let different_mic = match (
        profile.mic_device_name.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        active_mic_name.map(str::trim).filter(|s| !s.is_empty()),
    ) {
        (Some(enrolled), Some(active)) => !enrolled.eq_ignore_ascii_case(active),
        // Legacy profile without stored mic name: be slightly tolerant to avoid false rejections
        (None, Some(_)) => true,
        _ => false,
    };

    let cos = cosine_similarity(&fp.embedding, &profile.embedding);
    let mut score = cos;

    // Penalize large F0 pitch divergence (e.g. another person with distinct vocal pitch in the room)
    if fp.pitch_hz > 55.0 && profile.pitch_hz > 55.0 {
        let ratio = (fp.pitch_hz / profile.pitch_hz).max(profile.pitch_hz / fp.pitch_hz);
        if ratio > 1.38 {
            score -= ((ratio - 1.38) * 0.38).min(0.24);
        }
    }

    // Only apply far-field RMS penalty when using the SAME microphone (AirPods vs MacBook mic gains differ widely)
    if !different_mic && profile.rms_baseline > 0.015 && chunk_rms < profile.rms_baseline * 0.16 {
        score -= 0.08;
    }

    let base_threshold = strictness.clamp(0.56, 0.86);
    let effective_threshold = if different_mic {
        (base_threshold - 0.10).max(0.52)
    } else {
        base_threshold
    };

    VoiceVerifyResult {
        matched: score >= effective_threshold,
        score,
        chunk_rms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_voice(f0: f32, formant1: f32, formant2: f32, duration_secs: f32) -> Vec<f32> {
        let sr = TARGET_SAMPLE_RATE as f32;
        let len = (sr * duration_secs) as usize;
        (0..len)
            .map(|i| {
                let t = i as f32 / sr;
                // Harmonic glottal source shaped by two vocal tract formants
                let mut val = 0.0f32;
                for h in 1..=16 {
                    let freq = f0 * h as f32;
                    if freq > 7000.0 {
                        break;
                    }
                    let g1 = (-((freq - formant1) / 180.0).powi(2)).exp();
                    let g2 = (-((freq - formant2) / 320.0).powi(2)).exp();
                    let amp = (0.2 + g1 * 1.4 + g2 * 0.9) / (h as f32).sqrt();
                    val += amp * (2.0 * PI * freq * t).sin();
                }
                val * 0.12
            })
            .collect()
    }

    #[test]
    fn separates_distinct_voices_and_clusters_same_voice() {
        let voice_a1 = synth_voice(115.0, 520.0, 1450.0, 2.0);
        let voice_a2 = synth_voice(118.0, 535.0, 1480.0, 2.0);
        let voice_b1 = synth_voice(235.0, 820.0, 2450.0, 2.0);
        let voice_b2 = synth_voice(240.0, 800.0, 2400.0, 2.0);

        let mut diarizer = OnlineDiarizer::new(vec![], 0.78);

        // First utterance -> creates Participante 1
        let m1 = diarizer.identify(&voice_a1);
        let spk_a_id = match m1 {
            DiarizationMatch::NewSpeaker {
                suggested_label,
                suggested_color,
                centroid,
                pitch_hz,
            } => {
                assert_eq!(suggested_label, "Participante 1");
                diarizer.register_created_speaker(
                    "spk-a".into(),
                    suggested_label,
                    suggested_color,
                    centroid,
                    pitch_hz,
                );
                "spk-a".to_string()
            }
            _ => panic!("Expected new speaker for first utterance"),
        };

        // Second utterance by Voice B -> creates Participante 2
        let m2 = diarizer.identify(&voice_b1);
        let spk_b_id = match m2 {
            DiarizationMatch::NewSpeaker {
                suggested_label,
                suggested_color,
                centroid,
                pitch_hz,
            } => {
                assert_eq!(suggested_label, "Participante 2");
                diarizer.register_created_speaker(
                    "spk-b".into(),
                    suggested_label,
                    suggested_color,
                    centroid,
                    pitch_hz,
                );
                "spk-b".to_string()
            }
            _ => panic!("Expected distinct speaker for second voice"),
        };

        // Voice A speaks again -> matches spk-a
        match diarizer.identify(&voice_a2) {
            DiarizationMatch::Existing { speaker_id, .. } => assert_eq!(speaker_id, spk_a_id),
            _ => panic!("Expected Voice A to match existing speaker A"),
        }

        // Voice B speaks again -> matches spk-b
        match diarizer.identify(&voice_b2) {
            DiarizationMatch::Existing { speaker_id, .. } => assert_eq!(speaker_id, spk_b_id),
            _ => panic!("Expected Voice B to match existing speaker B"),
        }
    }

    #[test]
    fn voiceprint_matches_owner_and_rejects_other_room_speaker() {
        let owner_enroll = synth_voice(120.0, 520.0, 1460.0, 3.0);
        let owner_call = synth_voice(124.0, 535.0, 1490.0, 2.0);
        let room_person = synth_voice(235.0, 820.0, 2450.0, 2.0);

        let fp = extract_voice_fingerprint(&owner_enroll);
        let profile = UserVoiceProfile {
            embedding: fp.embedding,
            pitch_hz: fp.pitch_hz,
            rms_baseline: compute_active_rms(&owner_enroll),
            sample_secs: 3.0,
            enrolled_at: "2026-12-04T00:00:00Z".into(),
            mic_device_name: Some("MacBook Pro Microphone".into()),
        };

        let owner_check =
            verify_speaker_voiceprint(&owner_call, &profile, 0.76, Some("MacBook Pro Microphone"));
        assert!(
            owner_check.matched,
            "Owner voice should match (score={})",
            owner_check.score
        );

        let room_check =
            verify_speaker_voiceprint(&room_person, &profile, 0.76, Some("MacBook Pro Microphone"));
        assert!(
            !room_check.matched,
            "Different person in room should be rejected (score={})",
            room_check.score
        );
    }

    #[test]
    fn segmenter_captures_quiet_speech_and_overlaps_long_turns() {
        let mut seg = UtteranceSegmenter::new();
        // Quiet speaker (~0.008 RMS) should still be captured (previously dropped by 0.012 floor)
        let quiet_speech: Vec<f32> = (0..16_000)
            .map(|i| 0.0115 * (2.0 * PI * 220.0 * i as f32 / 16_000.0).sin())
            .collect();
        let silence = vec![0.0f32; 16_000];
        let mut chunks = seg.push(&quiet_speech, false);
        chunks.extend(seg.push(&silence, false));
        assert_eq!(chunks.len(), 1, "Quiet voice should be segmented");

        // Continuous 26s utterance should hard-split at 24s with 400ms overlap
        let mut seg2 = UtteranceSegmenter::new();
        let long_speech: Vec<f32> = (0..(16_000 * 26))
            .map(|i| 0.08 * (2.0 * PI * 180.0 * i as f32 / 16_000.0).sin())
            .collect();
        let mut long_chunks = seg2.push(&long_speech, false);
        if let Some(last) = seg2.flush() {
            long_chunks.push(last);
        }
        assert_eq!(long_chunks.len(), 2);
        assert!(
            long_chunks[1].start_ms < long_chunks[0].end_ms,
            "Hard-split chunks should overlap to avoid cutting mid-word ({} vs {})",
            long_chunks[1].start_ms,
            long_chunks[0].end_ms
        );
    }
}
