//! Audio in from the UI: base64 little-endian 16-bit mono PCM at some sample rate. It is
//! validated and resampled to 16 kHz here, so the model always sees what it was trained on.

use base64::Engine;

/// The rate Parakeet (and every NeMo ASR model) expects.
pub const SAMPLE_RATE: u32 = 16_000;
/// Rates accepted from the UI.
pub const MIN_RATE: u32 = 8_000;
pub const MAX_RATE: u32 = 48_000;
/// Longest clip accepted (the UI stops recording at 90 s).
pub const MAX_SECONDS: f64 = 120.0;
/// Shorter than this is a click, not speech.
pub const MIN_SECONDS: f64 = 0.1;

/// Base64 little-endian i16 samples to floats in [-1, 1).
pub fn decode_pcm16(b64: &str) -> Result<Vec<f32>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("audio is not valid base64: {e}"))?;
    if bytes.len() % 2 != 0 {
        return Err("audio has an odd number of bytes: expected 16-bit samples".into());
    }
    Ok(bytes.as_chunks::<2>().0.iter().map(sample).collect())
}

fn sample(b: &[u8; 2]) -> f32 {
    f32::from(i16::from_le_bytes(*b)) / 32768.0
}

/// Rate in range, length between [`MIN_SECONDS`] and [`MAX_SECONDS`], every value finite.
pub fn validate(samples: &[f32], rate: u32) -> Result<(), String> {
    if !(MIN_RATE..=MAX_RATE).contains(&rate) {
        return Err(format!(
            "sample rate {rate} Hz: expected {MIN_RATE} to {MAX_RATE} Hz"
        ));
    }
    let secs = samples.len() as f64 / f64::from(rate);
    if secs < MIN_SECONDS {
        return Err("no audio recorded".into());
    }
    if secs > MAX_SECONDS {
        return Err(format!(
            "{secs:.0} s of audio: the limit is {MAX_SECONDS:.0} s"
        ));
    }
    if samples.iter().any(|x| !x.is_finite()) {
        return Err("audio contains NaN or infinite samples".into());
    }
    Ok(())
}

/// Band-limited (windowed sinc) resampling. Downsampling low-passes at the new Nyquist
/// frequency first, so a tone above it is removed instead of folding back as noise.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(to) / f64::from(from);
    // Cutoff relative to the input rate's Nyquist frequency.
    let cutoff = ratio.min(1.0) * 0.95;
    // Taps on each side, widened when the cutoff is lower so the filter stays as sharp.
    let half = (16.0 / cutoff).ceil() as i64;
    let out_len = ((input.len() as f64) * ratio).round() as usize;
    let n = input.len() as i64;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let t = i as f64 / ratio;
        let center = t.floor() as i64;
        let mut acc = 0.0f64;
        let mut norm = 0.0f64;
        for k in (center - half + 1)..=(center + half) {
            if k < 0 || k >= n {
                continue;
            }
            let x = t - k as f64;
            let w = 0.5 + 0.5 * (std::f64::consts::PI * x / half as f64).cos(); // Hann
            let h = cutoff * sinc(cutoff * x) * w;
            acc += f64::from(input[k as usize]) * h;
            norm += h;
        }
        // Normalising by the tap sum keeps DC gain at 1, also at the clip's edges.
        out.push(if norm.abs() > 1e-9 {
            (acc / norm) as f32
        } else {
            0.0
        });
    }
    out
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        let px = std::f64::consts::PI * x;
        px.sin() / px
    }
}

/// UI audio to model input: decode, validate, resample to [`SAMPLE_RATE`].
pub fn prepare(pcm16_b64: &str, rate: u32) -> Result<Vec<f32>, String> {
    let samples = decode_pcm16(pcm16_b64)?;
    validate(&samples, rate)?;
    Ok(resample(&samples, rate, SAMPLE_RATE))
}

/// A 16-bit PCM WAV file (mono, or channels averaged) as floats and its sample rate.
pub fn read_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at =
        |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32_at(pos + 4) as usize;
        let body = pos + 8;
        let end = body.saturating_add(len).min(bytes.len());
        if id == b"fmt " && len >= 16 {
            fmt = Some((
                u16_at(body),
                u16_at(body + 2),
                u32_at(body + 4),
                u16_at(body + 14),
            ));
        } else if id == b"data" {
            let (format, channels, rate, bits) = fmt.ok_or("WAV data before its fmt chunk")?;
            if format != 1 || bits != 16 || channels == 0 {
                return Err(format!(
                    "WAV format {format}, {bits}-bit: only 16-bit PCM is read"
                ));
            }
            let ch = usize::from(channels);
            let samples = bytes[body..end]
                .chunks_exact(2 * ch)
                .map(|frame| {
                    let sum: f32 = frame.as_chunks::<2>().0.iter().map(sample).sum();
                    sum / ch as f32
                })
                .collect();
            return Ok((samples, rate));
        }
        pos = body + len + (len & 1);
    }
    Err("WAV file has no data chunk".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, rate: u32, secs: f64) -> Vec<f32> {
        let n = (f64::from(rate) * secs) as usize;
        (0..n)
            .map(|i| {
                (0.5 * (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(rate)).sin()) as f32
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn decode_reads_little_endian_i16() {
        let bytes: Vec<u8> = [0i16, 16384, -32768, 32767]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let x = decode_pcm16(&b64).unwrap();
        assert_eq!(x.len(), 4);
        assert_eq!(x[0], 0.0);
        assert_eq!(x[1], 0.5);
        assert_eq!(x[2], -1.0);
        assert!((x[3] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn decode_rejects_bad_input() {
        assert!(decode_pcm16("not base64!").is_err());
        assert!(decode_pcm16("AAEC").unwrap_err().contains("odd number"));
    }

    #[test]
    fn validate_checks_rate_length_and_values() {
        let ok = vec![0.0f32; 16_000];
        assert!(validate(&ok, 16_000).is_ok());
        assert!(validate(&ok, 4_000).unwrap_err().contains("sample rate"));
        assert!(validate(&ok, 96_000).unwrap_err().contains("sample rate"));
        assert!(validate(&[0.0; 100], 16_000)
            .unwrap_err()
            .contains("no audio"));
        let long = vec![0.0f32; 16_000 * 121];
        assert!(validate(&long, 16_000).unwrap_err().contains("limit"));
        let mut nan = ok.clone();
        nan[5] = f32::NAN;
        assert!(validate(&nan, 16_000).unwrap_err().contains("NaN"));
    }

    #[test]
    fn resample_same_rate_is_identity() {
        let x = tone(440.0, 16_000, 0.1);
        assert_eq!(resample(&x, 16_000, 16_000), x);
    }

    #[test]
    fn resample_keeps_a_tone_in_band() {
        // 440 Hz at 48 kHz to 16 kHz: a third of the samples, the same sine.
        let x = tone(440.0, 48_000, 1.0);
        let y = resample(&x, 48_000, 16_000);
        assert_eq!(y.len(), 16_000);
        let want = tone(440.0, 16_000, 1.0);
        // Skip the edges, where the filter sees zero padding.
        let err = y[200..15_800]
            .iter()
            .zip(&want[200..15_800])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 0.01, "max error {err}");
    }

    #[test]
    fn resample_removes_tones_above_the_new_nyquist() {
        // 11 kHz is above 8 kHz: without the low-pass it would alias to 5 kHz at full level.
        let x = tone(11_000.0, 48_000, 0.5);
        let y = resample(&x, 48_000, 16_000);
        assert!(rms(&y[100..y.len() - 100]) < 0.01 * rms(&x));
    }

    #[test]
    fn resample_upsamples_8k() {
        let x = tone(300.0, 8_000, 0.5);
        let y = resample(&x, 8_000, 16_000);
        assert_eq!(y.len(), 8_000);
        let want = tone(300.0, 16_000, 0.5);
        let err = y[100..7_900]
            .iter()
            .zip(&want[100..7_900])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 0.01, "max error {err}");
    }

    #[test]
    fn reads_the_bundled_wav() {
        let (x, rate) = read_wav(include_bytes!("../tests/data/jfk.wav")).unwrap();
        assert_eq!(rate, 16_000);
        assert!((10.5..11.5).contains(&(x.len() as f64 / 16_000.0)));
        assert!(read_wav(b"RIFF....WAVE").is_err());
    }
}
