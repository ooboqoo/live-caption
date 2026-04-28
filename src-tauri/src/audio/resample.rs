use rubato::{FftFixedIn, Resampler};

const TARGET_SAMPLE_RATE: u32 = 16000;

pub fn resample_to_16k_mono(samples: &[f32], source_rate: u32, channels: usize) -> Vec<u8> {
    let mono: Vec<f32> = if channels == 1 {
        samples.to_vec()
    } else {
        samples
            .chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    let resampled = if source_rate == TARGET_SAMPLE_RATE {
        mono
    } else {
        match resample_chunk(&mono, source_rate, TARGET_SAMPLE_RATE) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        }
    };

    let mut pcm_bytes = Vec::with_capacity(resampled.len() * 2);
    for sample in &resampled {
        let clamped = sample.clamp(-1.0, 1.0);
        let i16_sample = (clamped * 32767.0) as i16;
        pcm_bytes.extend_from_slice(&i16_sample.to_le_bytes());
    }
    pcm_bytes
}

fn resample_chunk(input: &[f32], from_rate: u32, to_rate: u32) -> Result<Vec<f32>, String> {
    let chunk_size = input.len();
    if chunk_size == 0 {
        return Ok(Vec::new());
    }

    let mut resampler = FftFixedIn::<f32>::new(
        from_rate as usize,
        to_rate as usize,
        chunk_size,
        1,
        1,
    )
    .map_err(|e| e.to_string())?;

    let waves_in = vec![input.to_vec()];
    let waves_out = resampler.process(&waves_in, None).map_err(|e| e.to_string())?;

    Ok(waves_out.into_iter().next().unwrap_or_default())
}
