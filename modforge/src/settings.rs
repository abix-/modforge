//! Persistent mod settings backed by a JSON file under the
//! mod's DLL directory.
//!
//! Generic over the embedding crate's settings struct (must be
//! `Serialize + Deserialize + Default + Clone`). Load on
//! construction, atomically save on every mutation. Missing
//! file -> defaults; parse errors -> defaults + a log line.
//!
//! ```ignore
//! #[derive(Serialize, Deserialize, Default, Clone)]
//! struct TweaksSettings {
//!     #[serde(default)]
//!     stacks: StacksSettings,
//! }
//!
//! static SETTINGS: OnceLock<Settings<TweaksSettings>> = OnceLock::new();
//! fn settings() -> &'static Settings<TweaksSettings> {
//!     SETTINGS.get_or_init(|| Settings::load("tweaks.json"))
//! }
//!
//! // Read:
//! let mult = settings().get().stacks.multiplier;
//!
//! // Write (auto-saves to disk):
//! settings().update(|s| s.stacks.multiplier = 8);
//! ```
//!
//! Threading: mutations and reads are mutex-guarded. The save
//! step happens inside the mutex, so concurrent updates serialize
//! cleanly. Every update writes the entire struct via a temp file
//! and rename for atomicity (POSIX semantics; on Windows
//! `std::fs::rename` over an existing file is also atomic since
//! 1809).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use parking_lot::Mutex;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Handle returned by [`Settings::watch`]. Holding it keeps the
/// watcher running; dropping it runs the undo recorded when the
/// watcher started (stop + join). If the caller lets go of it with
/// `std::mem::forget` or a static, the generation's shutdown still
/// runs that undo.
pub struct WatchHandle {
    stop: Arc<AtomicBool>,
    _undo: crate::shutdown::Undo,
}

impl WatchHandle {
    /// Ask the watcher to stop at its next tick, without waiting.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct Settings<T> {
    inner: Mutex<T>,
    path: PathBuf,
}

impl<T> Settings<T>
where
    T: Serialize + DeserializeOwned + Default + Clone,
{
    /// Load `<DLL_dir>/<file_name>` into memory. Missing or
    /// unparseable file falls back to `T::default()` with a log
    /// line. The path is captured for subsequent `update` /
    /// `save` calls.
    pub fn load(file_name: &str) -> Self {
        let path = match crate::log::dll_dir() {
            Some(d) => d.join(file_name),
            None => PathBuf::from(file_name),
        };
        let initial = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<T>(&text) {
                Ok(v) => {
                    crate::log::log(format_args!("settings: loaded {}", path.display()));
                    v
                }
                Err(e) => {
                    crate::log::log(format_args!(
                        "settings: parse error in {}: {} -- using defaults",
                        path.display(),
                        e
                    ));
                    T::default()
                }
            },
            Err(_) => {
                crate::log::log(format_args!(
                    "settings: {} not found, using defaults",
                    path.display()
                ));
                T::default()
            }
        };
        Self {
            inner: Mutex::new(initial),
            path,
        }
    }

    /// Snapshot the current settings. Cheap clone; safe to call
    /// from any thread.
    pub fn get(&self) -> T {
        self.inner.lock().clone()
    }

    /// Register the `settings` op: the current settings as JSON,
    /// marked for the mini HUD, so the player sees what the mod is
    /// set to without opening the file.
    pub fn register_hud_op(&'static self)
    where
        T: Send + 'static,
    {
        crate::ops::OP_REGISTRY.register(
            crate::ops::OpDef::new("settings", "The mod's settings", "{}", move |_| {
                serde_json::to_value(self.get()).map_err(|e| e.to_string())
            })
            .hud(),
        );
    }

    /// Mutate settings and save the new state to disk. The
    /// closure runs under the lock; keep it short. Returns the
    /// mutated value.
    ///
    /// Save errors are logged but not surfaced. Settings
    /// persistence is best-effort and shouldn't break gameplay
    /// callsites.
    pub fn update<F>(&self, f: F) -> T
    where
        F: FnOnce(&mut T),
    {
        let mut g = self.inner.lock();
        f(&mut *g);
        let snap = g.clone();
        if let Err(e) = save_atomic(&self.path, &*g) {
            crate::log::log(format_args!(
                "settings: save to {} failed: {}",
                self.path.display(),
                e
            ));
        }
        snap
    }

    /// Force a save without mutating. Useful when settings were
    /// updated via raw `set` / direct field access from a
    /// trusted callsite.
    pub fn save(&self) -> std::io::Result<()> {
        let g = self.inner.lock();
        save_atomic(&self.path, &*g)
    }

    /// Path of the backing file. Useful for diagnostic logging.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Re-read the backing file from disk and replace the in-memory
    /// state with whatever it deserializes to. Returns the new
    /// value on success, or an error string + leaves the in-memory
    /// state untouched on parse / IO failure.
    ///
    /// Used by [`watch`](Self::watch) when an mtime change is
    /// detected; also callable directly from a debug-endpoint op
    /// or a tab button.
    pub fn reload(&self) -> Result<T, String> {
        let text = std::fs::read_to_string(&self.path)
            .map_err(|e| format!("read {}: {e}", self.path.display()))?;
        let parsed: T = serde_json::from_str(&text)
            .map_err(|e| format!("parse {}: {e}", self.path.display()))?;
        let snap = parsed.clone();
        *self.inner.lock() = parsed;
        Ok(snap)
    }
}

impl<T> Settings<T>
where
    T: Serialize + DeserializeOwned + Default + Clone + Send + 'static,
{
    /// Spawn a background thread that polls the backing file's
    /// mtime every `interval` and reloads when it changes.
    /// `on_reload` fires after each successful reload with the
    /// new value (the game crate uses this to push the new
    /// settings into per-feature atomics / re-apply CDO writes).
    ///
    /// Drop the returned [`WatchHandle`] to stop the watcher. The
    /// stop flag is checked once per tick, so the drop waits up to
    /// `interval` for the thread to exit.
    ///
    /// Parse errors are logged and skipped. The live in-memory
    /// state is untouched. Subsequent successful reloads recover.
    pub fn watch<F>(self: &Arc<Self>, interval: Duration, on_reload: F) -> WatchHandle
    where
        F: Fn(&T) + Send + 'static,
    {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let this = self.clone();
        let path = self.path.clone();
        let path_for_undo = path.display().to_string();

        let join = std::thread::Builder::new()
            .name("ueforge-settings-watch".into())
            .spawn(move || {
                let mut last_mtime: Option<SystemTime> =
                    std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                loop {
                    if stop_clone.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(interval);
                    if stop_clone.load(Ordering::Relaxed) {
                        return;
                    }
                    let cur_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                    if cur_mtime == last_mtime {
                        continue;
                    }
                    last_mtime = cur_mtime;
                    match this.reload() {
                        Ok(snap) => {
                            crate::log::log(format_args!(
                                "settings: hot-reloaded {}",
                                path.display()
                            ));
                            on_reload(&snap);
                        }
                        Err(e) => {
                            crate::log::log(format_args!("settings: hot-reload skipped: {e}"));
                        }
                    }
                }
            })
            .expect("spawn settings watcher");

        let stop_for_undo = stop.clone();
        let undo = crate::shutdown::SHUTDOWN_REGISTRY.record(
            "settings watch",
            path_for_undo,
            300,
            move || {
                stop_for_undo.store(true, Ordering::Release);
                let _ = join.join();
            },
        );

        WatchHandle { stop, _undo: undo }
    }
}

pub fn save_atomic<T: Serialize>(path: &std::path::Path, value: &T) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| std::io::Error::other(format!("serialize: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
