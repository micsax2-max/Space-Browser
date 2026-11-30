use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Non-blocking worker-thread dispatcher for native OS file/folder/save dialogs (`rfd`).
///
/// Why this is critical on macOS (`winit` 0.30 + `rfd` 0.15):
/// Calling `rfd::FileDialog::pick_file()` / `save_file()` / `pick_folder()` synchronously on the
/// main thread inside `eframe::App::update()` runs `[NSOpenPanel runModal]` while `winit`'s
/// `EventHandler` is actively handling `WindowEvent::RedrawRequested`. When Cocoa closes the
/// dialog and restores key-window focus (`windowDidBecomeKey:`), `winit` panics with:
/// `"tried to handle event while another event is currently being handled"`.
///
/// Running `rfd::FileDialog` from a spawned worker thread causes `rfd`'s macOS backend to see
/// `MainThreadMarker::new() == None` and dispatch via GCD's `dispatch2::run_on_main`, which
/// executes cleanly between CFRunLoop turns *after* `eframe::App::update()` has returned.
#[derive(Debug)]
pub struct AsyncDialogQueue<T> {
    outcomes: Arc<Mutex<Vec<T>>>,
    busy: Arc<AtomicBool>,
}

impl<T> Default for AsyncDialogQueue<T> {
    fn default() -> Self {
        Self {
            outcomes: Arc::new(Mutex::new(Vec::new())),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl<T> Clone for AsyncDialogQueue<T> {
    fn clone(&self) -> Self {
        Self {
            outcomes: Arc::clone(&self.outcomes),
            busy: Arc::clone(&self.busy),
        }
    }
}

impl<T: Send + 'static> AsyncDialogQueue<T> {
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// Spawns `task` on a background OS thread if no native dialog is currently open on this queue.
    /// When `task` returns `Some(outcome)`, pushes it to `outcomes` and requests an `egui` repaint.
    pub fn spawn_dialog<F>(&self, ctx: Option<egui::Context>, task: F) -> bool
    where
        F: FnOnce() -> Option<T> + Send + 'static,
    {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }

        let outcomes = Arc::clone(&self.outcomes);
        let busy = Arc::clone(&self.busy);

        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task));
            busy.store(false, Ordering::SeqCst);
            if let Ok(Some(outcome)) = result {
                if let Ok(mut list) = outcomes.lock() {
                    list.push(outcome);
                }
            }
            if let Some(ui_ctx) = ctx {
                ui_ctx.request_repaint();
            }
        });

        true
    }

    /// Drains all completed dialog outcomes on the UI thread at the start of a frame.
    pub fn drain(&self) -> Vec<T> {
        if let Ok(mut list) = self.outcomes.lock() {
            std::mem::take(&mut *list)
        } else {
            Vec::new()
        }
    }

    /// Pushes a synthetic outcome directly (used by automated tests).
    pub fn push_outcome(&self, outcome: T) {
        if let Ok(mut list) = self.outcomes.lock() {
            list.push(outcome);
        }
    }
}

#[derive(Debug)]
pub enum BrowserDialogOutcome {
    OpenDocument(PathBuf),
    SavedCurrentSml(Result<PathBuf, String>),
    FormFileInput {
        state_key: String,
        path: PathBuf,
    },
    DefaultDownloadFolder(PathBuf),
    DownloadSaveAs {
        source: String,
        dest: PathBuf,
        local_fallback: Option<PathBuf>,
    },
    SavePageBytesAs {
        bytes: Vec<u8>,
        source_label: String,
        suggested_name: String,
        dest: PathBuf,
    },
    LoadChromeTheme(Result<(PathBuf, String), String>),
    SaveChromeTheme(Result<PathBuf, String>),
    PickHeaderBgImage(PathBuf),
    ImportBookmarksFile(Result<(PathBuf, String), String>),
    ExportBookmarksFile(Result<PathBuf, String>),
    ImportPasswordsFile(Result<(PathBuf, String), String>),
    ExportPasswordsFile(Result<PathBuf, String>),
    PickCustomSpacepagesFile(PathBuf),
    ImportLanguagePack(Result<(PathBuf, String), String>),
    ExportLanguageTemplate(Result<PathBuf, String>),
}

#[derive(Debug)]
pub enum IdeDialogOutcome {
    OpenDocument(PathBuf),
    SaveDocument(PathBuf),
    AddPicture(PathBuf),
    PickHrefImageSrc(PathBuf),
    PickInspectorNodeSrc {
        node_path: Vec<usize>,
        file_path: PathBuf,
    },
    AddPictureAtPath {
        target_path: Vec<usize>,
        inside: bool,
        file_path: PathBuf,
    },
    LoadHtmlToRecode {
        path: PathBuf,
        result: Result<String, String>,
    },
    PickAiPictureFolder(PathBuf),
    PickPageWallpaper(PathBuf),
    PickNodeWallpaper {
        node_path: Vec<usize>,
        file_path: PathBuf,
    },
    ImportLanguagePack(Result<(PathBuf, String), String>),
    ExportLanguageTemplate(Result<PathBuf, String>),
    LoadScmModule(PathBuf),
    ExportWebHostBundle(PathBuf),
}
