use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, StreamConfig};
use tokio::sync::mpsc;

use crate::audio::resample::resample_to_16k_mono;
use crate::error::AppError;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>, AppError> {
    let host = cpal::default_host();
    let default_device = host.default_input_device();
    let default_name = default_device
        .as_ref()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    if let Ok(input_devices) = host.input_devices() {
        for device in input_devices {
            if let Ok(name) = device.name() {
                devices.push(AudioDeviceInfo {
                    id: name.clone(),
                    name: name.clone(),
                    is_default: name == default_name,
                });
            }
        }
    }
    Ok(devices)
}

pub struct AudioCapture {
    stream: Option<cpal::Stream>,
}

impl AudioCapture {
    pub fn start(
        device_name: Option<&str>,
        audio_tx: mpsc::Sender<Vec<u8>>,
    ) -> Result<Self, AppError> {
        let host = cpal::default_host();

        let device = if let Some(name) = device_name {
            host.input_devices()
                .map_err(|e| AppError::Audio(e.to_string()))?
                .find(|d| d.name().map(|n| n == name).unwrap_or(false))
                .ok_or_else(|| AppError::Audio(format!("Device not found: {}", name)))?
        } else {
            host.default_input_device()
                .ok_or_else(|| AppError::Audio("No default input device".to_string()))?
        };

        let supported_config = device
            .default_input_config()
            .map_err(|e| AppError::Audio(e.to_string()))?;

        let sample_rate = supported_config.sample_rate().0;
        let channels = supported_config.channels() as usize;
        let sample_format = supported_config.sample_format();

        let config: StreamConfig = supported_config.into();

        let stream = match sample_format {
            SampleFormat::F32 => Self::build_stream::<f32>(
                &device,
                &config,
                sample_rate,
                channels,
                audio_tx,
            )?,
            SampleFormat::I16 => Self::build_stream::<i16>(
                &device,
                &config,
                sample_rate,
                channels,
                audio_tx,
            )?,
            SampleFormat::U16 => Self::build_stream::<u16>(
                &device,
                &config,
                sample_rate,
                channels,
                audio_tx,
            )?,
            _ => return Err(AppError::Audio(format!("Unsupported format: {:?}", sample_format))),
        };

        stream
            .play()
            .map_err(|e| AppError::Audio(e.to_string()))?;

        Ok(Self {
            stream: Some(stream),
        })
    }

    fn build_stream<T: cpal::Sample + cpal::SizedSample + Send + 'static>(
        device: &Device,
        config: &StreamConfig,
        sample_rate: u32,
        channels: usize,
        audio_tx: mpsc::Sender<Vec<u8>>,
    ) -> Result<cpal::Stream, AppError>
    where
        f32: cpal::FromSample<T>,
    {
        let stream = device
            .build_input_stream(
                config,
                move |data: &[T], _: &cpal::InputCallbackInfo| {
                    let samples: Vec<f32> = data
                        .iter()
                        .map(|s| cpal::Sample::from_sample(*s))
                        .collect();

                    let pcm_bytes = resample_to_16k_mono(&samples, sample_rate, channels);
                    if !pcm_bytes.is_empty() {
                        let _ = audio_tx.try_send(pcm_bytes);
                    }
                },
                |err| {
                    log::error!("Audio stream error: {}", err);
                },
                None,
            )
            .map_err(|e| AppError::Audio(e.to_string()))?;

        Ok(stream)
    }

    pub fn stop(&mut self) {
        self.stream.take();
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.stop();
    }
}
