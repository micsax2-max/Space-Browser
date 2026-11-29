use crate::css::parse_css_color;
use base64::Engine as _;
use eframe::egui::{self, Color32};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use url::Url;

const IMAGE_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const WORKER_COUNT: usize = 16;
pub const OPTIMIZED_MAX_DIMENSION_PX: u32 = 1280;
pub const FULL_RES_MAX_DIMENSION_PX: u32 = 4096;
pub const DEFAULT_MAX_CACHE_FILES: usize = 72;
pub const DEFAULT_MAX_CACHE_BYTES: u64 = 48 * 1024 * 1024;

static TMP_WRITE_SEQ: AtomicU64 = AtomicU64::new(1);
static CACHE_OP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy)]
pub struct CacheUsageStat {
    pub hits: u64,
    pub last_used_secs: u64,
    pub byte_size: u64,
}

static CACHE_USAGE: OnceLock<Mutex<HashMap<PathBuf, CacheUsageStat>>> = OnceLock::new();

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn usage_manifest_path() -> PathBuf {
    temp_media_cache_dir().join("cache_usage.tsv")
}

fn cache_usage_map() -> &'static Mutex<HashMap<PathBuf, CacheUsageStat>> {
    CACHE_USAGE.get_or_init(|| {
        let mut map = HashMap::new();
        let manifest = usage_manifest_path();
        if let Ok(raw) = std::fs::read_to_string(&manifest) {
            for line in raw.lines() {
                let mut parts = line.splitn(4, '\t');
                let (Some(h_s), Some(t_s), Some(b_s), Some(p_s)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                if let (Ok(hits), Ok(last_used_secs), Ok(byte_size)) =
                    (h_s.parse::<u64>(), t_s.parse::<u64>(), b_s.parse::<u64>())
                {
                    let pb = PathBuf::from(p_s);
                    if pb.is_file() {
                        map.insert(
                            pb,
                            CacheUsageStat {
                                hits,
                                last_used_secs,
                                byte_size,
                            },
                        );
                    }
                }
            }
        }
        Mutex::new(map)
    })
}

fn persist_usage_map_locked(map: &HashMap<PathBuf, CacheUsageStat>) {
    let mut out = String::with_capacity(map.len() * 64);
    for (p, st) in map {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            st.hits,
            st.last_used_secs,
            st.byte_size,
            p.display()
        ));
    }
    let _ = std::fs::write(usage_manifest_path(), out);
}

pub fn record_cache_hit(path: &Path) {
    let byte_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let now = now_unix_secs();
    if let Ok(mut guard) = cache_usage_map().lock() {
        let entry = guard.entry(path.to_path_buf()).or_insert(CacheUsageStat {
            hits: 0,
            last_used_secs: now,
            byte_size,
        });
        entry.hits = entry.hits.saturating_add(1);
        entry.last_used_secs = now;
        if byte_size > 0 {
            entry.byte_size = byte_size;
        }
        let op = CACHE_OP_SEQ.fetch_add(1, Ordering::Relaxed);
        if op % 16 == 0 {
            persist_usage_map_locked(&guard);
        }
    }
}

/// Prunes `temp_media_cache_dir()` to keep total files `<= max_files` and total bytes `<= max_total_bytes`,
/// evicting one-off / stale pictures first while preserving frequently-used pictures (`hits >= 2`).
/// Returns the number of cache files removed.
pub fn prune_media_cache_keep_frequent(max_files: usize, max_total_bytes: u64) -> usize {
    let dir = temp_media_cache_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return 0;
    };
    let now = now_unix_secs();
    let cutoff_24h = now.saturating_sub(24 * 3600);

    let mut files: Vec<(PathBuf, u64, u64, u64)> = Vec::new(); // (path, bytes, hits, last_used)
    let mut removed = 0usize;

    let mut guard = match cache_usage_map().lock() {
        Ok(g) => g,
        Err(_) => return 0,
    };

    for entry in entries.flatten() {
        let p = entry.path();
        let fname = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if fname == "cache_usage.tsv" || fname.contains(".tmp_") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let bytes = meta.len();
        let mtime_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(now);

        let stat = guard.entry(p.clone()).or_insert(CacheUsageStat {
            hits: 1,
            last_used_secs: mtime_secs,
            byte_size: bytes,
        });
        stat.byte_size = bytes;

        // Immediately remove ancient (>24h) rarely-used (`hits < 3`) files
        if stat.last_used_secs < cutoff_24h && stat.hits < 3 {
            if std::fs::remove_file(&p).is_ok() {
                guard.remove(&p);
                removed += 1;
                continue;
            }
        }
        files.push((p, bytes, stat.hits, stat.last_used_secs));
    }

    let mut total_bytes: u64 = files.iter().map(|(_, b, _, _)| *b).sum();
    let mut total_count = files.len();

    if total_count > max_files || total_bytes > max_total_bytes {
        // Retention score: frequent items (`hits`) gain strong protection; larger single-use items evict first!
        files.sort_by_key(|(_, bytes, hits, last_used)| {
            let freq_bonus = hits.saturating_mul(7_200);
            let size_penalty = (*bytes / (256 * 1024)).min(3_600);
            last_used.saturating_add(freq_bonus).saturating_sub(size_penalty)
        });

        for (p, bytes, _, _) in files {
            if total_count <= max_files && total_bytes <= max_total_bytes {
                break;
            }
            if std::fs::remove_file(&p).is_ok() {
                guard.remove(&p);
                total_count = total_count.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(bytes);
                removed += 1;
            }
        }
    }

    guard.retain(|p, _| p.is_file());
    persist_usage_map_locked(&guard);
    removed
}

pub fn cache_stats_summary() -> (usize, u64) {
    let dir = temp_media_cache_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|s| s.to_str()) == Some("png") {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    count += 1;
                    bytes += m.len();
                }
            }
        }
    }
    (count, bytes)
}

#[derive(Debug, Clone)]
pub struct GifFrameRgba {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    pub delay_ms: u32,
}

#[derive(Debug, Clone)]
pub struct DecodedGifAnimation {
    pub width: usize,
    pub height: usize,
    pub total_duration_ms: u64,
    pub frames: Vec<GifFrameRgba>,
}

/// Decodes a multi-frame `.gif` animation (`>= 2` frames) into ready-to-render RGBA frames with frame delays.
/// Caps frame dimensions to `<= 640px` and frame count to `<= 64` so fun GIF animations play smoothly with low RAM.
pub fn try_decode_animated_gif_bytes(bytes: &[u8]) -> Option<DecodedGifAnimation> {
    use image::AnimationDecoder as _;
    if bytes.len() < 16 || !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return None;
    }
    let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let mut out_frames = Vec::new();
    for frame_res in decoder.into_frames().take(64) {
        let frame = frame_res.ok()?;
        let (num, denom) = frame.delay().numer_denom_ms();
        let raw_ms = if denom == 0 { 80 } else { num / denom };
        let delay_ms = raw_ms.clamp(25, 2_000);
        let buf = frame.into_buffer();
        let (w, h) = (buf.width(), buf.height());
        if w == 0 || h == 0 {
            continue;
        }
        let rgba_buf = if w > 640 || h > 640 {
            image::DynamicImage::ImageRgba8(buf)
                .resize(640, 640, image::imageops::FilterType::Triangle)
                .to_rgba8()
        } else {
            buf
        };
        out_frames.push(GifFrameRgba {
            width: rgba_buf.width() as usize,
            height: rgba_buf.height() as usize,
            pixels: rgba_buf.into_raw(),
            delay_ms,
        });
    }
    if out_frames.len() >= 2 {
        let width = out_frames[0].width;
        let height = out_frames[0].height;
        let total_duration_ms: u64 = out_frames
            .iter()
            .map(|f| u64::from(f.delay_ms.max(20)))
            .sum::<u64>()
            .max(40);
        Some(DecodedGifAnimation {
            width,
            height,
            total_duration_ms,
            frames: out_frames,
        })
    } else {
        None
    }
}

pub fn try_decode_animated_gif_file(path: &Path) -> Option<DecodedGifAnimation> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "gif" {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    try_decode_animated_gif_bytes(&bytes)
}

/// Uploads an RGBA8 image into an `egui::TextureHandle` while strictly respecting the active GPU's
/// `ctx.input(|i| i.max_texture_side)` limit (e.g. `2048` on headless/older contexts or `8192`+ on Metal/OpenGL),
/// ensuring `full_resolution: true` pictures never trigger an `egui` max-texture-side panic!
pub fn load_gpu_safe_texture(
    ctx: &egui::Context,
    name: &str,
    width: usize,
    height: usize,
    pixels: &[u8],
) -> egui::TextureHandle {
    let max_side = ctx.input(|i| i.max_texture_side).max(512);
    if width <= max_side && height <= max_side && pixels.len() >= width.saturating_mul(height).saturating_mul(4) {
        let ci = egui::ColorImage::from_rgba_unmultiplied([width, height], pixels);
        return ctx.load_texture(name, ci, egui::TextureOptions::LINEAR);
    }
    if let Some(rgba) = image::RgbaImage::from_raw(width as u32, height as u32, pixels.to_vec()) {
        let resized = image::DynamicImage::ImageRgba8(rgba)
            .resize(
                max_side as u32,
                max_side as u32,
                image::imageops::FilterType::Triangle,
            )
            .to_rgba8();
        let rw = resized.width() as usize;
        let rh = resized.height() as usize;
        let ci = egui::ColorImage::from_rgba_unmultiplied([rw, rh], resized.as_raw());
        return ctx.load_texture(name, ci, egui::TextureOptions::LINEAR);
    }
    let safe_w = width.clamp(1, max_side);
    let safe_h = height.clamp(1, max_side);
    let ci = egui::ColorImage::new([safe_w, safe_h], Color32::TRANSPARENT);
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

#[derive(Debug, Clone)]
pub struct RecodedImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    pub temp_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct LoadedImageResult {
    pub key: String,
    pub temp_path: Option<PathBuf>,
    pub result: Result<(usize, usize, Vec<u8>), String>,
}

/// Returns the dedicated temporary media directory where SpaceBrowser & SpaceIDE transcode
/// ("recode") every downloaded, inline `data:image/...`, and vector SVG picture into normalized
/// `.png` files for fast non-blocking rendering.
pub fn temp_media_cache_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("space_browser_media_cache");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Deterministic 128-bit FNV-1a hash so identical URLs or `data:image/...` payloads map to the
/// exact same recoded `.png` file inside `temp_media_cache_dir()`.
pub fn fnv1a_128(bytes: &[u8]) -> u128 {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    let prime: u128 = 0x0000000001000000000000000000013b;
    for &b in bytes {
        hash ^= b as u128;
        hash = hash.wrapping_mul(prime);
    }
    hash
}

pub fn cache_path_for_source(source_key: &str) -> PathBuf {
    let h = fnv1a_128(source_key.trim().as_bytes());
    temp_media_cache_dir().join(format!("img_{:032x}.png", h))
}

/// Unescapes JavaScript string escape sequences commonly used by Google Search (`_setImagesSrc`)
/// and dynamic web apps for deferred base64 thumbnails (`\x3d` -> `=`, `\x26` -> `&`, `\/` -> `/`).
pub fn unescape_js_image_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                '/' => {
                    out.push('/');
                    i += 2;
                    continue;
                }
                '\'' => {
                    out.push('\'');
                    i += 2;
                    continue;
                }
                '"' => {
                    out.push('"');
                    i += 2;
                    continue;
                }
                '\\' => {
                    out.push('\\');
                    i += 2;
                    continue;
                }
                'n' | 'r' | 't' => {
                    i += 2;
                    continue;
                }
                'x' if i + 3 < chars.len() => {
                    let hex: String = chars[i + 2..=i + 3].iter().collect();
                    if let Ok(b) = u8::from_str_radix(&hex, 16) {
                        out.push(b as char);
                        i += 4;
                        continue;
                    }
                }
                'u' if i + 5 < chars.len() => {
                    let hex: String = chars[i + 2..=i + 5].iter().collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                            i += 6;
                            continue;
                        }
                    }
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn percent_decode_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn is_known_1x1_spacer_uri(src: &str) -> bool {
    let s = src.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("about:blank") {
        return true;
    }
    let lower_prefix: String = s.chars().take(64).collect::<String>().to_ascii_lowercase();
    // Standard 1x1 GIF / PNG transparent tracking spacers used as placeholders before JS hydration
    lower_prefix.starts_with("data:image/gif;base64,r0lgodlhaqab")
        || lower_prefix.starts_with("data:image/gif;base64,r0lgodlhbaae")
        || lower_prefix.starts_with("data:image/png;base64,ivborw0kggoaaaansuheugaaaaeaaaab")
}

fn looks_like_svg_bytes(bytes: &[u8], hint: &str) -> bool {
    let hl = hint.to_ascii_lowercase();
    if hl.contains("image/svg") || hl.ends_with(".svg") || hl.contains(".svg?") {
        return true;
    }
    let probe_len = bytes.len().min(512);
    let prefix = String::from_utf8_lossy(&bytes[..probe_len])
        .trim_start_matches('\u{feff}')
        .trim_start()
        .to_ascii_lowercase();
    prefix.starts_with("<svg")
        || (prefix.starts_with("<?xml") && prefix.contains("<svg"))
        || (prefix.starts_with("<!doctype svg") && prefix.contains("<svg"))
}

fn save_rgba_png_atomic(dest_png: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let seq = TMP_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = dest_png.with_extension(format!("tmp_{}_{}.png", std::process::id(), seq));
    image::save_buffer_with_format(
        &tmp_path,
        rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("Failed writing recoded PNG: {}", e))?;

    if let Err(e) = std::fs::rename(&tmp_path, dest_png) {
        let _ = std::fs::copy(&tmp_path, dest_png);
        let _ = std::fs::remove_file(&tmp_path);
        if !dest_png.exists() {
            return Err(format!("Failed finalizing recoded PNG: {}", e));
        }
    }
    Ok(())
}

/// Loads an already-recoded `.png` from the temp folder if valid, recording a cache usage hit!
pub fn load_cached_temp_png(dest_png: &Path) -> Option<RecodedImage> {
    if !dest_png.is_file() {
        return None;
    }
    let bytes = std::fs::read(dest_png).ok()?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    if w == 0 || h == 0 {
        return None;
    }
    record_cache_hit(dest_png);
    Some(RecodedImage {
        width: w,
        height: h,
        pixels: rgba.into_raw(),
        temp_path: dest_png.to_path_buf(),
    })
}

/// Decodes any supported raster image (JPEG, PNG, WebP, GIF, AVIF, BMP, ICO, TIFF, QOI, TGA, PNM)
/// OR vector SVG (`<svg>...</svg>`), filters out 1x1 spacer tracking pixels, downscales oversized
/// dimensions smoothly (`<= 1280px` by default for cache efficiency, or `<= 4096px` when `full_res`
/// is true), and **recodes** a clean normalized RGBA `.png` into `dest_png`!
pub fn decode_and_recode_bytes_to_temp(
    bytes: &[u8],
    hint: &str,
    dest_png: &Path,
) -> Result<RecodedImage, String> {
    decode_and_recode_bytes_to_temp_with_mode(bytes, hint, dest_png, false)
}

pub fn decode_and_recode_bytes_to_temp_with_mode(
    bytes: &[u8],
    hint: &str,
    dest_png: &Path,
    full_res: bool,
) -> Result<RecodedImage, String> {
    if bytes.is_empty() {
        return Err("Empty image payload".into());
    }

    if looks_like_svg_bytes(bytes, hint) {
        let svg_str = String::from_utf8_lossy(bytes);
        let (w, h, pixels) = rasterize_svg_to_rgba(&svg_str)?;
        save_rgba_png_atomic(dest_png, w as u32, h as u32, &pixels)?;
        record_cache_hit(dest_png);
        maybe_periodic_prune();
        return Ok(RecodedImage {
            width: w,
            height: h,
            pixels,
            temp_path: dest_png.to_path_buf(),
        });
    }

    let dyn_img =
        image::load_from_memory(bytes).map_err(|e| format!("Image decode error: {}", e))?;
    let orig_w = dyn_img.width();
    let orig_h = dyn_img.height();

    if orig_w == 0 || orig_h == 0 {
        return Err("Zero-dimension image".into());
    }
    if orig_w <= 1 && orig_h <= 1 {
        return Err("1x1 tracking/spacer pixel skipped".into());
    }

    let max_dim = if full_res {
        FULL_RES_MAX_DIMENSION_PX
    } else {
        OPTIMIZED_MAX_DIMENSION_PX
    };
    let normalized = if orig_w > max_dim || orig_h > max_dim {
        dyn_img.resize(
            max_dim,
            max_dim,
            if full_res {
                image::imageops::FilterType::CatmullRom
            } else {
                image::imageops::FilterType::Triangle
            },
        )
    } else {
        dyn_img
    };

    let rgba = normalized.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let raw_pixels = rgba.into_raw();

    if w <= 2 && h <= 2 && raw_pixels.chunks_exact(4).all(|px| px[3] < 8) {
        return Err("Transparent spacer pixel skipped".into());
    }

    save_rgba_png_atomic(dest_png, w, h, &raw_pixels)?;
    record_cache_hit(dest_png);
    maybe_periodic_prune();
    Ok(RecodedImage {
        width: w as usize,
        height: h as usize,
        pixels: raw_pixels,
        temp_path: dest_png.to_path_buf(),
    })
}

fn maybe_periodic_prune() {
    let op = CACHE_OP_SEQ.load(Ordering::Relaxed);
    if op % 12 == 0 {
        let _ = prune_media_cache_keep_frequent(DEFAULT_MAX_CACHE_FILES, DEFAULT_MAX_CACHE_BYTES);
    }
}

/// Decodes any `data:image/...` URI (including base64 with embedded whitespace/URL-escapes,
/// URL-safe base64, JS-escaped Google `_setImagesSrc` data URIs, and raw/percent-encoded
/// `data:image/svg+xml,...`) and **recodes** it into a normalized `.png` file inside
/// `temp_media_cache_dir()`, returning its local `PathBuf`!
pub fn recode_data_uri_to_temp_file(raw_uri: &str) -> Option<PathBuf> {
    recode_data_uri_to_temp_file_with_mode(raw_uri, false)
}

pub fn recode_data_uri_to_temp_file_with_mode(raw_uri: &str, full_res: bool) -> Option<PathBuf> {
    let unescaped = unescape_js_image_string(raw_uri);
    let trimmed = unescaped.trim().trim_matches('"').trim_matches('\'').trim();
    if is_known_1x1_spacer_uri(trimmed) {
        return None;
    }
    let lower_head: String = trimmed.chars().take(16).collect::<String>().to_ascii_lowercase();
    if !lower_head.starts_with("data:image/") && !lower_head.starts_with("data:img/") {
        return None;
    }

    let mode_tag = if full_res { ":full" } else { ":opt" };
    let dest_png = cache_path_for_source(&format!("{}{}", trimmed, mode_tag));
    if dest_png.is_file() {
        record_cache_hit(&dest_png);
        return Some(dest_png);
    }

    let rest = &trimmed[5..]; // after `data:`
    let (meta, payload) = rest.split_once(',')?;
    let meta_lower = meta.to_ascii_lowercase();

    let raw_bytes: Vec<u8> = if meta_lower.contains(";base64") {
        let maybe_unpct = if payload.contains('%') {
            String::from_utf8_lossy(&percent_decode_bytes(payload)).into_owned()
        } else {
            payload.to_string()
        };
        let mut clean_b64 = String::with_capacity(maybe_unpct.len());
        for ch in maybe_unpct.chars() {
            if ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' {
                clean_b64.push(ch);
            } else if ch == '-' {
                clean_b64.push('+');
            } else if ch == '_' {
                clean_b64.push('/');
            }
        }
        if clean_b64.is_empty() {
            return None;
        }
        base64::engine::general_purpose::STANDARD_NO_PAD
            .decode(clean_b64.trim_end_matches('='))
            .or_else(|_| {
                let mut padded = clean_b64;
                while padded.len() % 4 != 0 {
                    padded.push('=');
                }
                base64::engine::general_purpose::STANDARD.decode(&padded)
            })
            .ok()?
    } else {
        percent_decode_bytes(payload)
    };

    decode_and_recode_bytes_to_temp_with_mode(&raw_bytes, &meta_lower, &dest_png, full_res)
        .ok()
        .map(|r| r.temp_path)
}

/// Loads a local image file, recoding non-temp-cached formats (WebP, JPEG, GIF, SVG, AVIF, etc.)
/// into `temp_media_cache_dir()` so every displayed picture has a normalized PNG in the temp cache.
pub fn load_or_recode_local_image(local_path: &Path) -> Result<RecodedImage, String> {
    load_or_recode_local_image_with_mode(local_path, false)
}

pub fn load_or_recode_local_image_with_mode(
    local_path: &Path,
    full_res: bool,
) -> Result<RecodedImage, String> {
    let cache_dir = temp_media_cache_dir();
    if local_path.starts_with(&cache_dir) {
        if let Some(cached) = load_cached_temp_png(local_path) {
            return Ok(cached);
        }
    }

    let mtime_ns = std::fs::metadata(local_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mode_tag = if full_res { "full" } else { "opt" };
    let key = format!("file://{}:{}:{}", local_path.display(), mtime_ns, mode_tag);
    let dest_png = cache_path_for_source(&key);

    if let Some(cached) = load_cached_temp_png(&dest_png) {
        return Ok(cached);
    }

    let bytes =
        std::fs::read(local_path).map_err(|e| format!("File not found ({})", e))?;
    let hint = local_path.to_string_lossy();
    decode_and_recode_bytes_to_temp_with_mode(&bytes, &hint, &dest_png, full_res)
}

// ============================================================================
// PERSISTENT CONNECTION-POOLED 16-WORKER IMAGE LOADER POOL
// ============================================================================

struct WorkerTask {
    cache_key: String,
    url: String,
    referer: Option<String>,
    full_res: bool,
}

struct WaiterEntry {
    queue: Arc<Mutex<Vec<LoadedImageResult>>>,
    counter: Option<Arc<AtomicUsize>>,
    ctx: egui::Context,
}

type WaiterList = Vec<WaiterEntry>;

pub struct ImageLoaderPool {
    sender: mpsc::Sender<WorkerTask>,
    in_flight: Arc<Mutex<HashMap<String, WaiterList>>>,
}

static GLOBAL_IMAGE_POOL: OnceLock<ImageLoaderPool> = OnceLock::new();

impl ImageLoaderPool {
    pub fn global() -> &'static Self {
        GLOBAL_IMAGE_POOL.get_or_init(Self::new_pool)
    }

    fn new_pool() -> Self {
        let (tx, rx) = mpsc::channel::<WorkerTask>();
        let shared_rx = Arc::new(Mutex::new(rx));
        let in_flight: Arc<Mutex<HashMap<String, WaiterList>>> =
            Arc::new(Mutex::new(HashMap::new()));

        let shared_agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(4))
            .timeout_read(Duration::from_secs(8))
            .max_idle_connections(64)
            .max_idle_connections_per_host(16)
            .build();

        // Background house-keeping on temp folder keeping frequently-used pictures and pruning stale ones
        std::thread::spawn(prune_old_temp_files);

        for worker_idx in 0..WORKER_COUNT {
            let rx_clone = Arc::clone(&shared_rx);
            let inflight_clone = Arc::clone(&in_flight);
            let agent = shared_agent.clone();

            let _ = std::thread::Builder::new()
                .name(format!("space-img-worker-{}", worker_idx))
                .spawn(move || loop {
                    let task = {
                        let Ok(guard) = rx_clone.lock() else {
                            break;
                        };
                        match guard.recv() {
                            Ok(t) => t,
                            Err(_) => break,
                        }
                    };

                    let outcome = fetch_and_recode_remote_url(
                        &agent,
                        &task.url,
                        task.referer.as_deref(),
                        task.full_res,
                    );
                    let (temp_path, res_tuple) = match outcome {
                        Ok(recoded) => (
                            Some(recoded.temp_path),
                            Ok((recoded.width, recoded.height, recoded.pixels)),
                        ),
                        Err(err) => (None, Err(err)),
                    };

                    let waiters = if let Ok(mut map) = inflight_clone.lock() {
                        map.remove(&task.cache_key).unwrap_or_default()
                    } else {
                        Vec::new()
                    };

                    for waiter in waiters {
                        if let Ok(mut q) = waiter.queue.lock() {
                            q.push(LoadedImageResult {
                                key: task.cache_key.clone(),
                                temp_path: temp_path.clone(),
                                result: res_tuple.clone(),
                            });
                        }
                        if let Some(cnt) = waiter.counter {
                            cnt.fetch_sub(1, Ordering::Relaxed);
                        }
                        waiter.ctx.request_repaint();
                    }
                });
        }

        Self {
            sender: tx,
            in_flight,
        }
    }

    /// Enqueues a remote `http://` or `https://` image URL for non-blocking download + temp-folder
    /// PNG recoding. Deduplicates concurrent requests for the same URL automatically!
    pub fn enqueue(
        &self,
        url: &str,
        page_referer: Option<&Url>,
        result_queue: Arc<Mutex<Vec<LoadedImageResult>>>,
        in_flight_counter: Option<Arc<AtomicUsize>>,
        ctx: &egui::Context,
    ) {
        let key = url.trim().to_string();
        self.enqueue_with_mode(
            &key,
            &key,
            page_referer,
            false,
            result_queue,
            in_flight_counter,
            ctx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn enqueue_with_mode(
        &self,
        cache_key: &str,
        url: &str,
        page_referer: Option<&Url>,
        full_res: bool,
        result_queue: Arc<Mutex<Vec<LoadedImageResult>>>,
        in_flight_counter: Option<Arc<AtomicUsize>>,
        ctx: &egui::Context,
    ) {
        let clean_url = url.trim().to_string();
        let clean_key = cache_key.trim().to_string();
        if clean_url.is_empty() || clean_key.is_empty() {
            return;
        }

        if let Some(cnt) = &in_flight_counter {
            cnt.fetch_add(1, Ordering::Relaxed);
        }

        let referer_origin = page_referer.and_then(|u| {
            if matches!(u.scheme(), "http" | "https") {
                Some(format!("{}://{}/", u.scheme(), u.host_str().unwrap_or("")))
            } else {
                None
            }
        });

        let entry = WaiterEntry {
            queue: result_queue,
            counter: in_flight_counter,
            ctx: ctx.clone(),
        };

        let should_dispatch = if let Ok(mut map) = self.in_flight.lock() {
            if let Some(existing_waiters) = map.get_mut(&clean_key) {
                existing_waiters.push(entry);
                false
            } else {
                map.insert(clean_key.clone(), vec![entry]);
                true
            }
        } else {
            false
        };

        if should_dispatch {
            let _ = self.sender.send(WorkerTask {
                cache_key: clean_key,
                url: clean_url,
                referer: referer_origin,
                full_res,
            });
        }
    }
}

fn fetch_and_recode_remote_url(
    agent: &ureq::Agent,
    url: &str,
    referer: Option<&str>,
    full_res: bool,
) -> Result<RecodedImage, String> {
    let mode_tag = if full_res { ":full" } else { ":opt" };
    let dest_png = cache_path_for_source(&format!("{}{}", url, mode_tag));
    if let Some(cached) = load_cached_temp_png(&dest_png) {
        return Ok(cached);
    }

    let mut req = agent
        .get(url)
        .set("User-Agent", IMAGE_USER_AGENT)
        .set(
            "Accept",
            "image/avif,image/webp,image/apng,image/png,image/jpeg,image/gif,image/svg+xml,image/*,*/*;q=0.8",
        );
    if let Some(r) = referer {
        if !r.is_empty() {
            req = req.set("Referer", r);
        }
    }

    let resp = req.call().map_err(|e| format!("HTTP error: {}", e))?;
    let content_type = resp.header("Content-Type").unwrap_or("").to_string();

    let mut bytes = Vec::with_capacity(32 * 1024);
    resp.into_reader()
        .take(25_000_000)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Stream read error: {}", e))?;

    let hint = if !content_type.is_empty() {
        format!("{} {}", content_type, url)
    } else {
        url.to_string()
    };

    decode_and_recode_bytes_to_temp_with_mode(&bytes, &hint, &dest_png, full_res)
}

fn prune_old_temp_files() {
    let _ = prune_media_cache_keep_frequent(DEFAULT_MAX_CACHE_FILES, DEFAULT_MAX_CACHE_BYTES);
}

// ============================================================================
// BUILT-IN LIGHTWEIGHT SVG -> RGBA SOFTWARE RASTERIZER (2x SUPERSAMPLED)
// ============================================================================

pub fn rasterize_svg_to_rgba(svg_str: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let lower = svg_str.to_ascii_lowercase();
    let Some(svg_pos) = lower.find("<svg") else {
        return Err("Missing <svg> root element".into());
    };
    let svg_slice = &svg_str[svg_pos..];
    let root_tag_end = svg_slice.find('>').unwrap_or(svg_slice.len());
    let root_attrs = parse_xml_attrs(&svg_slice[..root_tag_end]);

    let (vb_x, vb_y, vb_w, vb_h) = parse_viewbox_attr(get_xml_attr(&root_attrs, "viewbox"))
        .unwrap_or_else(|| {
            let w = get_xml_attr(&root_attrs, "width")
                .and_then(parse_svg_num)
                .unwrap_or(64.0_f32)
                .max(1.0_f32);
            let h = get_xml_attr(&root_attrs, "height")
                .and_then(parse_svg_num)
                .unwrap_or(64.0_f32)
                .max(1.0_f32);
            (0.0_f32, 0.0_f32, w, h)
        });

    if vb_w <= 0.01_f32 || vb_h <= 0.01_f32 {
        return Err("Zero-area SVG viewBox".into());
    }

    let req_w = get_xml_attr(&root_attrs, "width")
        .filter(|s| !s.trim().ends_with('%'))
        .and_then(parse_svg_num)
        .unwrap_or(vb_w);
    let req_h = get_xml_attr(&root_attrs, "height")
        .filter(|s| !s.trim().ends_with('%'))
        .and_then(parse_svg_num)
        .unwrap_or(vb_h);

    let aspect = (vb_w / vb_h).clamp(0.1_f32, 12.0_f32);
    let mut out_w = req_w.round().clamp(24.0_f32, 512.0_f32);
    let mut out_h = req_h.round().clamp(24.0_f32, 512.0_f32);
    if (out_w / out_h - aspect).abs() > 0.15_f32 {
        out_h = (out_w / aspect).round().clamp(16.0_f32, 512.0_f32);
        out_w = (out_h * aspect).round().clamp(16.0_f32, 512.0_f32);
    }
    let final_w = out_w as usize;
    let final_h = out_h as usize;

    // Render at 2x supersampled resolution and box-filter downsample for crisp anti-aliased edges
    let ss_w = final_w * 2;
    let ss_h = final_h * 2;
    let mut canvas = vec![0u8; ss_w * ss_h * 4];

    let default_fill = resolve_svg_paint(
        get_xml_attr(&root_attrs, "fill"),
        get_xml_attr(&root_attrs, "style"),
        "fill",
        Some(Color32::from_rgb(55, 65, 81)),
    );
    let default_stroke = resolve_svg_paint(
        get_xml_attr(&root_attrs, "stroke"),
        get_xml_attr(&root_attrs, "style"),
        "stroke",
        None,
    );
    let default_sw = get_xml_attr(&root_attrs, "stroke-width")
        .and_then(parse_svg_num)
        .unwrap_or(1.5_f32);

    let sx = (ss_w as f32) / vb_w;
    let sy = (ss_h as f32) / vb_h;
    let scale_avg = (sx + sy) * 0.5_f32;
    let map_pt = |x: f32, y: f32| -> (f32, f32) { ((x - vb_x) * sx, (y - vb_y) * sy) };

    let mut drew_any = false;
    let mut cur_group_fill = default_fill;
    let mut cur_group_stroke = default_stroke;
    let mut cur_group_sw = default_sw;

    // Scan XML tags inside `<svg>`
    let mut scan_pos = root_tag_end.saturating_add(1).min(svg_slice.len());
    while let Some(lt_rel) = svg_slice[scan_pos..].find('<') {
        let tag_start = scan_pos + lt_rel;
        let rest = &svg_slice[tag_start..];
        if rest.starts_with("<!--") {
            if let Some(end_c) = rest.find("-->") {
                scan_pos = tag_start + end_c + 3;
                continue;
            } else {
                break;
            }
        }
        let Some(gt_rel) = rest.find('>') else {
            break;
        };
        let tag_raw = &rest[1..gt_rel];
        scan_pos = tag_start + gt_rel + 1;

        let trimmed_tag = tag_raw.trim();
        if trimmed_tag.starts_with('/') {
            if trimmed_tag[1..].trim().eq_ignore_ascii_case("g") {
                cur_group_fill = default_fill;
                cur_group_stroke = default_stroke;
                cur_group_sw = default_sw;
            }
            continue;
        }
        // Skip `<defs>`, `<clipPath>`, `<mask>`, `<style>`, `<linearGradient>` internals
        let tag_name: String = trimmed_tag
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':')
            .collect::<String>()
            .to_ascii_lowercase();
        if matches!(tag_name.as_str(), "defs" | "style" | "clippath" | "mask" | "symbol")
            && !trimmed_tag.ends_with('/')
        {
            let close_needle = format!("</{}", tag_name);
            if let Some(close_rel) = svg_slice[scan_pos..].to_ascii_lowercase().find(&close_needle)
            {
                scan_pos += close_rel;
            }
            continue;
        }

        let attrs = parse_xml_attrs(trimmed_tag);
        let style_attr = get_xml_attr(&attrs, "style");

        if tag_name == "g" {
            if get_xml_attr(&attrs, "fill").is_some() || style_has_prop(style_attr, "fill") {
                cur_group_fill = resolve_svg_paint(
                    get_xml_attr(&attrs, "fill"),
                    style_attr,
                    "fill",
                    cur_group_fill,
                );
            }
            if get_xml_attr(&attrs, "stroke").is_some() || style_has_prop(style_attr, "stroke") {
                cur_group_stroke = resolve_svg_paint(
                    get_xml_attr(&attrs, "stroke"),
                    style_attr,
                    "stroke",
                    cur_group_stroke,
                );
            }
            if let Some(sw) = get_xml_attr(&attrs, "stroke-width").and_then(parse_svg_num) {
                cur_group_sw = sw;
            }
            continue;
        }

        let fill = resolve_svg_paint(
            get_xml_attr(&attrs, "fill"),
            style_attr,
            "fill",
            cur_group_fill,
        );
        let stroke = resolve_svg_paint(
            get_xml_attr(&attrs, "stroke"),
            style_attr,
            "stroke",
            cur_group_stroke,
        );
        let stroke_w = get_xml_attr(&attrs, "stroke-width")
            .and_then(parse_svg_num)
            .unwrap_or(cur_group_sw)
            * scale_avg;

        match tag_name.as_str() {
            "rect" => {
                let x = get_xml_attr(&attrs, "x").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let y = get_xml_attr(&attrs, "y").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let w = get_xml_attr(&attrs, "width")
                    .and_then(parse_svg_num)
                    .unwrap_or(0.0_f32);
                let h = get_xml_attr(&attrs, "height")
                    .and_then(parse_svg_num)
                    .unwrap_or(0.0_f32);
                if w > 0.0_f32 && h > 0.0_f32 {
                    let p0 = map_pt(x, y);
                    let p1 = map_pt(x + w, y);
                    let p2 = map_pt(x + w, y + h);
                    let p3 = map_pt(x, y + h);
                    let poly = vec![vec![p0, p1, p2, p3]];
                    if let Some(fc) = fill {
                        fill_subpaths(&mut canvas, ss_w, ss_h, &poly, fc);
                        drew_any = true;
                    }
                    if let Some(sc) = stroke {
                        stroke_subpaths(&mut canvas, ss_w, ss_h, &poly, true, sc, stroke_w);
                        drew_any = true;
                    }
                }
            }
            "circle" | "ellipse" => {
                let cx = get_xml_attr(&attrs, "cx").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let cy = get_xml_attr(&attrs, "cy").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let (rx, ry) = if tag_name == "circle" {
                    let r = get_xml_attr(&attrs, "r").and_then(parse_svg_num).unwrap_or(0.0_f32);
                    (r, r)
                } else {
                    (
                        get_xml_attr(&attrs, "rx").and_then(parse_svg_num).unwrap_or(0.0_f32),
                        get_xml_attr(&attrs, "ry").and_then(parse_svg_num).unwrap_or(0.0_f32),
                    )
                };
                if rx > 0.0_f32 && ry > 0.0_f32 {
                    let steps = 40usize;
                    let mut ring = Vec::with_capacity(steps);
                    for k in 0..steps {
                        let ang = (k as f32 / steps as f32) * std::f32::consts::TAU;
                        ring.push(map_pt(cx + rx * ang.cos(), cy + ry * ang.sin()));
                    }
                    let poly = vec![ring];
                    if let Some(fc) = fill {
                        fill_subpaths(&mut canvas, ss_w, ss_h, &poly, fc);
                        drew_any = true;
                    }
                    if let Some(sc) = stroke {
                        stroke_subpaths(&mut canvas, ss_w, ss_h, &poly, true, sc, stroke_w);
                        drew_any = true;
                    }
                }
            }
            "line" => {
                let x1 = get_xml_attr(&attrs, "x1").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let y1 = get_xml_attr(&attrs, "y1").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let x2 = get_xml_attr(&attrs, "x2").and_then(parse_svg_num).unwrap_or(0.0_f32);
                let y2 = get_xml_attr(&attrs, "y2").and_then(parse_svg_num).unwrap_or(0.0_f32);
                if let Some(sc) = stroke.or(fill) {
                    let poly = vec![vec![map_pt(x1, y1), map_pt(x2, y2)]];
                    stroke_subpaths(
                        &mut canvas,
                        ss_w,
                        ss_h,
                        &poly,
                        false,
                        sc,
                        stroke_w.max(1.5_f32),
                    );
                    drew_any = true;
                }
            }
            "polygon" | "polyline" => {
                if let Some(pts_str) = get_xml_attr(&attrs, "points") {
                    let nums = parse_svg_number_list(pts_str);
                    let mut pts = Vec::with_capacity(nums.len() / 2);
                    for pair in nums.chunks_exact(2) {
                        pts.push(map_pt(pair[0], pair[1]));
                    }
                    if pts.len() >= 2 {
                        let closed = tag_name == "polygon";
                        let poly = vec![pts];
                        if closed {
                            if let Some(fc) = fill {
                                fill_subpaths(&mut canvas, ss_w, ss_h, &poly, fc);
                                drew_any = true;
                            }
                        }
                        if let Some(sc) = stroke {
                            stroke_subpaths(&mut canvas, ss_w, ss_h, &poly, closed, sc, stroke_w);
                            drew_any = true;
                        }
                    }
                }
            }
            "path" => {
                if let Some(d_str) = get_xml_attr(&attrs, "d") {
                    let subpaths = parse_svg_path_subpaths(d_str, &map_pt);
                    if !subpaths.is_empty() {
                        if let Some(fc) = fill {
                            let polys: Vec<Vec<(f32, f32)>> =
                                subpaths.iter().map(|(pts, _)| pts.clone()).collect();
                            fill_subpaths(&mut canvas, ss_w, ss_h, &polys, fc);
                            drew_any = true;
                        }
                        if let Some(sc) = stroke {
                            for (pts, closed) in &subpaths {
                                stroke_subpaths(
                                    &mut canvas,
                                    ss_w,
                                    ss_h,
                                    std::slice::from_ref(pts),
                                    *closed,
                                    sc,
                                    stroke_w,
                                );
                            }
                            drew_any = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if !drew_any {
        return Err("SVG contained no drawable shapes".to_string());
    }

    // 2x2 box-filter downsample from `(ss_w, ss_h)` -> `(final_w, final_h)`
    let mut out_rgba = vec![0u8; final_w * final_h * 4];
    for y in 0..final_h {
        for x in 0..final_w {
            let mut r_sum = 0u32;
            let mut g_sum = 0u32;
            let mut b_sum = 0u32;
            let mut a_sum = 0u32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let idx = ((y * 2 + dy) * ss_w + (x * 2 + dx)) * 4;
                    let a = canvas[idx + 3] as u32;
                    r_sum += (canvas[idx] as u32) * a;
                    g_sum += (canvas[idx + 1] as u32) * a;
                    b_sum += (canvas[idx + 2] as u32) * a;
                    a_sum += a;
                }
            }
            let out_idx = (y * final_w + x) * 4;
            if a_sum > 0 {
                out_rgba[out_idx] = (r_sum / a_sum).min(255) as u8;
                out_rgba[out_idx + 1] = (g_sum / a_sum).min(255) as u8;
                out_rgba[out_idx + 2] = (b_sum / a_sum).min(255) as u8;
                out_rgba[out_idx + 3] = (a_sum / 4).min(255) as u8;
            }
        }
    }

    Ok((final_w, final_h, out_rgba))
}

fn parse_xml_attrs(tag_body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = tag_body.as_bytes();
    let mut pos = 0usize;
    // Skip tag name
    while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    while pos < bytes.len() {
        while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b'/') {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let k_start = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != b'='
            && bytes[pos] != b'/'
        {
            pos += 1;
        }
        if pos == k_start {
            pos += 1;
            continue;
        }
        let key = tag_body[k_start..pos].to_ascii_lowercase();
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let val = if pos < bytes.len() && bytes[pos] == b'=' {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < bytes.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
                let q = bytes[pos] as char;
                pos += 1;
                let v_start = pos;
                if let Some(end_q) = tag_body[pos..].find(q) {
                    pos += end_q + 1;
                    tag_body[v_start..v_start + end_q].to_string()
                } else {
                    let v = tag_body[v_start..].to_string();
                    pos = bytes.len();
                    v
                }
            } else {
                let v_start = pos;
                while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'/' {
                    pos += 1;
                }
                tag_body[v_start..pos].to_string()
            }
        } else {
            String::new()
        };
        out.push((key, val));
    }
    out
}

fn get_xml_attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn style_has_prop(style_opt: Option<&str>, prop: &str) -> bool {
    let Some(s) = style_opt else {
        return false;
    };
    s.split(';').any(|d| {
        d.split_once(':')
            .map(|(k, _)| k.trim().eq_ignore_ascii_case(prop))
            .unwrap_or(false)
    })
}

fn resolve_svg_paint(
    attr_val: Option<&str>,
    style_val: Option<&str>,
    prop: &str,
    inherited: Option<Color32>,
) -> Option<Color32> {
    let from_style = style_val.and_then(|st| {
        st.split(';').find_map(|decl| {
            let (k, v) = decl.split_once(':')?;
            if k.trim().eq_ignore_ascii_case(prop) {
                Some(v.trim())
            } else {
                None
            }
        })
    });
    let raw = from_style.or(attr_val)?;
    let rl = raw.trim().to_ascii_lowercase();
    if rl == "none" || rl == "transparent" {
        return None;
    }
    if rl == "currentcolor" || rl.starts_with("url(") {
        return inherited.or(Some(Color32::from_rgb(55, 65, 81)));
    }
    parse_css_color(raw).or(inherited)
}

fn parse_svg_num(raw: &str) -> Option<f32> {
    let s = raw
        .trim()
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim();
    s.parse::<f32>().ok()
}

fn parse_viewbox_attr(vb: Option<&str>) -> Option<(f32, f32, f32, f32)> {
    let nums = parse_svg_number_list(vb?);
    if nums.len() >= 4 {
        Some((nums[0], nums[1], nums[2], nums[3]))
    } else {
        None
    }
}

fn parse_svg_number_list(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len()
            && !(bytes[i].is_ascii_digit()
                || bytes[i] == b'-'
                || bytes[i] == b'+'
                || bytes[i] == b'.')
        {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        if bytes[i] == b'-' || bytes[i] == b'+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            if bytes[i].is_ascii_digit() {
                i += 1;
            } else if bytes[i] == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else if (bytes[i] == b'e' || bytes[i] == b'E') && i > start {
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
            } else {
                break;
            }
        }
        if let Ok(v) = s[start..i].parse::<f32>() {
            out.push(v);
        } else {
            i = (start + 1).min(bytes.len());
        }
    }
    out
}

fn sample_svg_elliptical_arc<F>(
    x1: f32,
    y1: f32,
    mut rx: f32,
    mut ry: f32,
    x_axis_rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
    x2: f32,
    y2: f32,
    map_pt: &F,
    out: &mut Vec<(f32, f32)>,
) where
    F: Fn(f32, f32) -> (f32, f32),
{
    if (x1 - x2).abs() < 1e-5_f32 && (y1 - y2).abs() < 1e-5_f32 {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx < 1e-5_f32 || ry < 1e-5_f32 {
        out.push(map_pt(x2, y2));
        return;
    }

    let phi = x_axis_rotation_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();

    // W3C SVG F.6.5.1: Compute (x1', y1')
    let dx2 = (x1 - x2) * 0.5_f32;
    let dy2 = (y1 - y2) * 0.5_f32;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    // F.6.6.2: Ensure radii are large enough
    let mut rx_sq = rx * rx;
    let mut ry_sq = ry * ry;
    let x1p_sq = x1p * x1p;
    let y1p_sq = y1p * y1p;
    let lambda = x1p_sq / rx_sq + y1p_sq / ry_sq;
    if lambda > 1.0_f32 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
        rx_sq = rx * rx;
        ry_sq = ry * ry;
    }

    // F.6.5.2: Compute (cx', cy')
    let num = (rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq).max(0.0_f32);
    let den = (rx_sq * y1p_sq + ry_sq * x1p_sq).max(1e-9_f32);
    let mut coef = (num / den).sqrt();
    if large_arc == sweep {
        coef = -coef;
    }
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    // F.6.5.3: Compute (cx, cy) from (cx', cy')
    let center_x = cos_phi * cxp - sin_phi * cyp + (x1 + x2) * 0.5_f32;
    let center_y = sin_phi * cxp + cos_phi * cyp + (y1 + y2) * 0.5_f32;

    let vec_angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9_f32);
        let ang = (dot / len).clamp(-1.0_f32, 1.0_f32).acos();
        if ux * vy - uy * vx < 0.0_f32 {
            -ang
        } else {
            ang
        }
    };

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;

    let theta1 = vec_angle(1.0_f32, 0.0_f32, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    let tau = std::f32::consts::TAU;
    if !sweep && dtheta > 0.0_f32 {
        dtheta -= tau;
    } else if sweep && dtheta < 0.0_f32 {
        dtheta += tau;
    }

    let steps = ((dtheta.abs() / (std::f32::consts::PI * 0.125_f32)).ceil() as usize).clamp(8, 24);
    for step in 1..=steps {
        let t = step as f32 / (steps as f32);
        let ang = theta1 + dtheta * t;
        let (sa, ca) = ang.sin_cos();
        let px = center_x + cos_phi * rx * ca - sin_phi * ry * sa;
        let py = center_y + sin_phi * rx * ca + cos_phi * ry * sa;
        out.push(map_pt(px, py));
    }
}

fn parse_svg_path_subpaths<F>(d: &str, map_pt: &F) -> Vec<(Vec<(f32, f32)>, bool)>
where
    F: Fn(f32, f32) -> (f32, f32),
{
    let mut subpaths: Vec<(Vec<(f32, f32)>, bool)> = Vec::new();
    let mut cur_pts: Vec<(f32, f32)> = Vec::new();
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut start_x = 0.0_f32;
    let mut start_y = 0.0_f32;
    let mut prev_ctrl: Option<(f32, f32)> = None;

    let bytes = d.as_bytes();
    let mut pos = 0usize;
    let skip_sep = |p: &mut usize| {
        while *p < bytes.len() && (bytes[*p].is_ascii_whitespace() || bytes[*p] == b',') {
            *p += 1;
        }
    };
    let next_num = |p: &mut usize| -> Option<f32> {
        skip_sep(p);
        if *p >= bytes.len() {
            return None;
        }
        let b = bytes[*p];
        if !(b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.') {
            return None;
        }
        let start = *p;
        if b == b'-' || b == b'+' {
            *p += 1;
        }
        let mut seen_dot = false;
        let mut seen_digit = false;
        while *p < bytes.len() {
            let ch = bytes[*p];
            if ch.is_ascii_digit() {
                seen_digit = true;
                *p += 1;
            } else if ch == b'.' && !seen_dot {
                seen_dot = true;
                *p += 1;
            } else if (ch == b'e' || ch == b'E') && seen_digit {
                *p += 1;
                if *p < bytes.len() && (bytes[*p] == b'+' || bytes[*p] == b'-') {
                    *p += 1;
                }
            } else {
                break;
            }
        }
        if !seen_digit {
            *p = start;
            return None;
        }
        d[start..*p].parse::<f32>().ok()
    };
    // SVG arc flags (`large-arc-flag`, `sweep-flag`) are single `'0'`/`'1'` chars that may be packed tightly (`01-21`)!
    let next_flag = |p: &mut usize| -> Option<bool> {
        skip_sep(p);
        match bytes.get(*p).copied() {
            Some(b'0') => {
                *p += 1;
                Some(false)
            }
            Some(b'1') => {
                *p += 1;
                Some(true)
            }
            _ => None,
        }
    };

    let mut cmd = 'M';
    while pos < bytes.len() {
        skip_sep(&mut pos);
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos].is_ascii_alphabetic() {
            cmd = bytes[pos] as char;
            pos += 1;
        }
        let before_cmd = pos;
        match cmd {
            'M' | 'm' => {
                let Some(nx) = next_num(&mut pos) else { break };
                let Some(ny) = next_num(&mut pos) else { break };
                if !cur_pts.is_empty() {
                    subpaths.push((std::mem::take(&mut cur_pts), false));
                }
                if cmd == 'm' {
                    cx += nx;
                    cy += ny;
                } else {
                    cx = nx;
                    cy = ny;
                }
                start_x = cx;
                start_y = cy;
                cur_pts.push(map_pt(cx, cy));
                prev_ctrl = None;
                cmd = if cmd == 'm' { 'l' } else { 'L' };
            }
            'L' | 'l' => {
                let Some(nx) = next_num(&mut pos) else { break };
                let Some(ny) = next_num(&mut pos) else { break };
                if cmd == 'l' {
                    cx += nx;
                    cy += ny;
                } else {
                    cx = nx;
                    cy = ny;
                }
                cur_pts.push(map_pt(cx, cy));
                prev_ctrl = None;
            }
            'H' | 'h' => {
                let Some(nx) = next_num(&mut pos) else { break };
                cx = if cmd == 'h' { cx + nx } else { nx };
                cur_pts.push(map_pt(cx, cy));
                prev_ctrl = None;
            }
            'V' | 'v' => {
                let Some(ny) = next_num(&mut pos) else { break };
                cy = if cmd == 'v' { cy + ny } else { ny };
                cur_pts.push(map_pt(cx, cy));
                prev_ctrl = None;
            }
            'C' | 'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                ) else {
                    break;
                };
                let (c1x, c1y, c2x, c2y, ex, ey) = if cmd == 'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                for step in 1..=12 {
                    let t = step as f32 / 12.0_f32;
                    let mt = 1.0_f32 - t;
                    let px = mt * mt * mt * cx
                        + 3.0_f32 * mt * mt * t * c1x
                        + 3.0_f32 * mt * t * t * c2x
                        + t * t * t * ex;
                    let py = mt * mt * mt * cy
                        + 3.0_f32 * mt * mt * t * c1y
                        + 3.0_f32 * mt * t * t * c2y
                        + t * t * t * ey;
                    cur_pts.push(map_pt(px, py));
                }
                prev_ctrl = Some((c2x, c2y));
                cx = ex;
                cy = ey;
            }
            'S' | 's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                ) else {
                    break;
                };
                let (c1x, c1y) = match prev_ctrl {
                    Some((px, py)) => (2.0_f32 * cx - px, 2.0_f32 * cy - py),
                    None => (cx, cy),
                };
                let (c2x, c2y, ex, ey) = if cmd == 's' {
                    (cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x2, y2, x, y)
                };
                for step in 1..=12 {
                    let t = step as f32 / 12.0_f32;
                    let mt = 1.0_f32 - t;
                    let px = mt * mt * mt * cx
                        + 3.0_f32 * mt * mt * t * c1x
                        + 3.0_f32 * mt * t * t * c2x
                        + t * t * t * ex;
                    let py = mt * mt * mt * cy
                        + 3.0_f32 * mt * mt * t * c1y
                        + 3.0_f32 * mt * t * t * c2y
                        + t * t * t * ey;
                    cur_pts.push(map_pt(px, py));
                }
                prev_ctrl = Some((c2x, c2y));
                cx = ex;
                cy = ey;
            }
            'Q' | 'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                ) else {
                    break;
                };
                let (c1x, c1y, ex, ey) = if cmd == 'q' {
                    (cx + x1, cy + y1, cx + x, cy + y)
                } else {
                    (x1, y1, x, y)
                };
                for step in 1..=10 {
                    let t = step as f32 / 10.0_f32;
                    let mt = 1.0_f32 - t;
                    let px = mt * mt * cx + 2.0_f32 * mt * t * c1x + t * t * ex;
                    let py = mt * mt * cy + 2.0_f32 * mt * t * c1y + t * t * ey;
                    cur_pts.push(map_pt(px, py));
                }
                prev_ctrl = Some((c1x, c1y));
                cx = ex;
                cy = ey;
            }
            'T' | 't' => {
                let (Some(x), Some(y)) = (next_num(&mut pos), next_num(&mut pos)) else {
                    break;
                };
                let (c1x, c1y) = match prev_ctrl {
                    Some((px, py)) => (2.0_f32 * cx - px, 2.0_f32 * cy - py),
                    None => (cx, cy),
                };
                let (ex, ey) = if cmd == 't' { (cx + x, cy + y) } else { (x, y) };
                for step in 1..=10 {
                    let t = step as f32 / 10.0_f32;
                    let mt = 1.0_f32 - t;
                    let px = mt * mt * cx + 2.0_f32 * mt * t * c1x + t * t * ex;
                    let py = mt * mt * cy + 2.0_f32 * mt * t * c1y + t * t * ey;
                    cur_pts.push(map_pt(px, py));
                }
                prev_ctrl = Some((c1x, c1y));
                cx = ex;
                cy = ey;
            }
            'A' | 'a' => {
                let (
                    Some(rx),
                    Some(ry),
                    Some(rot),
                    Some(large),
                    Some(sweep),
                    Some(x),
                    Some(y),
                ) = (
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                    next_flag(&mut pos),
                    next_flag(&mut pos),
                    next_num(&mut pos),
                    next_num(&mut pos),
                )
                else {
                    break;
                };
                let (ex, ey) = if cmd == 'a' { (cx + x, cy + y) } else { (x, y) };
                sample_svg_elliptical_arc(
                    cx, cy, rx, ry, rot, large, sweep, ex, ey, map_pt, &mut cur_pts,
                );
                cx = ex;
                cy = ey;
                prev_ctrl = None;
            }
            'Z' | 'z' => {
                cx = start_x;
                cy = start_y;
                if !cur_pts.is_empty() {
                    subpaths.push((std::mem::take(&mut cur_pts), true));
                }
                prev_ctrl = None;
                skip_sep(&mut pos);
                if pos < bytes.len() && !bytes[pos].is_ascii_alphabetic() {
                    cmd = 'M';
                }
            }
            _ => {
                pos += 1;
            }
        }
        if pos == before_cmd && !matches!(cmd, 'Z' | 'z') {
            pos += 1;
        }
    }

    if !cur_pts.is_empty() {
        subpaths.push((cur_pts, false));
    }
    subpaths
}

fn blend_pixel(canvas: &mut [u8], w: usize, h: usize, x: usize, y: usize, col: Color32) {
    if x >= w || y >= h || col.a() == 0 {
        return;
    }
    let idx = (y * w + x) * 4;
    let sa = col.a() as u32;
    if sa == 255 || canvas[idx + 3] == 0 {
        canvas[idx] = col.r();
        canvas[idx + 1] = col.g();
        canvas[idx + 2] = col.b();
        canvas[idx + 3] = col.a();
        return;
    }
    let da = canvas[idx + 3] as u32;
    let inv_sa = 255 - sa;
    let out_a = sa + (da * inv_sa) / 255;
    if out_a > 0 {
        canvas[idx] = (((col.r() as u32) * sa + (canvas[idx] as u32) * da * inv_sa / 255) / out_a)
            .min(255) as u8;
        canvas[idx + 1] =
            (((col.g() as u32) * sa + (canvas[idx + 1] as u32) * da * inv_sa / 255) / out_a)
                .min(255) as u8;
        canvas[idx + 2] =
            (((col.b() as u32) * sa + (canvas[idx + 2] as u32) * da * inv_sa / 255) / out_a)
                .min(255) as u8;
        canvas[idx + 3] = out_a.min(255) as u8;
    }
}

fn fill_subpaths(
    canvas: &mut [u8],
    w: usize,
    h: usize,
    subpaths: &[Vec<(f32, f32)>],
    color: Color32,
) {
    let mut min_y = h as f32;
    let mut max_y = 0.0_f32;
    for sp in subpaths {
        for &(_, y) in sp {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    let y0 = min_y.floor().max(0.0_f32) as usize;
    let y1 = max_y.ceil().min(h as f32 - 1.0_f32).max(0.0_f32) as usize;
    if y0 > y1 {
        return;
    }

    let mut intersections = Vec::with_capacity(16);
    for y in y0..=y1 {
        let scan_y = y as f32 + 0.5_f32;
        intersections.clear();
        for sp in subpaths {
            if sp.len() < 3 {
                continue;
            }
            for i in 0..sp.len() {
                let (x1, y1p) = sp[i];
                let (x2, y2p) = sp[(i + 1) % sp.len()];
                if (y1p <= scan_y && y2p > scan_y) || (y2p <= scan_y && y1p > scan_y) {
                    let t = (scan_y - y1p) / (y2p - y1p);
                    intersections.push(x1 + t * (x2 - x1));
                }
            }
        }
        intersections.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in intersections.chunks_exact(2) {
            let x_start = pair[0].round().max(0.0_f32) as usize;
            let x_end = pair[1].round().min(w as f32).max(0.0_f32) as usize;
            for x in x_start..x_end.min(w) {
                blend_pixel(canvas, w, h, x, y, color);
            }
        }
    }
}

fn stroke_subpaths(
    canvas: &mut [u8],
    w: usize,
    h: usize,
    subpaths: &[Vec<(f32, f32)>],
    closed: bool,
    color: Color32,
    stroke_w: f32,
) {
    let half_r = (stroke_w * 0.5_f32).clamp(0.75_f32, 16.0_f32);
    for sp in subpaths {
        if sp.len() < 2 {
            continue;
        }
        let seg_count = if closed { sp.len() } else { sp.len() - 1 };
        for i in 0..seg_count {
            let p0 = sp[i];
            let p1 = sp[(i + 1) % sp.len()];
            draw_thick_segment(canvas, w, h, p0, p1, half_r, color);
        }
    }
}

fn draw_thick_segment(
    canvas: &mut [u8],
    w: usize,
    h: usize,
    p0: (f32, f32),
    p1: (f32, f32),
    radius: f32,
    color: Color32,
) {
    let min_x = p0.0.min(p1.0) - radius - 1.0_f32;
    let max_x = p0.0.max(p1.0) + radius + 1.0_f32;
    let min_y = p0.1.min(p1.1) - radius - 1.0_f32;
    let max_y = p0.1.max(p1.1) + radius + 1.0_f32;

    let x0 = min_x.floor().max(0.0_f32) as usize;
    let x1 = max_x.ceil().min(w as f32 - 1.0_f32).max(0.0_f32) as usize;
    let y0 = min_y.floor().max(0.0_f32) as usize;
    let y1 = max_y.ceil().min(h as f32 - 1.0_f32).max(0.0_f32) as usize;

    let dx = p1.0 - p0.0;
    let dy = p1.1 - p0.1;
    let len_sq = dx * dx + dy * dy;
    let r_sq = radius * radius;

    for y in y0..=y1 {
        let py = y as f32 + 0.5_f32;
        for x in x0..=x1 {
            let px = x as f32 + 0.5_f32;
            let t = if len_sq > 1e-5_f32 {
                (((px - p0.0) * dx + (py - p0.1) * dy) / len_sq).clamp(0.0_f32, 1.0_f32)
            } else {
                0.0_f32
            };
            let cx = p0.0 + t * dx;
            let cy = p0.1 + t * dy;
            let dist_sq = (px - cx) * (px - cx) + (py - cy) * (py - cy);
            if dist_sq <= r_sq {
                blend_pixel(canvas, w, h, x, y, color);
            }
        }
    }
}
