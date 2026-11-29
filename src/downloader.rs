use eframe::egui;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DOWNLOAD_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    InProgress,
    Completed,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct DownloadEntry {
    pub id: usize,
    pub filename: String,
    pub source_url: String,
    pub dest_path: PathBuf,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub status: DownloadStatus,
}

pub fn default_downloads_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let dl = PathBuf::from(&home).join("Downloads");
        if dl.exists() || std::fs::create_dir_all(&dl).is_ok() {
            return dl;
        }
        return PathBuf::from(home).join("Desktop");
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = PathBuf::from(&profile).join("Downloads");
        if dl.exists() {
            return dl;
        }
    }
    PathBuf::from(".")
}

pub fn infer_filename_from_url(raw_url: &str) -> String {
    let without_query = raw_url
        .split('#')
        .next()
        .unwrap_or(raw_url)
        .split('?')
        .next()
        .unwrap_or(raw_url)
        .trim_end_matches('/');

    let candidate = without_query
        .rsplit('/')
        .next()
        .unwrap_or("download.bin")
        .replace("%20", " ");

    let sanitized: String = candidate
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();

    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "download.file".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn unique_destination_path(folder: &Path, filename: &str) -> PathBuf {
    let direct = folder.join(filename);
    if !direct.exists() {
        return direct;
    }
    let p = Path::new(filename);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");

    for n in 1..1000 {
        let numbered = if ext.is_empty() {
            format!("{} ({})", stem, n)
        } else {
            format!("{} ({}).{}", stem, n, ext)
        };
        let candidate = folder.join(numbered);
        if !candidate.exists() {
            return candidate;
        }
    }
    direct
}

pub fn is_space_document_url_or_name(raw: &str) -> bool {
    const SPACE_EXTS: &[&str] = &[
        ".space",
        ".sml",
        ".space.txt",
        ".sml.txt",
        ".space.md",
        ".sml.md",
    ];

    let check_candidate = |s: &str| -> bool {
        let cleaned = s
            .split('#')
            .next()
            .unwrap_or(s)
            .split('?')
            .next()
            .unwrap_or(s)
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim_end_matches('/')
            .to_ascii_lowercase();
        SPACE_EXTS.iter().any(|ext| cleaned.ends_with(ext))
    };

    if check_candidate(raw) {
        return true;
    }

    // Also inspect `Content-Disposition` parameters like `attachment; filename="index.space"`
    for part in raw.split(';') {
        let p = part.trim();
        if let Some((_, val)) = p.split_once('=') {
            let v = val
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .rsplit("''")
                .next()
                .unwrap_or(val);
            if check_candidate(v) {
                return true;
            }
        }
    }

    false
}

pub fn is_likely_download_file_url(raw_url: &str) -> bool {
    if is_space_document_url_or_name(raw_url) {
        return false;
    }
    let path_part = raw_url
        .split('#')
        .next()
        .unwrap_or(raw_url)
        .split('?')
        .next()
        .unwrap_or(raw_url)
        .to_ascii_lowercase();

    const DOWNLOAD_EXTS: &[&str] = &[
        ".zip", ".tar", ".gz", ".tgz", ".7z", ".rar", ".dmg", ".pkg", ".iso", ".exe", ".msi",
        ".deb", ".rpm", ".pdf", ".epub", ".mobi", ".doc", ".docx", ".xls", ".xlsx", ".ppt",
        ".pptx", ".csv", ".mp3", ".flac", ".wav", ".ogg", ".m4a", ".aac", ".opus", ".mp4",
        ".mkv", ".mov", ".webm", ".avi", ".psd",
    ];
    DOWNLOAD_EXTS.iter().any(|ext| path_part.ends_with(ext))
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn reveal_in_file_manager(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        if path.exists() {
            let _ = std::process::Command::new("open")
                .arg("-R")
                .arg(path)
                .spawn();
        } else if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("open").arg(parent).spawn();
        }
    }
    #[cfg(target_os = "windows")]
    {
        let folder = path.parent().unwrap_or(path);
        let _ = std::process::Command::new("explorer").arg(folder).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let folder = path.parent().unwrap_or(path);
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
    }
}

pub struct DownloadManager {
    pub default_dir: PathBuf,
    pub entries: Arc<Mutex<Vec<DownloadEntry>>>,
    next_id: usize,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self {
            default_dir: default_downloads_dir(),
            entries: Arc::new(Mutex::new(Vec::new())),
            next_id: 1,
        }
    }
}

impl DownloadManager {
    pub fn active_count(&self) -> usize {
        self.entries
            .lock()
            .map(|list| {
                list.iter()
                    .filter(|e| e.status == DownloadStatus::InProgress)
                    .count()
            })
            .unwrap_or(0)
    }

    /// Immediately starts downloading `source` into `self.default_dir` (`~/Downloads` by default).
    pub fn download_to_default_dir(
        &mut self,
        ctx: &egui::Context,
        source: &str,
        suggested_name: Option<&str>,
        local_resolved_fallback: Option<PathBuf>,
    ) -> PathBuf {
        let _ = std::fs::create_dir_all(&self.default_dir);
        let fname = suggested_name
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| infer_filename_from_url(source));
        let dest = unique_destination_path(&self.default_dir, &fname);
        self.spawn_download_to_path(ctx, source, dest.clone(), local_resolved_fallback);
        dest
    }

    /// Opens a native folder/file dialog initialized at `self.default_dir` (`~/Downloads`)
    /// so the user can pick any folder and filename on disk.
    pub fn download_save_as(
        &mut self,
        ctx: &egui::Context,
        source: &str,
        suggested_name: Option<&str>,
        local_resolved_fallback: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let fname = suggested_name
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| infer_filename_from_url(source));

        let chosen = rfd::FileDialog::new()
            .set_directory(&self.default_dir)
            .set_file_name(&fname)
            .save_file()?;

        self.spawn_download_to_path(ctx, source, chosen.clone(), local_resolved_fallback);
        Some(chosen)
    }

    pub fn save_bytes_with_choice(
        &mut self,
        bytes: &[u8],
        source_label: &str,
        suggested_name: &str,
        choose_folder: bool,
    ) -> Result<PathBuf, String> {
        let dest = if choose_folder {
            rfd::FileDialog::new()
                .set_directory(&self.default_dir)
                .set_file_name(suggested_name)
                .save_file()
                .ok_or_else(|| "Save cancelled".to_string())?
        } else {
            let _ = std::fs::create_dir_all(&self.default_dir);
            unique_destination_path(&self.default_dir, suggested_name)
        };

        std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
        self.record_saved_bytes(dest.clone(), bytes.len(), source_label, suggested_name);
        Ok(dest)
    }

    pub fn record_saved_bytes(
        &mut self,
        dest: PathBuf,
        bytes_len: usize,
        source_label: &str,
        suggested_name: &str,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        let filename = dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(suggested_name)
            .to_string();
        if let Ok(mut list) = self.entries.lock() {
            list.insert(
                0,
                DownloadEntry {
                    id,
                    filename,
                    source_url: source_label.to_string(),
                    dest_path: dest,
                    bytes_downloaded: bytes_len as u64,
                    total_bytes: Some(bytes_len as u64),
                    status: DownloadStatus::Completed,
                },
            );
        }
    }

    pub fn spawn_download_to_path(
        &mut self,
        ctx: &egui::Context,
        source: &str,
        dest_path: PathBuf,
        local_resolved_fallback: Option<PathBuf>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        let filename = dest_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download")
            .to_string();

        if let Ok(mut list) = self.entries.lock() {
            list.insert(
                0,
                DownloadEntry {
                    id,
                    filename,
                    source_url: source.to_string(),
                    dest_path: dest_path.clone(),
                    bytes_downloaded: 0,
                    total_bytes: None,
                    status: DownloadStatus::InProgress,
                },
            );
        }

        let entries_arc = Arc::clone(&self.entries);
        let src_owned = source.trim().to_string();
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let is_http =
                src_owned.starts_with("http://") || src_owned.starts_with("https://");

            if is_http {
                let agent = ureq::AgentBuilder::new()
                    .timeout_connect(Duration::from_secs(10))
                    .timeout_read(Duration::from_secs(60))
                    .build();

                match agent
                    .get(&src_owned)
                    .set("User-Agent", DOWNLOAD_USER_AGENT)
                    .call()
                {
                    Ok(resp) => {
                        let total_opt = resp
                            .header("Content-Length")
                            .and_then(|h| h.parse::<u64>().ok());
                        if let Ok(mut list) = entries_arc.lock() {
                            if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                entry.total_bytes = total_opt;
                            }
                        }

                        if let Some(parent) = dest_path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }

                        match File::create(&dest_path) {
                            Ok(mut out_file) => {
                                let mut reader = resp.into_reader();
                                let mut buf = [0u8; 32 * 1024];
                                let mut downloaded: u64 = 0;
                                let mut write_err: Option<String> = None;

                                loop {
                                    match reader.read(&mut buf) {
                                        Ok(0) => break,
                                        Ok(n) => {
                                            if let Err(e) = out_file.write_all(&buf[..n]) {
                                                write_err = Some(format!("Disk write error: {}", e));
                                                break;
                                            }
                                            downloaded += n as u64;
                                            if let Ok(mut list) = entries_arc.lock() {
                                                if let Some(entry) =
                                                    list.iter_mut().find(|e| e.id == id)
                                                {
                                                    entry.bytes_downloaded = downloaded;
                                                }
                                            }
                                            ctx_clone.request_repaint();
                                        }
                                        Err(e) => {
                                            write_err = Some(format!("Network stream error: {}", e));
                                            break;
                                        }
                                    }
                                }

                                let _ = out_file.flush();
                                if let Ok(mut list) = entries_arc.lock() {
                                    if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                        entry.bytes_downloaded = downloaded;
                                        entry.status = match write_err {
                                            Some(err) => DownloadStatus::Failed(err),
                                            None => DownloadStatus::Completed,
                                        };
                                    }
                                }
                            }
                            Err(e) => {
                                if let Ok(mut list) = entries_arc.lock() {
                                    if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                        entry.status = DownloadStatus::Failed(format!(
                                            "Cannot create file: {}",
                                            e
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        if let Ok(mut list) = entries_arc.lock() {
                            if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                entry.status =
                                    DownloadStatus::Failed(format!("HTTP error: {}", e));
                            }
                        }
                    }
                }
            } else {
                // Local file copy
                let local_src = local_resolved_fallback.unwrap_or_else(|| PathBuf::from(&src_owned));
                if let Some(parent) = dest_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::copy(&local_src, &dest_path) {
                    Ok(bytes_copied) => {
                        if let Ok(mut list) = entries_arc.lock() {
                            if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                entry.bytes_downloaded = bytes_copied;
                                entry.total_bytes = Some(bytes_copied);
                                entry.status = DownloadStatus::Completed;
                            }
                        }
                    }
                    Err(e) => {
                        if let Ok(mut list) = entries_arc.lock() {
                            if let Some(entry) = list.iter_mut().find(|e| e.id == id) {
                                entry.status = DownloadStatus::Failed(format!(
                                    "Could not copy '{}': {}",
                                    local_src.display(),
                                    e
                                ));
                            }
                        }
                    }
                }
            }
            ctx_clone.request_repaint();
        });
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filename_inference_and_save_bytes() {
        assert_eq!(
            infer_filename_from_url("https://example.com/music/Autumn%20Approach.flac?dl=1"),
            "Autumn Approach.flac"
        );
        assert!(is_likely_download_file_url(
            "https://example.com/archive.zip?token=abc"
        ));
        assert!(!is_likely_download_file_url("https://example.com/index.html"));

        let tmp_dir = std::env::temp_dir().join("space_browser_dl_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let mut dm = DownloadManager {
            default_dir: tmp_dir.clone(),
            ..Default::default()
        };
        let saved = dm
            .save_bytes_with_choice(b"hello space", "https://example.com/test.txt", "test.txt", false)
            .expect("should save bytes");
        assert!(saved.exists());
        assert_eq!(std::fs::read(&saved).unwrap(), b"hello space");

        // Second save with same name creates unique `(1)` path without overwriting
        let saved2 = dm
            .save_bytes_with_choice(b"second", "https://example.com/test.txt", "test.txt", false)
            .expect("should save unique numbered file");
        assert_ne!(saved, saved2);
        assert!(saved2.exists());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
