//! NVIDIA Parakeet TDT (Token-and-Duration Transducer) on ONNX Runtime, CPU. Three graphs from
//! the `istupakov/parakeet-tdt-0.6b-*-onnx` exports: `nemo128.onnx` (NeMo log-mel features),
//! the FastConformer encoder and the decoder+joint network, decoded greedily: each joint step
//! predicts a token (or blank) and how many encoder frames to skip.

use std::path::Path;
use std::sync::OnceLock;

use ort::environment::Environment;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;

/// LSTM prediction network state: 2 layers, batch 1, 640 units.
const STATE: [usize; 3] = [2, 1, 640];
/// Tokens a single frame may emit before decoding moves on (as in NeMo).
const MAX_TOKENS_PER_FRAME: usize = 10;

pub struct Parakeet {
    features: Session,
    encoder: Session,
    joint: Session,
    vocab: Vec<String>,
    blank: usize,
}

fn env() -> Result<&'static Environment, String> {
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        ort::init()
            .with_name("beefmaster-speech")
            .build()
            .map_err(|e| format!("ONNX Runtime: {e}"))
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn session(dir: &Path, file: &str, threads: usize) -> Result<Session, String> {
    let err = |e: ort::Error<_>| format!("{file}: {e}");
    Session::builder(env()?)
        .map_err(|e| format!("{file}: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(err)?
        .with_intra_threads(threads)
        .map_err(err)?
        .commit_from_file(dir.join(file))
        .map_err(|e| format!("{file}: {e}"))
}

/// `vocab.txt`: one `<token> <id>` per line; `▁` marks a word start; blank is the last id.
pub fn parse_vocab(text: &str) -> Result<Vec<String>, String> {
    let mut vocab: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((tok, id)) = line.rsplit_once(' ') else {
            continue;
        };
        let id: usize = id
            .trim()
            .parse()
            .map_err(|_| format!("vocab line `{line}`"))?;
        if id >= vocab.len() {
            vocab.resize(id + 1, String::new());
        }
        vocab[id] = tok.to_string();
    }
    if vocab.len() < 2 {
        return Err("vocab.txt is empty".into());
    }
    Ok(vocab)
}

/// Token ids to text: word-start marks become spaces, special `<...>` tokens are dropped.
pub fn detokenize(vocab: &[String], ids: &[usize]) -> String {
    let mut s = String::new();
    for &id in ids {
        let Some(tok) = vocab.get(id) else { continue };
        if tok.starts_with('<') && tok.ends_with('>') {
            continue;
        }
        s.push_str(&tok.replace('\u{2581}', " "));
    }
    s.trim().to_string()
}

fn argmax(x: &[f32]) -> usize {
    let mut best = 0;
    for (i, v) in x.iter().enumerate() {
        if *v > x[best] {
            best = i;
        }
    }
    best
}

impl Parakeet {
    /// Loads the three graphs from a verified model folder.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(1, 8);
        let vocab_text = std::fs::read_to_string(dir.join("vocab.txt"))
            .map_err(|e| format!("vocab.txt: {e}"))?;
        let vocab = parse_vocab(&vocab_text)?;
        Ok(Self {
            features: session(dir, "nemo128.onnx", 1)?,
            encoder: session(dir, "encoder-model.int8.onnx", threads)?,
            joint: session(dir, "decoder_joint-model.int8.onnx", 1)?,
            blank: vocab.len() - 1,
            vocab,
        })
    }

    /// 16 kHz mono samples in, text out.
    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
        let ids = self
            .decode(samples)
            .map_err(|e| format!("speech model: {e}"))?;
        Ok(detokenize(&self.vocab, &ids))
    }

    fn decode(&mut self, samples: &[f32]) -> ort::Result<Vec<usize>> {
        // 1. Log-mel features [1, 128, frames].
        let n = samples.len();
        let out = self.features.run(ort::inputs![
            "waveforms" => Tensor::from_array(([1usize, n], samples.to_vec()))?,
            "waveforms_lens" => Tensor::from_array(([1usize], vec![n as i64]))?,
        ])?;
        let (shape, feats) = out["features"].try_extract_tensor::<f32>()?;
        let feat_shape: Vec<usize> = shape.iter().map(|d| *d as usize).collect();
        let feats = feats.to_vec();
        let (_, feat_len) = out["features_lens"].try_extract_tensor::<i64>()?;
        let feat_len = feat_len[0];
        drop(out);

        // 2. Encoder [1, dim, steps].
        let out = self.encoder.run(ort::inputs![
            "audio_signal" => Tensor::from_array((feat_shape, feats))?,
            "length" => Tensor::from_array(([1usize], vec![feat_len]))?,
        ])?;
        let (shape, enc) = out["outputs"].try_extract_tensor::<f32>()?;
        let (dim, steps) = (shape[1] as usize, shape[2] as usize);
        let (_, enc_len) = out["encoded_lengths"].try_extract_tensor::<i64>()?;
        let steps = steps.min(enc_len[0].max(0) as usize);
        // One contiguous vector per frame: the joint network reads them one at a time.
        let total = shape[2] as usize;
        let frames: Vec<Vec<f32>> = (0..steps)
            .map(|t| (0..dim).map(|d| enc[d * total + t]).collect())
            .collect();
        drop(out);

        // 3. Greedy TDT decoding.
        let mut h = vec![0f32; STATE.iter().product()];
        let mut c = h.clone();
        let mut last = self.blank as i32;
        let mut ids = Vec::new();
        let (mut t, mut emitted) = (0usize, 0usize);
        while t < steps {
            let out = self.joint.run(ort::inputs![
                "encoder_outputs" => Tensor::from_array(([1usize, dim, 1], frames[t].clone()))?,
                "targets" => Tensor::from_array(([1usize, 1], vec![last]))?,
                "target_length" => Tensor::from_array(([1usize], vec![1i32]))?,
                "input_states_1" => Tensor::from_array((STATE, h.clone()))?,
                "input_states_2" => Tensor::from_array((STATE, c.clone()))?,
            ])?;
            let (_, logits) = out["outputs"].try_extract_tensor::<f32>()?;
            let vocab = self.blank + 1;
            let token = argmax(&logits[..vocab]);
            let skip = if logits.len() > vocab {
                argmax(&logits[vocab..])
            } else {
                0
            };
            if token != self.blank {
                ids.push(token);
                last = token as i32;
                emitted += 1;
                h = out["output_states_1"]
                    .try_extract_tensor::<f32>()?
                    .1
                    .to_vec();
                c = out["output_states_2"]
                    .try_extract_tensor::<f32>()?
                    .1
                    .to_vec();
            }
            if skip > 0 {
                t += skip;
                emitted = 0;
            } else if token == self.blank || emitted >= MAX_TOKENS_PER_FRAME {
                t += 1;
                emitted = 0;
            }
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocab_and_detokenize() {
        let v =
            parse_vocab("<unk> 0\n\u{2581}hel 1\nlo 2\n\u{2581}world 3\n, 4\n<|en|> 5\n<blk> 6")
                .unwrap();
        assert_eq!(v.len(), 7);
        assert_eq!(detokenize(&v, &[1, 2, 4, 5, 3, 0]), "hello, world");
        assert!(parse_vocab("").is_err());
    }

    #[test]
    fn argmax_picks_first_max() {
        assert_eq!(argmax(&[0.1, 0.9, 0.9, -1.0]), 1);
        assert_eq!(argmax(&[3.0]), 0);
    }
}
