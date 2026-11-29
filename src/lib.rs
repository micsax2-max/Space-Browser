pub mod ai_builder;
pub mod audio;
pub mod bookmarks_vault;
pub mod chrome_style;
pub mod css;
pub mod dialog_worker;
pub mod directory;
pub mod downloader;
pub mod editing_tools;
pub mod fonts;
pub mod html_converter;
pub mod i18n;
pub mod ide;
pub mod image_cache;
pub mod mesh_router;
pub mod parser;
pub mod renderer;
pub mod scm;
pub mod spaces;
pub mod sql_db;
pub mod theme;
pub mod video;
pub mod zen_templates;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// Decodes the embedded 512x512 RGBA application icon (`assets/icon.png`) for native window
/// and minimized taskbar/dock/panel icons across macOS, Windows, and Linux.
pub fn embedded_app_icon() -> Arc<eframe::egui::IconData> {
    static ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
    if let Ok(img) = image::load_from_memory(ICON_PNG) {
        let rgba = img.into_rgba8();
        let (width, height) = rgba.dimensions();
        Arc::new(eframe::egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        })
    } else {
        Arc::new(eframe::egui::IconData::default())
    }
}

fn is_editable_space_file(p: &Path) -> bool {
    let lower = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    lower.ends_with(".space")
        || lower.ends_with(".sml")
        || lower.ends_with(".scm")
        || lower.ends_with(".space.md")
        || lower.ends_with(".sml.md")
}

/// Spawns **SpaceIDE** in an independent native OS window, preloaded with `sml_content`.
/// Prefers the sibling `space-ide` binary if compiled alongside `space_browser`, and falls back
/// seamlessly to `<current_exe> --ide <file.space>` so launching from the browser always works!
pub fn spawn_standalone_space_ide_window(
    sml_content: &str,
    existing_local_space: Option<&Path>,
) -> Result<PathBuf, String> {
    let target_file = match existing_local_space {
        Some(p) if is_editable_space_file(p) => {
            let _ = std::fs::write(p, sml_content);
            p.to_path_buf()
        }
        _ => {
            let sync_path = std::env::temp_dir().join("space_ide_live_sync.space");
            std::fs::write(&sync_path, sml_content)
                .map_err(|e| format!("Failed writing live session file: {}", e))?;
            sync_path
        }
    };

    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Could not locate current executable: {}", e))?;
    let exe_dir = cur_exe.parent().unwrap_or_else(|| Path::new("."));

    let standalone_bin_name = if cfg!(windows) {
        "space-ide.exe"
    } else {
        "space-ide"
    };
    let sibling_ide_bin = exe_dir.join(standalone_bin_name);

    if sibling_ide_bin.is_file() {
        Command::new(&sibling_ide_bin)
            .arg(&target_file)
            .spawn()
            .map_err(|e| format!("Failed launching {}: {}", sibling_ide_bin.display(), e))?;
    } else {
        Command::new(&cur_exe)
            .arg("--ide")
            .arg(&target_file)
            .spawn()
            .map_err(|e| format!("Failed launching SpaceIDE window: {}", e))?;
    }

    Ok(target_file)
}
