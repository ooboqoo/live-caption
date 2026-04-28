use std::sync::mpsc as std_mpsc;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use screencapturekit::prelude::*;
use tokio::sync::mpsc;

use crate::error::AppError;

const CAPTURE_SAMPLE_RATE: i32 = 48_000;
const CAPTURE_CHANNEL_COUNT: i32 = 2;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const TARGET_SAMPLE_RATE: u32 = 16_000;

struct SystemAudioHandler {
    audio_tx: mpsc::Sender<Vec<u8>>,
    callback_count: Arc<AtomicUsize>,
}

struct NoopScreenHandler;

impl SCStreamOutputTrait for NoopScreenHandler {
    fn did_output_sample_buffer(&self, _sample: CMSampleBuffer, _output_type: SCStreamOutputType) {}
}

impl SCStreamOutputTrait for SystemAudioHandler {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, output_type: SCStreamOutputType) {
        if output_type != SCStreamOutputType::Audio {
            return;
        }

        self.callback_count.fetch_add(1, Ordering::Relaxed);

        if let Some(pcm) = sample_buffer_to_pcm16(&sample) {
            let _ = self.audio_tx.try_send(pcm);
        }
    }
}

pub struct SystemAudioCapture {
    stream: Option<SCStream>,
    callback_count: Arc<AtomicUsize>,
}

impl SystemAudioCapture {
    pub fn start(audio_tx: mpsc::Sender<Vec<u8>>) -> Result<Self, AppError> {
        let content = SCShareableContent::get()
            .map_err(|e| AppError::Audio(format!("ScreenCaptureKit permission/content error: {e}")))?;
        let display = content
            .displays()
            .into_iter()
            .next()
            .ok_or_else(|| AppError::Audio("No display available for system audio capture".to_string()))?;

        let filter = SCContentFilter::create()
            .with_display(&display)
            .with_excluding_windows(&[])
            .build();

        let config = SCStreamConfiguration::new()
            .with_width(display.width())
            .with_height(display.height())
            .with_captures_audio(true)
            .with_sample_rate(CAPTURE_SAMPLE_RATE)
            .with_channel_count(CAPTURE_CHANNEL_COUNT)
            .with_excludes_current_process_audio(true);

        let callback_count = Arc::new(AtomicUsize::new(0));
        let handler = SystemAudioHandler {
            audio_tx,
            callback_count: callback_count.clone(),
        };
        let mut stream = SCStream::new(&filter, &config);
        stream.add_output_handler(NoopScreenHandler, SCStreamOutputType::Screen);
        if stream
            .add_output_handler(handler, SCStreamOutputType::Audio)
            .is_none()
        {
            return Err(AppError::Audio(
                "ScreenCaptureKit audio output registration failed".to_string(),
            ));
        }
        stream
            .start_capture()
            .map_err(|e| AppError::Audio(format!("ScreenCaptureKit start failed: {e}")))?;

        Ok(Self {
            stream: Some(stream),
            callback_count,
        })
    }

    pub fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.stop_capture();
        }
    }

    pub fn callback_count(&self) -> usize {
        self.callback_count.load(Ordering::Relaxed)
    }
}

impl Drop for SystemAudioCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn run_until_stopped(
    audio_tx: mpsc::Sender<Vec<u8>>,
    ready_tx: std_mpsc::Sender<Result<(), String>>,
    stop_rx: std_mpsc::Receiver<()>,
) {
    match SystemAudioCapture::start(audio_tx) {
        Ok(_capture) => {
            let _ = ready_tx.send(Ok(()));
            loop {
                match stop_rx.recv_timeout(std::time::Duration::from_secs(5)) {
                    Ok(_) | Err(std_mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(std_mpsc::RecvTimeoutError::Timeout) => {
                        log::info!(
                            "ScreenCaptureKit audio callbacks: {}",
                            _capture.callback_count()
                        );
                    }
                }
            }
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e.to_string()));
        }
    }
}

fn sample_buffer_to_pcm16(sample: &CMSampleBuffer) -> Option<Vec<u8>> {
    let format = sample.format_description();
    let sample_rate = format
        .as_ref()
        .and_then(|f| f.audio_sample_rate())
        .map(|rate| rate.round() as u32)
        .filter(|rate| *rate > 0)
        .unwrap_or(DEFAULT_SAMPLE_RATE);
    let channels = format
        .as_ref()
        .and_then(|f| f.audio_channel_count())
        .map(|count| count as usize)
        .filter(|count| *count > 0)
        .unwrap_or(CAPTURE_CHANNEL_COUNT as usize);
    let bits = format
        .as_ref()
        .and_then(|f| f.audio_bits_per_channel())
        .unwrap_or(32);
    let bytes_per_frame = format
        .as_ref()
        .and_then(|f| f.audio_bytes_per_frame())
        .unwrap_or((bits / 8).saturating_mul(channels as u32));
    let is_float = format.as_ref().map(|f| f.audio_is_float()).unwrap_or(true);
    let big_endian = format
        .as_ref()
        .map(|f| f.audio_is_big_endian())
        .unwrap_or(false);

    let buffer_list = sample.audio_buffer_list()?;
    let buffers: Vec<Vec<f32>> = buffer_list
        .iter()
        .filter_map(|buffer| {
            audio_bytes_to_f32(
                buffer.data(),
                bits,
                is_float,
                big_endian,
            )
        })
        .filter(|samples| !samples.is_empty())
        .collect();

    if buffers.is_empty() {
        return None;
    }

    let is_planar = buffers.len() > 1;
    let samples = if is_planar {
        mix_planar_to_mono(&buffers)
    } else {
        buffers.into_iter().next().unwrap_or_default()
    };

    if samples.is_empty() {
        return None;
    }

    let effective_channels = if !is_planar && buffers_are_interleaved(bytes_per_frame, bits, channels) {
        channels
    } else {
        1
    };
    let pcm = convert_to_16k_mono_pcm(&samples, sample_rate, effective_channels);
    if pcm.is_empty() {
        None
    } else {
        Some(pcm)
    }
}

fn buffers_are_interleaved(bytes_per_frame: u32, bits: u32, channels: usize) -> bool {
    channels > 1 && bytes_per_frame >= (bits / 8).saturating_mul(channels as u32)
}

fn audio_bytes_to_f32(
    bytes: &[u8],
    bits_per_channel: u32,
    is_float: bool,
    big_endian: bool,
) -> Option<Vec<f32>> {
    match (is_float, bits_per_channel) {
        (true, 32) => Some(
            bytes
                .chunks_exact(4)
                .map(|chunk| {
                    let data = [chunk[0], chunk[1], chunk[2], chunk[3]];
                    let sample = if big_endian {
                        f32::from_be_bytes(data)
                    } else {
                        f32::from_le_bytes(data)
                    };
                    if sample.is_finite() {
                        sample.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect(),
        ),
        (true, 64) => Some(
            bytes
                .chunks_exact(8)
                .map(|chunk| {
                    let data = [
                        chunk[0], chunk[1], chunk[2], chunk[3],
                        chunk[4], chunk[5], chunk[6], chunk[7],
                    ];
                    let sample = if big_endian {
                        f64::from_be_bytes(data)
                    } else {
                        f64::from_le_bytes(data)
                    };
                    if sample.is_finite() {
                        (sample as f32).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect(),
        ),
        (false, 16) => Some(
            bytes
                .chunks_exact(2)
                .map(|chunk| {
                    let data = [chunk[0], chunk[1]];
                    let sample = if big_endian {
                        i16::from_be_bytes(data)
                    } else {
                        i16::from_le_bytes(data)
                    };
                    sample as f32 / i16::MAX as f32
                })
                .collect(),
        ),
        (false, 32) => Some(
            bytes
                .chunks_exact(4)
                .map(|chunk| {
                    let data = [chunk[0], chunk[1], chunk[2], chunk[3]];
                    let sample = if big_endian {
                        i32::from_be_bytes(data)
                    } else {
                        i32::from_le_bytes(data)
                    };
                    sample as f32 / i32::MAX as f32
                })
                .collect(),
        ),
        _ => None,
    }
}

fn mix_planar_to_mono(buffers: &[Vec<f32>]) -> Vec<f32> {
    let min_len = buffers.iter().map(Vec::len).min().unwrap_or(0);
    let channel_count = buffers.len() as f32;
    let mut mixed = Vec::with_capacity(min_len);

    for index in 0..min_len {
        let sum = buffers.iter().map(|buffer| buffer[index]).sum::<f32>();
        mixed.push(sum / channel_count);
    }

    mixed
}

fn convert_to_16k_mono_pcm(samples: &[f32], sample_rate: u32, channels: usize) -> Vec<u8> {
    let mono = interleaved_to_mono(samples, channels);
    let resampled = linear_resample(&mono, sample_rate, TARGET_SAMPLE_RATE);

    let mut pcm = Vec::with_capacity(resampled.len() * 2);
    for sample in resampled {
        let sample = sample.clamp(-1.0, 1.0);
        let sample = (sample * i16::MAX as f32) as i16;
        pcm.extend_from_slice(&sample.to_le_bytes());
    }

    pcm
}

fn interleaved_to_mono(samples: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }

    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

fn linear_resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if samples.is_empty() || from_rate == 0 {
        return Vec::new();
    }

    if from_rate == to_rate {
        return samples.to_vec();
    }

    let output_len = (samples.len() as u64 * to_rate as u64 / from_rate as u64) as usize;
    if output_len == 0 {
        return Vec::new();
    }

    let ratio = from_rate as f64 / to_rate as f64;
    let mut output = Vec::with_capacity(output_len);

    for index in 0..output_len {
        let source_pos = index as f64 * ratio;
        let source_index = source_pos.floor() as usize;
        let fraction = (source_pos - source_index as f64) as f32;
        let a = samples.get(source_index).copied().unwrap_or(0.0);
        let b = samples.get(source_index + 1).copied().unwrap_or(a);
        output.push(a + (b - a) * fraction);
    }

    output
}
