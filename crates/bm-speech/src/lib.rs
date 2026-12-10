//! Local speech to text. Audio from the UI is transcribed in this process by NVIDIA Parakeet
//! TDT on ONNX Runtime (CPU) and never leaves the machine. Models live in `<home>/models/<id>/`
//! and are downloaded only when the user asks (see `download`). See `docs/SPEECH.md`.

pub mod audio;
pub mod download;
pub mod models;
pub mod parakeet;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;
use ts_rs::TS;

pub use models::{ModelSpec, DEFAULT_MODEL, MODELS};
pub use parakeet::Parakeet;

/// One model the user can download.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SpeechModel {
    pub id: String,
    pub name: String,
    pub languages: String,
    pub hint: String,
    pub license: String,
    /// The Hugging Face repository page the files come from.
    pub source: String,
    /// Total download size.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Every file is on disk and verified.
    pub downloaded: bool,
    /// Bytes on disk so far (a stopped download resumes from here).
    #[ts(type = "number")]
    pub bytes_on_disk: u64,
}

/// The current or last download.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SpeechDownload {
    pub model: String,
    pub running: bool,
    /// The file being fetched.
    pub file: String,
    #[ts(type = "number")]
    pub done_bytes: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
    /// Why it stopped (`cancelled`, a network or verification error); null when it finished.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SpeechStatus {
    /// `<home>/models`.
    pub dir: String,
    pub default_model: String,
    pub models: Vec<SpeechModel>,
    pub download: Option<SpeechDownload>,
    /// The model held in memory, if any.
    pub loaded: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Transcript {
    pub text: String,
    pub model: String,
    /// Length of the audio.
    pub audio_secs: f64,
    /// Time spent loading the model for this call (0 when it was already loaded).
    #[ts(type = "number")]
    pub load_ms: u64,
    /// Time spent transcribing.
    #[ts(type = "number")]
    pub transcribe_ms: u64,
}

/// Speech state for the app: the models folder, the download job and the loaded model.
pub struct Speech {
    dir: PathBuf,
    job: Arc<Mutex<Option<SpeechDownload>>>,
    cancel: Arc<AtomicBool>,
    engine: Mutex<Option<(String, Parakeet)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Speech {
    /// `dir` is `<home>/models`.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            job: Arc::default(),
            cancel: Arc::default(),
            engine: Mutex::new(None),
        }
    }

    fn model_dir(&self, spec: &ModelSpec) -> PathBuf {
        self.dir.join(spec.id)
    }

    pub fn status(&self) -> SpeechStatus {
        let models = MODELS
            .iter()
            .map(|m| {
                let d = self.model_dir(m);
                SpeechModel {
                    id: m.id.into(),
                    name: m.name.into(),
                    languages: m.languages.into(),
                    hint: m.hint.into(),
                    license: m.license.into(),
                    source: m.page(),
                    bytes: m.bytes(),
                    downloaded: download::is_complete(m, &d),
                    bytes_on_disk: download::bytes_on_disk(m, &d),
                }
            })
            .collect();
        // `try_lock`: a transcription in progress holds the engine; status never waits on it.
        let loaded = match self.engine.try_lock() {
            Ok(e) => e.as_ref().map(|(id, _)| id.clone()),
            Err(_) => None,
        };
        SpeechStatus {
            dir: self.dir.to_string_lossy().into_owned(),
            default_model: DEFAULT_MODEL.into(),
            models,
            download: lock(&self.job).clone(),
            loaded,
        }
    }

    /// Starts downloading `id` on a background thread; poll [`Speech::status`] for progress.
    pub fn start_download(&self, id: &str) -> Result<(), String> {
        let spec = models::find(id)?;
        let mut job = lock(&self.job);
        if job.as_ref().is_some_and(|j| j.running) {
            return Err("a model download is already running".into());
        }
        let dir = self.model_dir(spec);
        *job = Some(SpeechDownload {
            model: spec.id.into(),
            running: true,
            file: String::new(),
            done_bytes: download::bytes_on_disk(spec, &dir),
            total_bytes: spec.bytes(),
            error: None,
        });
        drop(job);
        self.cancel.store(false, Ordering::Relaxed);
        let (state, cancel) = (Arc::clone(&self.job), Arc::clone(&self.cancel));
        std::thread::spawn(move || {
            let mut report = |file: &str, done: u64| {
                if let Some(j) = lock(&state).as_mut() {
                    if j.file != file {
                        j.file = file.into();
                    }
                    j.done_bytes = done;
                }
            };
            let result = download::download(spec, &dir, &cancel, &mut report);
            if let Some(j) = lock(&state).as_mut() {
                j.running = false;
                j.error = result.err();
                if j.error.is_none() {
                    j.done_bytes = j.total_bytes;
                }
            }
        });
        Ok(())
    }

    /// Stops a running download; its `.part` file stays, so the next download resumes.
    pub fn cancel_download(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Removes a model's folder (and unloads it).
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let spec = models::find(id)?;
        if lock(&self.job)
            .as_ref()
            .is_some_and(|j| j.running && j.model == spec.id)
        {
            return Err("stop the download first".into());
        }
        {
            let mut e = lock(&self.engine);
            if e.as_ref().is_some_and(|(m, _)| m == spec.id) {
                *e = None;
            }
        }
        let d = self.model_dir(spec);
        if d.exists() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        Ok(())
    }

    /// Loads `id` into memory (if it is not already), so the first transcription is quick.
    /// Returns the milliseconds the load took.
    pub fn prepare(&self, id: &str) -> Result<u64, String> {
        let mut e = lock(&self.engine);
        self.ensure_loaded(&mut e, id)
    }

    fn ensure_loaded(
        &self,
        e: &mut Option<(String, Parakeet)>,
        id: &str,
    ) -> Result<u64, String> {
        let spec = models::find(id)?;
        if e.as_ref().is_some_and(|(m, _)| m == spec.id) {
            return Ok(0);
        }
        let d = self.model_dir(spec);
        if !download::is_complete(spec, &d) {
            return Err(format!(
                "{} is not downloaded: Settings > Speech > Download",
                spec.name
            ));
        }
        let t0 = Instant::now();
        // Drop the other model first: two in memory would double the RAM.
        *e = None;
        *e = Some((spec.id.into(), Parakeet::load(&d)?));
        Ok(t0.elapsed().as_millis() as u64)
    }

    /// Transcribes 16 kHz mono samples with `id`.
    pub fn transcribe(&self, id: &str, samples: &[f32]) -> Result<Transcript, String> {
        audio::validate(samples, audio::SAMPLE_RATE)?;
        let mut e = lock(&self.engine);
        let load_ms = self.ensure_loaded(&mut e, id)?;
        let t0 = Instant::now();
        let (model, engine) = e.as_mut().ok_or("speech model not loaded")?;
        let text = engine.transcribe(samples)?;
        Ok(Transcript {
            text,
            model: model.clone(),
            audio_secs: samples.len() as f64 / f64::from(audio::SAMPLE_RATE),
            load_ms,
            transcribe_ms: t0.elapsed().as_millis() as u64,
        })
    }

    /// The models folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}
