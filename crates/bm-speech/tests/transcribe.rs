//! End to end with a real model: needs `parakeet-v2` downloaded into `<home>/models`
//! (Settings > Speech, or `speech_download`). Run with
//! `BEEFMASTER_HOME=<home> cargo test -p bm-speech -- --ignored --nocapture`.

use std::path::PathBuf;

use bm_speech::{audio, Speech};

fn models_dir() -> PathBuf {
    let home = std::env::var("BEEFMASTER_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Beefmaster")))
        .expect("set BEEFMASTER_HOME");
    home.join("models")
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Word error rate by edit distance over words.
fn wer(reference: &str, hypothesis: &str) -> f64 {
    let (r, h) = (words(reference), words(hypothesis));
    let mut prev: Vec<usize> = (0..=h.len()).collect();
    for (i, rw) in r.iter().enumerate() {
        let mut cur = vec![i + 1; h.len() + 1];
        for (j, hw) in h.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(rw != hw))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[h.len()] as f64 / r.len() as f64
}

#[test]
#[ignore = "needs the parakeet-v2 model downloaded (about 660 MB)"]
fn transcribes_the_jfk_clip() {
    let speech = Speech::new(models_dir());
    let (pcm, rate) = audio::read_wav(include_bytes!("data/jfk.wav")).unwrap();
    let samples = audio::resample(&pcm, rate, audio::SAMPLE_RATE);
    let t = speech.transcribe("parakeet-v2", &samples).unwrap();
    // Second call: the model is loaded, this is the latency the user feels.
    let t2 = speech.transcribe("parakeet-v2", &samples).unwrap();
    let reference = "And so my fellow Americans, ask not what your country can do for you, \
                     ask what you can do for your country.";
    let w = wer(reference, &t.text);
    println!(
        "text: {}\nload {} ms, first {} ms, warm {} ms for {:.1} s of audio, WER {:.1}%",
        t.text,
        t.load_ms,
        t.transcribe_ms,
        t2.transcribe_ms,
        t.audio_secs,
        w * 100.0
    );
    assert!(w <= 0.05, "WER {w}: {}", t.text);
    assert_eq!(t.text, t2.text);
}

#[test]
fn wer_counts_word_edits() {
    assert_eq!(wer("ask not what", "Ask not what."), 0.0);
    assert!((wer("ask not what", "ask what") - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn missing_model_is_a_clear_error() {
    let dir = std::env::temp_dir().join(format!("bm-speech-empty-{}", std::process::id()));
    let speech = Speech::new(dir.clone());
    let err = speech
        .transcribe("parakeet-v2", &vec![0.0; 16_000])
        .unwrap_err();
    assert!(err.contains("Settings > Speech"), "{err}");
    assert!(speech.transcribe("nope", &vec![0.0; 16_000]).is_err());
    let s = speech.status();
    assert_eq!(s.models.len(), 2);
    assert!(s.models.iter().all(|m| !m.downloaded));
    let _ = std::fs::remove_dir_all(dir);
}
