//! Local speech to text (`bm-speech`) behind the dispatch: model status, user-initiated
//! download and delete, transcription. Audio arrives as base64 16-bit PCM and is transcribed in
//! this process; nothing is sent anywhere.

use serde_json::{json, Value};

use crate::research::open_with_os;
use crate::{arg, opt_arg, to_value, AppService};

impl AppService {
    pub(crate) fn speech_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        let sp = &self.speech;
        let model = || -> Result<String, String> {
            Ok(opt_arg::<String>(a, "model")?.unwrap_or_else(|| bm_speech::DEFAULT_MODEL.into()))
        };
        match cmd {
            "speech_status" => to_value(sp.status()),
            "speech_download" => {
                sp.start_download(&model()?)?;
                to_value(sp.status())
            }
            "speech_cancel" => {
                sp.cancel_download();
                to_value(sp.status())
            }
            "speech_delete" => {
                sp.delete(&model()?)?;
                to_value(sp.status())
            }
            // Loads the model while the user is still talking.
            "speech_prepare" => Ok(json!({ "load_ms": sp.prepare(&model()?)? })),
            "speech_transcribe" => {
                let pcm: String = arg(a, "pcm16")?;
                let rate: u32 = arg(a, "sample_rate")?;
                let samples = bm_speech::audio::prepare(&pcm, rate)?;
                to_value(sp.transcribe(&model()?, &samples)?)
            }
            "speech_open_folder" => {
                let d = sp.dir();
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                open_with_os(d.as_os_str())?;
                Ok(json!({ "path": d.to_string_lossy() }))
            }
            // The model's Hugging Face page: a URL from the catalog, never one from the UI.
            "speech_open_source" => {
                let url = bm_speech::models::find(&model()?)?.page();
                open_with_os(std::ffi::OsStr::new(&url))?;
                Ok(json!({ "opened": url }))
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }
}
