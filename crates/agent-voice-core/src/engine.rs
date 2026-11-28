use chrono::{Local, NaiveTime, Utc};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tts::Tts;
use uuid::Uuid;

use crate::db::{default_data_dir, VoiceDb};
use crate::error::{VoiceError, VoiceResult};
use crate::models::{
    EngineStatus, SanitizePreview, SpeakRequest, SpeechHistoryItem, SpeechPriority, VoiceEvent,
    VoiceInfo, VoiceSettings,
};
use crate::sanitizer::sanitize_for_speech;

struct QueuedUtterance {
    id: String,
    sentences: Vec<String>,
    voice_id: Option<String>,
    rate: f32,
    pitch: f32,
    volume: f32,
    backend: String,
    piper_binary: String,
    piper_model: String,
}

struct QueueState {
    items: VecDeque<QueuedUtterance>,
    active_id: Option<String>,
    active_sentence: Option<String>,
    shutdown: bool,
}

pub struct VoiceEngine {
    data_dir: PathBuf,
    db: Mutex<VoiceDb>,
    queue: Arc<(Mutex<QueueState>, Condvar)>,
    stop_flag: Arc<AtomicBool>,
    listener: Arc<Mutex<Option<Box<dyn Fn(VoiceEvent) + Send + Sync>>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl VoiceEngine {
    pub fn open(data_dir: Option<PathBuf>) -> VoiceResult<Arc<Self>> {
        let dir = data_dir.unwrap_or_else(default_data_dir);
        std::fs::create_dir_all(&dir)?;
        let db = VoiceDb::open(&dir.join("agent_voice.db"))?;

        let engine = Arc::new(Self {
            data_dir: dir,
            db: Mutex::new(db),
            queue: Arc::new((
                Mutex::new(QueueState {
                    items: VecDeque::new(),
                    active_id: None,
                    active_sentence: None,
                    shutdown: false,
                }),
                Condvar::new(),
            )),
            stop_flag: Arc::new(AtomicBool::new(false)),
            listener: Arc::new(Mutex::new(None)),
            worker: Mutex::new(None),
        });

        let worker_engine = Arc::clone(&engine);
        let handle = thread::Builder::new()
            .name("agent-voice-speaker".to_string())
            .spawn(move || {
                worker_loop(worker_engine);
            })?;

        *engine.worker.lock().map_err(|_| VoiceError::LockPoisoned)? = Some(handle);
        Ok(engine)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn set_event_listener<F>(&self, cb: F)
    where
        F: Fn(VoiceEvent) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.listener.lock() {
            *guard = Some(Box::new(cb));
        }
    }

    fn emit(&self, kind: &str, message: Option<String>) {
        if let Ok(guard) = self.listener.lock() {
            if let Some(ref cb) = *guard {
                let status = self.get_status().unwrap_or(EngineStatus {
                    state: "idle".into(),
                    active_item_id: None,
                    active_sentence: None,
                    queue_length: 0,
                    muted: false,
                    in_quiet_hours: false,
                    backend: "native".into(),
                    active_voice: "System Default".into(),
                });
                cb(VoiceEvent {
                    kind: kind.to_string(),
                    status,
                    message,
                });
            }
        }
    }

    pub fn get_settings(&self) -> VoiceResult<VoiceSettings> {
        let db = self.db.lock().map_err(|_| VoiceError::LockPoisoned)?;
        db.get_settings()
    }

    pub fn save_settings(&self, mut settings: VoiceSettings) -> VoiceResult<VoiceSettings> {
        settings.rate = settings.rate.clamp(0.5, 2.0);
        settings.pitch = settings.pitch.clamp(0.5, 2.0);
        settings.volume = settings.volume.clamp(0.0, 1.0);
        settings.max_spoken_chars = settings.max_spoken_chars.clamp(100, 20_000);
        {
            let db = self.db.lock().map_err(|_| VoiceError::LockPoisoned)?;
            db.save_settings(&settings)?;
        }
        if settings.muted {
            let _ = self.stop(true);
        }
        self.emit("status", None);
        Ok(settings)
    }

    pub fn set_muted(&self, muted: bool) -> VoiceResult<VoiceSettings> {
        let mut s = self.get_settings()?;
        s.muted = muted;
        self.save_settings(s)
    }

    pub fn preview_sanitize(&self, raw_text: &str) -> VoiceResult<SanitizePreview> {
        let settings = self.get_settings()?;
        Ok(sanitize_for_speech(raw_text, &settings))
    }

    /// Lists all installed native OS voices plus Piper model if configured.
    pub fn list_voices(&self) -> VoiceResult<Vec<VoiceInfo>> {
        let settings = self.get_settings()?;
        let mut voices = Vec::new();

        if let Ok(tts) = Tts::default() {
            if let Ok(native_voices) = tts.voices() {
                for v in native_voices {
                    voices.push(VoiceInfo {
                        id: v.id(),
                        name: v.name(),
                        language: v.language().to_string(),
                        backend: "native".to_string(),
                        gender: v.gender().map(|g| format!("{:?}", g)),
                    });
                }
            }
        }

        if !settings.piper_model_path.trim().is_empty() {
            let model_name = Path::new(&settings.piper_model_path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Piper Neural Voice".to_string());
            voices.push(VoiceInfo {
                id: format!("piper:{}", model_name),
                name: format!("{} (Piper Neural)", model_name),
                language: infer_lang_from_piper_name(&model_name),
                backend: "piper".to_string(),
                gender: None,
            });
        }

        if voices.is_empty() {
            voices.push(VoiceInfo {
                id: "default".to_string(),
                name: "System Default Voice".to_string(),
                language: "en-US".to_string(),
                backend: "native".to_string(),
                gender: None,
            });
        }

        Ok(voices)
    }

    /// Enqueues speech with smart markdown/code sanitization and sentence streaming.
    pub fn speak(&self, req: SpeakRequest) -> VoiceResult<SpeechHistoryItem> {
        let settings = self.get_settings()?;
        let priority = req.priority.unwrap_or(SpeechPriority::Normal);
        let source = req.source.unwrap_or_else(|| "desktop".to_string());
        let interrupt = req.interrupt.unwrap_or(priority == SpeechPriority::Urgent);

        let sanitized = if req.raw_mode.unwrap_or(false) {
            let trimmed = req.text.trim().to_string();
            SanitizePreview {
                sentences: if trimmed.is_empty() {
                    Vec::new()
                } else {
                    vec![trimmed.clone()]
                },
                spoken_text: trimmed,
                code_blocks_stripped: 0,
                urls_stripped: 0,
                truncated: false,
            }
        } else {
            sanitize_for_speech(&req.text, &settings)
        };

        let quiet = is_in_quiet_hours(&settings);
        let suppressed = settings.muted || (quiet && priority != SpeechPriority::Urgent);
        let voice_label = req
            .voice_id
            .clone()
            .or_else(|| settings.voice_id.clone())
            .unwrap_or_else(|| "System Default".to_string());

        let status = if sanitized.sentences.is_empty() {
            "completed"
        } else if suppressed {
            "muted"
        } else {
            "queued"
        };

        let item = SpeechHistoryItem {
            id: Uuid::new_v4().to_string(),
            source,
            priority,
            raw_text: req.text,
            spoken_text: sanitized.spoken_text,
            voice_name: voice_label.clone(),
            backend: settings.backend.clone(),
            status: status.to_string(),
            sentence_count: sanitized.sentences.len(),
            duration_ms: 0,
            created_at: Utc::now().to_rfc3339(),
        };

        {
            let db = self.db.lock().map_err(|_| VoiceError::LockPoisoned)?;
            db.insert_history(&item)?;
        }

        if !suppressed && !sanitized.sentences.is_empty() {
            let queued = QueuedUtterance {
                id: item.id.clone(),
                sentences: sanitized.sentences,
                voice_id: req.voice_id.or(settings.voice_id),
                rate: req.rate.unwrap_or(settings.rate).clamp(0.5, 2.0),
                pitch: settings.pitch,
                volume: settings.volume,
                backend: settings.backend,
                piper_binary: settings.piper_binary_path,
                piper_model: settings.piper_model_path,
            };

            let (lock, cvar) = &*self.queue;
            let mut q = lock.lock().map_err(|_| VoiceError::LockPoisoned)?;
            if interrupt {
                self.stop_flag.store(true, Ordering::SeqCst);
                q.items.clear();
                q.items.push_front(queued);
            } else if priority == SpeechPriority::High {
                q.items.push_front(queued);
            } else {
                q.items.push_back(queued);
            }
            cvar.notify_one();
        }

        self.emit("history_added", None);
        Ok(item)
    }

    /// Blocks until the queued speech finishes (useful for CLI invocations).
    pub fn wait_until_idle(&self, timeout: Duration) {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Ok(q) = self.queue.0.lock() {
                if q.active_id.is_none() && q.items.is_empty() {
                    return;
                }
            }
            thread::sleep(Duration::from_millis(60));
        }
    }

    /// Immediately stops current speech and optionally clears pending items.
    pub fn stop(&self, clear_queue: bool) -> VoiceResult<()> {
        self.stop_flag.store(true, Ordering::SeqCst);
        let (lock, cvar) = &*self.queue;
        let mut q = lock.lock().map_err(|_| VoiceError::LockPoisoned)?;
        if clear_queue {
            q.items.clear();
        }
        cvar.notify_all();
        drop(q);
        self.emit("status", None);
        Ok(())
    }

    pub fn get_status(&self) -> VoiceResult<EngineStatus> {
        let settings = self.get_settings()?;
        let quiet = is_in_quiet_hours(&settings);
        let q = self.queue.0.lock().map_err(|_| VoiceError::LockPoisoned)?;

        let state = if settings.muted {
            "muted"
        } else if q.active_id.is_some() {
            "speaking"
        } else if quiet {
            "quiet_hours"
        } else {
            "idle"
        };

        Ok(EngineStatus {
            state: state.to_string(),
            active_item_id: q.active_id.clone(),
            active_sentence: q.active_sentence.clone(),
            queue_length: q.items.len(),
            muted: settings.muted,
            in_quiet_hours: quiet,
            backend: settings.backend,
            active_voice: settings
                .voice_id
                .unwrap_or_else(|| "System Default".to_string()),
        })
    }

    pub fn list_history(
        &self,
        query: Option<&str>,
        source_filter: Option<&str>,
        limit: u32,
    ) -> VoiceResult<Vec<SpeechHistoryItem>> {
        let db = self.db.lock().map_err(|_| VoiceError::LockPoisoned)?;
        db.list_history(query, source_filter, limit)
    }

    pub fn clear_history(&self) -> VoiceResult<u64> {
        let db = self.db.lock().map_err(|_| VoiceError::LockPoisoned)?;
        let n = db.clear_history()?;
        self.emit("status", None);
        Ok(n)
    }

    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let (lock, cvar) = &*self.queue;
        if let Ok(mut q) = lock.lock() {
            q.shutdown = true;
            q.items.clear();
            cvar.notify_all();
        }
        if let Ok(mut w) = self.worker.lock() {
            if let Some(h) = w.take() {
                let _ = h.join();
            }
        }
    }
}

fn worker_loop(engine: Arc<VoiceEngine>) {
    let mut native_tts = Tts::default().ok();

    loop {
        let item = {
            let (lock, cvar) = &*engine.queue;
            let mut q = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while q.items.is_empty() && !q.shutdown {
                q = match cvar.wait(q) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if q.shutdown {
                return;
            }
            let next = q.items.pop_front();
            if let Some(ref u) = next {
                q.active_id = Some(u.id.clone());
                q.active_sentence = u.sentences.first().cloned();
            }
            next
        };

        let Some(utterance) = item else {
            continue;
        };

        engine.stop_flag.store(false, Ordering::SeqCst);
        let start = Instant::now();
        let mut final_status = "completed";

        if let Ok(db) = engine.db.lock() {
            let _ = db.update_history_status(&utterance.id, "speaking", 0);
        }
        engine.emit("status", None);

        for sentence in &utterance.sentences {
            if engine.stop_flag.load(Ordering::SeqCst) {
                final_status = "interrupted";
                break;
            }
            if let Ok(mut q) = engine.queue.0.lock() {
                q.active_sentence = Some(sentence.clone());
            }
            engine.emit("sentence", Some(sentence.clone()));

            let res = if utterance.backend == "piper"
                && !utterance.piper_binary.trim().is_empty()
                && !utterance.piper_model.trim().is_empty()
            {
                speak_via_piper(
                    &utterance.piper_binary,
                    &utterance.piper_model,
                    sentence,
                    &engine.stop_flag,
                )
            } else {
                speak_via_native(
                    &mut native_tts,
                    sentence,
                    utterance.voice_id.as_deref(),
                    utterance.rate,
                    utterance.pitch,
                    utterance.volume,
                    &engine.stop_flag,
                )
            };

            if let Err(err) = res {
                final_status = "error";
                engine.emit("error", Some(err.to_string()));
                break;
            }
            if engine.stop_flag.load(Ordering::SeqCst) {
                final_status = "interrupted";
                break;
            }
        }

        let elapsed = start.elapsed().as_millis() as u64;
        if let Ok(db) = engine.db.lock() {
            let _ = db.update_history_status(&utterance.id, final_status, elapsed);
        }
        if let Ok(mut q) = engine.queue.0.lock() {
            q.active_id = None;
            q.active_sentence = None;
        }
        engine.emit("status", None);
    }
}

fn speak_via_native(
    tts_opt: &mut Option<Tts>,
    sentence: &str,
    voice_id: Option<&str>,
    rate: f32,
    pitch: f32,
    volume: f32,
    stop_flag: &AtomicBool,
) -> VoiceResult<()> {
    if tts_opt.is_none() {
        *tts_opt = Tts::default().ok();
    }
    let tts = tts_opt
        .as_mut()
        .ok_or_else(|| VoiceError::EngineUnavailable("No native OS TTS backend available".into()))?;

    let features = tts.supported_features();
    if features.voice {
        if let Some(vid) = voice_id {
            if let Ok(voices) = tts.voices() {
                if let Some(found) = voices
                    .into_iter()
                    .find(|v| v.id() == vid || v.name().eq_ignore_ascii_case(vid))
                {
                    let _ = tts.set_voice(&found);
                }
            }
        }
    }

    if features.rate {
        let min_r = tts.min_rate();
        let norm_r = tts.normal_rate();
        let max_r = tts.max_rate();
        let mapped = if rate >= 1.0 {
            norm_r + (max_r - norm_r) * ((rate - 1.0).clamp(0.0, 1.0))
        } else {
            min_r + (norm_r - min_r) * ((rate - 0.5) * 2.0).clamp(0.0, 1.0)
        };
        let _ = tts.set_rate(mapped);
    }

    if features.pitch {
        let min_p = tts.min_pitch();
        let norm_p = tts.normal_pitch();
        let max_p = tts.max_pitch();
        let mapped = if pitch >= 1.0 {
            norm_p + (max_p - norm_p) * ((pitch - 1.0).clamp(0.0, 1.0))
        } else {
            min_p + (norm_p - min_p) * ((pitch - 0.5) * 2.0).clamp(0.0, 1.0)
        };
        let _ = tts.set_pitch(mapped);
    }

    if features.volume {
        let min_v = tts.min_volume();
        let max_v = tts.max_volume();
        let mapped = min_v + (max_v - min_v) * volume.clamp(0.0, 1.0);
        let _ = tts.set_volume(mapped);
    }

    tts.speak(sentence, true)
        .map_err(|e| VoiceError::SynthesisFailed(e.to_string()))?;

    // Wait for utterance completion while honoring instant stop/interrupt
    let wait_start = Instant::now();
    let max_wait = Duration::from_secs(((sentence.len() as u64) / 4).clamp(4, 90));
    thread::sleep(Duration::from_millis(80));
    while wait_start.elapsed() < max_wait {
        if stop_flag.load(Ordering::SeqCst) {
            let _ = tts.stop();
            return Ok(());
        }
        match tts.is_speaking() {
            Ok(true) => thread::sleep(Duration::from_millis(50)),
            Ok(false) => break,
            Err(_) => break,
        }
    }

    Ok(())
}

/// Optional offline neural TTS backend via local `piper` executable + `.onnx` model.
fn speak_via_piper(
    piper_bin: &str,
    model_path: &str,
    sentence: &str,
    stop_flag: &AtomicBool,
) -> VoiceResult<()> {
    let tmp_wav = std::env::temp_dir().join(format!("agent-voice-{}.wav", Uuid::new_v4().simple()));

    let mut child = Command::new(piper_bin)
        .args(["--model", model_path, "--output_file"])
        .arg(&tmp_wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| VoiceError::PiperError(format!("Failed to launch piper: {}", e)))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(sentence.as_bytes());
    }

    let output = child
        .wait_with_output()
        .map_err(|e| VoiceError::PiperError(e.to_string()))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err(VoiceError::PiperError(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    if !stop_flag.load(Ordering::SeqCst) {
        play_wav_file(&tmp_wav)?;
    }
    let _ = std::fs::remove_file(&tmp_wav);
    Ok(())
}

fn play_wav_file(path: &Path) -> VoiceResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let escaped = path.to_string_lossy().replace('\'', "''");
        let status = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "(New-Object Media.SoundPlayer '{}').PlaySync()",
                    escaped
                ),
            ])
            .status()?;
        if !status.success() {
            return Err(VoiceError::SynthesisFailed("WAV playback failed".into()));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("afplay").arg(path).status()?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if Command::new("aplay").arg("-q").arg(path).status().is_err() {
            let _ = Command::new("paplay").arg(path).status();
        }
        Ok(())
    }
}

pub fn is_in_quiet_hours(settings: &VoiceSettings) -> bool {
    if !settings.quiet_hours_enabled {
        return false;
    }
    let Ok(start) = NaiveTime::parse_from_str(&settings.quiet_hours_start, "%H:%M") else {
        return false;
    };
    let Ok(end) = NaiveTime::parse_from_str(&settings.quiet_hours_end, "%H:%M") else {
        return false;
    };
    let now = Local::now().time();
    if start <= end {
        now >= start && now <= end
    } else {
        now >= start || now <= end
    }
}

fn infer_lang_from_piper_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("tr_") || lower.starts_with("tr-") {
        "tr-TR".to_string()
    } else if lower.starts_with("en_gb") {
        "en-GB".to_string()
    } else if lower.starts_with("en_") || lower.starts_with("en-") {
        "en-US".to_string()
    } else if lower.starts_with("de_") {
        "de-DE".to_string()
    } else {
        "neural".to_string()
    }
}
