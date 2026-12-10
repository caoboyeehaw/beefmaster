# Speech to text

Every chat box and search box has a mic button. Speech is transcribed **on this machine** by
`crates/bm-speech`; audio never leaves the process. The model is downloaded only when the user
clicks *Download* in Settings > Speech.

## Model choice (December 2026)

The Hugging Face [Open ASR Leaderboard](https://huggingface.co/spaces/hf-audio/open_asr_leaderboard)
top tier (average English WER around 5.3 to 6.0%) is now 1.7B to 2.5B parameter models
(Nemotron 3.5 Transcribe, Qwen3-ASR-1.7B, Granite Speech, Canary-Qwen-2.5B). They are GPU
models: on a desktop CPU they are several times slower than real time is comfortable for
dictation, and their downloads are 3 to 5 GB. For a CPU-first desktop app the candidates were:

| Model | Avg WER (leaderboard) | Size (int8 / quant) | CPU speed | License | Rust path |
|---|---|---|---|---|---|
| **Parakeet TDT 0.6B v2** (English) | ~6.05% | 670 MB | very fast (non-autoregressive TDT) | CC-BY-4.0 | ONNX via `ort` |
| Parakeet TDT 0.6B v3 (25 EU languages, auto-detect) | ~6.3% | 680 MB | same | CC-BY-4.0 | same code |
| Whisper large-v3-turbo (GGML q5) | ~7.8% | 550 MB | 3 to 6x slower on CPU (autoregressive), hallucinates on silence | MIT | `whisper-rs`: needs CMake + libclang |
| distil-whisper large-v3 | ~7.5% | 750 MB | like turbo | MIT | same |
| Moonshine base / tiny (English) | ~10% / ~12% | 60 / 27 MB | fastest | MIT | `ort`, own encoder-decoder loop |

**Default: Parakeet TDT 0.6B v2, int8 ONNX** (`istupakov/parakeet-tdt-0.6b-v2-onnx`, the export
the `onnx-asr` project and the Handy dictation app use). Best English accuracy of the CPU-sized
models, punctuation and capitals included, and a Token-and-Duration Transducer decodes in a
handful of joint steps per word, so CPU latency is a fraction of the audio length. **Option:
Parakeet TDT 0.6B v3**, same architecture and code, 25 European languages with automatic
language detection; this is the "auto" language setting (Parakeet has no language prompt, so
the language choice is the model choice). A smaller "fast" option (Moonshine) was left out:
Parakeet int8 already transcribes ten seconds of speech in well under a second on a laptop
CPU (see Verification), and Moonshine would need its own decoder loop and tokenizer.

Why not Whisper: worse WER, slower on CPU, and `whisper.cpp` needs CMake and libclang to build
on Windows. `ort` downloads a prebuilt ONNX Runtime at build time: no native toolchain.

### License

CC-BY-4.0 allows redistribution with attribution, but Beefmaster does not redistribute: the app
downloads the files from the official Hugging Face repository at a pinned commit and checks each
file's size and SHA-256. Settings > Speech shows the source and the license (NVIDIA, CC-BY-4.0).
The test clip `crates/bm-speech/tests/data/jfk.wav` is John F. Kennedy's 1961 inaugural address
(a US government work, public domain), as shipped in `whisper.cpp`'s samples.

## How it works

- **Capture** (`apps/desktop/src/lib/speech.ts`): `getUserMedia` into an `AudioContext` at 16 kHz
  (the browser resamples), an `AudioWorklet` (`public/mic-worklet.js`, served from `'self'` so the
  Tauri CSP allows it) posts mono float frames; a level meter reads them. On stop the samples are
  sent as base64 little-endian 16-bit PCM to `speech_transcribe` (90 s cap, which keeps the body
  under `bm-server`'s 4 MB limit).
- **Rust** (`bm-speech`): `audio` validates (rate 8 to 48 kHz, length, finite values) and
  resamples anything that is not 16 kHz; `parakeet` runs the NeMo mel front end (`nemo128.onnx`),
  the encoder and greedy TDT decoding on ONNX Runtime (CPU); `download` fetches with HTTP Range
  resume into `<home>/models/<model>/` (`.part` files), verifies, then renames.
- **Commands** (`AppService::dispatch`): `speech_status`, `speech_download {model}`,
  `speech_cancel`, `speech_delete {model}`, `speech_prepare {model}` (loads the model while the
  user talks), `speech_transcribe {model, pcm16, sample_rate}`.
- **UI**: `MicButton` next to an input appends the text at the cursor. Click to start and stop
  (or hold, in push-to-talk mode), Esc cancels, Ctrl+Shift+Space dictates into the focused field.

## Verification

Measured on this development machine (16 logical cores, Windows 11, CPU only), Parakeet v2 int8:

- **Download** through `speech_download` into a throwaway `BEEFMASTER_HOME`: 661 MB in about
  58 s (about 11 MB/s). Stopping at 30% kept `encoder-model.int8.onnx.part` (192 MB); the next
  download resumed with an HTTP Range request from there and the finished file's SHA-256 matched
  the pinned Hugging Face LFS object.
- **Accuracy and latency** on `tests/data/jfk.wav` (11.0 s): the transcript is exactly *"And so,
  my fellow Americans, ask not what your country can do for you, ask what you can do for your
  country."* (WER 0%). Loading the model takes about 4 s (done by `speech_prepare` while the
  user is still talking); a warm transcription takes about 0.45 s, about 25x faster than real time.
- **Through the UI** (`pnpm screenshots`, Chromium's fake microphone playing the same clip into
  the helper chat and the Lab goal box): see `docs/screenshots/chat-mic-*.png` and
  `lab-goal-mic-*.png`.
- ONNX Runtime is linked statically (prebuilt by `ort`): the app needs no extra DLL.

Run the model test with a downloaded model:

```
BEEFMASTER_HOME=<home with models> cargo test -p bm-speech --release -- --ignored --nocapture
```

## Not done

- No streaming: text arrives when recording stops (fast enough for dictation-length clips; the
  encoder is not a streaming model).
- WebView2 shows its own microphone permission prompt the first time; Windows' microphone
  privacy switch for desktop apps must be on.
- GPU (DirectML / CUDA) execution is not enabled; CPU int8 is already faster than needed.
