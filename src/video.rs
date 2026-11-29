use crate::image_cache::{fnv1a_128, temp_media_cache_dir};
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use rodio::{Decoder, OutputStreamHandle, Sink};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Debug)]
struct DecodedVideoAssets {
    frames: Vec<PathBuf>,
    audio_wav: Option<PathBuf>,
    fps: f32,
    duration_secs: f32,
    width: u32,
    height: u32,
}

enum VideoLoadState {
    Preparing(Arc<Mutex<Option<Result<DecodedVideoAssets, String>>>>),
    Ready(DecodedVideoAssets),
    Failed(String),
}

pub struct VideoInstance {
    state: VideoLoadState,
    pub playing: bool,
    pub looping: bool,
    pub muted: bool,
    pub volume: f32,
    pub elapsed_secs: f32,
    last_tick: Option<Instant>,
    uploaded_frame_idx: Option<usize>,
    texture: Option<TextureHandle>,
    audio_sink: Option<Sink>,
    audio_started_for_cycle: bool,
}

pub struct VideoRenderConfig<'a> {
    pub id_key: &'a str,
    pub title: Option<&'a str>,
    pub caption: Option<&'a str>,
    pub local_path: Option<&'a Path>,
    pub poster_tex: Option<TextureHandle>,
    pub autoplay: bool,
    pub looping: bool,
    pub muted_default: bool,
    pub show_controls: bool,
    pub requested_height: Option<f32>,
    pub min_card_height: Option<f32>,
    pub accent: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
}

#[derive(Default)]
pub struct VideoPlayerManager {
    instances: HashMap<String, VideoInstance>,
}

fn find_binary(name: &str) -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(format!("/opt/homebrew/bin/{}", name)),
        PathBuf::from(format!("/usr/local/bin/{}", name)),
        PathBuf::from(format!("/usr/bin/{}", name)),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if Command::new(name).arg("-version").output().is_ok() {
        return Some(PathBuf::from(name));
    }
    None
}

fn probe_fps_and_duration(video_path: &Path) -> (f32, f32, u32, u32) {
    let Some(ffprobe) = find_binary("ffprobe") else {
        return (24.0, 0.0, 1280, 720);
    };
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate,duration",
            "-of",
            "default=noprint_wrappers=1:nokey=0",
        ])
        .arg(video_path)
        .output();

    let mut fps = 24.0_f32;
    let mut dur = 0.0_f32;
    let mut w = 1280_u32;
    let mut h = 720_u32;

    if let Ok(output) = out {
        let txt = String::from_utf8_lossy(&output.stdout);
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "width" => {
                        if let Ok(val) = v.trim().parse::<u32>() {
                            if val > 0 {
                                w = val;
                            }
                        }
                    }
                    "height" => {
                        if let Ok(val) = v.trim().parse::<u32>() {
                            if val > 0 {
                                h = val;
                            }
                        }
                    }
                    "duration" => {
                        if let Ok(val) = v.trim().parse::<f32>() {
                            if val > 0.0 {
                                dur = val;
                            }
                        }
                    }
                    "r_frame_rate" => {
                        if let Some((num_s, den_s)) = v.trim().split_once('/') {
                            if let (Ok(num), Ok(den)) =
                                (num_s.parse::<f32>(), den_s.parse::<f32>())
                            {
                                if den > 0.0 && num / den > 1.0 && num / den <= 120.0 {
                                    fps = num / den;
                                }
                            }
                        } else if let Ok(val) = v.trim().parse::<f32>() {
                            if val > 1.0 && val <= 120.0 {
                                fps = val;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (fps, dur, w, h)
}

fn collect_sorted_frames(cache_dir: &Path) -> Vec<PathBuf> {
    let mut frames: Vec<PathBuf> = std::fs::read_dir(cache_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|ent| ent.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.starts_with("frame_") && s.ends_with(".jpg"))
                .unwrap_or(false)
        })
        .collect();
    frames.sort();
    frames
}

fn prepare_video_assets_blocking(video_path: &Path) -> Result<DecodedVideoAssets, String> {
    if !video_path.is_file() {
        return Err(format!("Video file not found: {}", video_path.display()));
    }

    let mtime_secs = std::fs::metadata(video_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_key = format!("{}|{}", video_path.display(), mtime_secs);
    let hash = fnv1a_128(cache_key.as_bytes());
    let cache_dir = temp_media_cache_dir().join(format!("vid_{:032x}", hash));
    let done_marker = cache_dir.join("done.marker");
    let meta_file = cache_dir.join("meta.txt");
    let audio_wav = cache_dir.join("audio.wav");

    if done_marker.is_file() {
        let frames = collect_sorted_frames(&cache_dir);
        if !frames.is_empty() {
            let mut fps = 24.0_f32;
            let mut dur = frames.len() as f32 / 24.0_f32;
            let mut w = 1280_u32;
            let mut h = 720_u32;
            if let Ok(meta_txt) = std::fs::read_to_string(&meta_file) {
                let parts: Vec<&str> = meta_txt.trim().split('|').collect();
                if parts.len() >= 4 {
                    fps = parts[0].parse().unwrap_or(24.0);
                    dur = parts[1].parse().unwrap_or(frames.len() as f32 / fps);
                    w = parts[2].parse().unwrap_or(1280);
                    h = parts[3].parse().unwrap_or(720);
                }
            }
            return Ok(DecodedVideoAssets {
                frames,
                audio_wav: audio_wav.is_file().then_some(audio_wav),
                fps,
                duration_secs: dur,
                width: w,
                height: h,
            });
        }
    }

    let Some(ffmpeg) = find_binary("ffmpeg") else {
        return Err("ffmpeg not found on system PATH or /opt/homebrew/bin".into());
    };

    let _ = std::fs::create_dir_all(&cache_dir);
    let (fps, probed_dur, src_w, src_h) = probe_fps_and_duration(video_path);

    let frame_pattern = cache_dir.join("frame_%05d.jpg");
    let status_frames = Command::new(&ffmpeg)
        .args(["-nostdin", "-y", "-i"])
        .arg(video_path)
        .args(["-vf", "scale='min(1280,iw)':-2", "-q:v", "3"])
        .arg(&frame_pattern)
        .output()
        .map_err(|e| format!("Failed spawning ffmpeg: {}", e))?;

    if !status_frames.status.success() {
        return Err("ffmpeg failed decoding video frames".into());
    }

    // Best-effort audio track extraction (videos without audio tracks still succeed!)
    let _ = Command::new(&ffmpeg)
        .args(["-nostdin", "-y", "-i"])
        .arg(video_path)
        .args(["-vn", "-acodec", "pcm_s16le", "-ar", "44100", "-ac", "2"])
        .arg(&audio_wav)
        .output();

    let frames = collect_sorted_frames(&cache_dir);
    if frames.is_empty() {
        return Err("No video frames extracted".into());
    }

    let computed_dur = if probed_dur > 0.05 {
        probed_dur
    } else {
        frames.len() as f32 / fps.max(1.0)
    };
    let scaled_w = src_w.min(1280);
    let scaled_h = if src_w > 0 {
        ((src_h as f32 * (scaled_w as f32 / src_w as f32)).round() as u32).max(1)
    } else {
        720
    };

    let _ = std::fs::write(
        &meta_file,
        format!("{}|{}|{}|{}", fps, computed_dur, scaled_w, scaled_h),
    );
    let _ = std::fs::write(&done_marker, b"ok");

    Ok(DecodedVideoAssets {
        frames,
        audio_wav: audio_wav.is_file().then_some(audio_wav),
        fps,
        duration_secs: computed_dur,
        width: scaled_w,
        height: scaled_h,
    })
}

fn load_frame_color_image(path: &Path) -> Option<ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        rgba.as_raw(),
    ))
}

fn format_mm_ss(secs: f32) -> String {
    let clamped = secs.max(0.0);
    let mins = (clamped / 60.0).floor() as u32;
    let rem = clamped - (mins as f32 * 60.0);
    format!("{:02}:{:04.1}", mins, rem)
}

impl VideoInstance {
    fn sync_or_restart_audio(
        &mut self,
        audio_wav: Option<&Path>,
        stream_handle: Option<&OutputStreamHandle>,
        force_restart: bool,
    ) {
        if self.muted || !self.playing {
            if let Some(sink) = &self.audio_sink {
                sink.pause();
            }
            return;
        }
        let (Some(wav_path), Some(handle)) = (audio_wav, stream_handle) else {
            return;
        };

        if force_restart || self.audio_sink.is_none() || !self.audio_started_for_cycle {
            if let Some(old) = self.audio_sink.take() {
                old.stop();
            }
            if let Ok(file) = File::open(wav_path) {
                if let Ok(decoder) = Decoder::new(BufReader::new(file)) {
                    if let Ok(sink) = Sink::try_new(handle) {
                        sink.set_volume(self.volume.clamp(0.0, 1.0));
                        sink.append(decoder);
                        sink.play();
                        self.audio_sink = Some(sink);
                        self.audio_started_for_cycle = true;
                    }
                }
            }
        } else if let Some(sink) = &self.audio_sink {
            sink.set_volume(self.volume.clamp(0.0, 1.0));
            if sink.is_paused() {
                sink.play();
            }
        }
    }
}

impl Drop for VideoInstance {
    fn drop(&mut self) {
        if let Some(sink) = self.audio_sink.take() {
            sink.stop();
        }
    }
}

impl VideoPlayerManager {
    pub fn pause_all(&mut self) {
        for inst in self.instances.values_mut() {
            inst.playing = false;
            inst.last_tick = None;
            if let Some(sink) = &inst.audio_sink {
                sink.pause();
            }
        }
    }

    pub fn clear(&mut self) {
        self.instances.clear();
    }

    /// Streams a looping, muted local `.mp4` / `.mov` / `.webm` video directly into a GPU `TextureHandle`
    /// so `<image_map>` can render live 1080p looping video underneath interactive shaped HUD hotspots.
    pub fn get_or_advance_looping_frame(
        &mut self,
        ctx: &egui::Context,
        id_key: &str,
        local_path: &Path,
    ) -> Option<TextureHandle> {
        if !self.instances.contains_key(id_key) {
            let load_state = if local_path.is_file() {
                let p_owned = local_path.to_path_buf();
                let slot: Arc<Mutex<Option<Result<DecodedVideoAssets, String>>>> =
                    Arc::new(Mutex::new(None));
                let slot_bg = Arc::clone(&slot);
                let ctx_bg = ctx.clone();
                std::thread::spawn(move || {
                    let res = prepare_video_assets_blocking(&p_owned);
                    if let Ok(mut guard) = slot_bg.lock() {
                        *guard = Some(res);
                    }
                    ctx_bg.request_repaint();
                });
                VideoLoadState::Preparing(slot)
            } else {
                VideoLoadState::Failed(format!("Video not found at {}", local_path.display()))
            };
            self.instances.insert(
                id_key.to_string(),
                VideoInstance {
                    state: load_state,
                    playing: true,
                    looping: true,
                    muted: true,
                    volume: 0.0,
                    elapsed_secs: 0.0,
                    last_tick: None,
                    uploaded_frame_idx: None,
                    texture: None,
                    audio_sink: None,
                    audio_started_for_cycle: false,
                },
            );
        }

        let inst = self.instances.get_mut(id_key)?;
        let promoted = if let VideoLoadState::Preparing(slot) = &inst.state {
            slot.lock().ok().and_then(|mut g| g.take())
        } else {
            None
        };
        if let Some(outcome) = promoted {
            match outcome {
                Ok(assets) => {
                    inst.state = VideoLoadState::Ready(assets);
                    inst.last_tick = Some(Instant::now());
                }
                Err(err) => {
                    inst.state = VideoLoadState::Failed(err);
                }
            }
        }

        match &inst.state {
            VideoLoadState::Preparing(_) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                None
            }
            VideoLoadState::Failed(_) => None,
            VideoLoadState::Ready(assets) => {
                let total_dur = assets.duration_secs.max(0.1);
                let total_frames = assets.frames.len();
                let video_fps = assets.fps.max(1.0);
                let now = Instant::now();
                if let Some(prev) = inst.last_tick {
                    let dt = now.duration_since(prev).as_secs_f32().min(0.25);
                    inst.elapsed_secs = (inst.elapsed_secs + dt) % total_dur;
                }
                inst.last_tick = Some(now);
                let frame_interval_ms = ((1000.0 / video_fps) as u64).clamp(12, 60);
                ctx.request_repaint_after(std::time::Duration::from_millis(frame_interval_ms));

                let idx = ((inst.elapsed_secs * video_fps).floor() as usize)
                    .min(total_frames.saturating_sub(1));
                if inst.uploaded_frame_idx != Some(idx) {
                    if let Some(frame_path) = assets.frames.get(idx) {
                        if let Some(ci) = load_frame_color_image(frame_path) {
                            match &mut inst.texture {
                                Some(tex) => tex.set(ci, TextureOptions::LINEAR),
                                None => {
                                    inst.texture = Some(ctx.load_texture(
                                        format!("sml_imap_vid_{}", id_key),
                                        ci,
                                        TextureOptions::LINEAR,
                                    ));
                                }
                            }
                            inst.uploaded_frame_idx = Some(idx);
                        }
                    }
                }
                inst.texture.clone()
            }
        }
    }

    pub fn render_video_player(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        cfg: VideoRenderConfig<'_>,
        stream_handle: Option<&OutputStreamHandle>,
    ) -> f32 {
        if !self.instances.contains_key(cfg.id_key) {
            let load_state = match cfg.local_path {
                Some(p) if p.is_file() => {
                    let p_owned = p.to_path_buf();
                    let slot: Arc<Mutex<Option<Result<DecodedVideoAssets, String>>>> =
                        Arc::new(Mutex::new(None));
                    let slot_bg = Arc::clone(&slot);
                    let ctx_bg = ctx.clone();
                    std::thread::spawn(move || {
                        let res = prepare_video_assets_blocking(&p_owned);
                        if let Ok(mut guard) = slot_bg.lock() {
                            *guard = Some(res);
                        }
                        ctx_bg.request_repaint();
                    });
                    VideoLoadState::Preparing(slot)
                }
                Some(p) => VideoLoadState::Failed(format!("Video not found at {}", p.display())),
                None => VideoLoadState::Failed("Provide a local .mp4 path in src".into()),
            };

            self.instances.insert(
                cfg.id_key.to_string(),
                VideoInstance {
                    state: load_state,
                    playing: cfg.autoplay,
                    looping: cfg.looping,
                    muted: cfg.muted_default,
                    volume: 0.78,
                    elapsed_secs: 0.0,
                    last_tick: None,
                    uploaded_frame_idx: None,
                    texture: None,
                    audio_sink: None,
                    audio_started_for_cycle: false,
                },
            );
        }

        let Some(inst) = self.instances.get_mut(cfg.id_key) else {
            return 0.0;
        };

        // Check if background frame preparation completed
        let promoted = if let VideoLoadState::Preparing(slot) = &inst.state {
            slot.lock().ok().and_then(|mut g| g.take())
        } else {
            None
        };
        if let Some(outcome) = promoted {
            match outcome {
                Ok(assets) => {
                    inst.state = VideoLoadState::Ready(assets);
                    inst.last_tick = Some(Instant::now());
                }
                Err(err) => {
                    inst.state = VideoLoadState::Failed(err);
                }
            }
        }

        // Advance playback clock & upload active GPU frame if needed
        let status_badge: String;
        let mut aspect = 16.0_f32 / 9.0_f32;
        let mut total_dur = 0.0_f32;
        let mut total_frames = 0_usize;
        let mut audio_wav_clone: Option<PathBuf> = None;
        let mut force_audio_restart = false;

        match &inst.state {
            VideoLoadState::Preparing(_) => {
                status_badge = "⚡ Preparing GPU Video Stream…".to_string();
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
            VideoLoadState::Failed(err) => {
                status_badge = format!("🎬 Video Stage ({})", err);
            }
            VideoLoadState::Ready(assets) => {
                if assets.width > 0 && assets.height > 0 {
                    aspect = assets.width as f32 / assets.height as f32;
                }
                total_dur = assets.duration_secs.max(0.1);
                total_frames = assets.frames.len();
                let video_fps = assets.fps.max(1.0);
                audio_wav_clone = assets.audio_wav.clone();

                let now = Instant::now();
                if inst.playing {
                    if let Some(prev) = inst.last_tick {
                        let dt = now.duration_since(prev).as_secs_f32().min(0.25);
                        inst.elapsed_secs += dt;
                        if inst.elapsed_secs >= total_dur {
                            if inst.looping {
                                inst.elapsed_secs %= total_dur;
                                force_audio_restart = true;
                            } else {
                                inst.elapsed_secs = total_dur;
                                inst.playing = false;
                            }
                        }
                    }
                    inst.last_tick = Some(now);
                    let frame_interval_ms = ((1000.0 / video_fps) as u64).clamp(12, 60);
                    ctx.request_repaint_after(std::time::Duration::from_millis(frame_interval_ms));
                } else {
                    inst.last_tick = None;
                }

                let idx = ((inst.elapsed_secs * video_fps).floor() as usize)
                    .min(total_frames.saturating_sub(1));
                let active_frame_num = idx + 1;

                if inst.uploaded_frame_idx != Some(idx) {
                    if let Some(frame_path) = assets.frames.get(idx) {
                        if let Some(ci) = load_frame_color_image(frame_path) {
                            match &mut inst.texture {
                                Some(tex) => tex.set(ci, TextureOptions::LINEAR),
                                None => {
                                    inst.texture = Some(ctx.load_texture(
                                        format!("sml_vid_{}", cfg.id_key),
                                        ci,
                                        TextureOptions::LINEAR,
                                    ));
                                }
                            }
                            inst.uploaded_frame_idx = Some(idx);
                        }
                    }
                }

                status_badge = format!(
                    "{} FPS • Frame {:03}/{} • GPU Stream",
                    video_fps.round() as u32,
                    active_frame_num,
                    total_frames
                );
            }
        }

        if total_frames > 0 {
            inst.sync_or_restart_audio(
                audio_wav_clone.as_deref(),
                stream_handle,
                force_audio_restart,
            );
        }

        let mut added_filler = 0.0_f32;
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(8, 12, 22, 235))
            .stroke(Stroke::new(1.2_f32, cfg.border))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                let inner_w = ui.available_width().max(60.0);
                ui.set_max_width(inner_w);

                // Header bar: Title + Live GPU Telemetry Badge
                if cfg.title.is_some() || !status_badge.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(inner_w);
                        if let Some(t) = cfg.title {
                            if !t.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("🎬 {}", t))
                                        .strong()
                                        .size(14.0)
                                        .color(cfg.text_primary),
                                );
                            }
                        }
                        if !status_badge.is_empty() {
                            ui.label(
                                egui::RichText::new(format!("  •  {}", status_badge))
                                    .monospace()
                                    .size(11.5)
                                    .color(cfg.accent),
                            );
                        }
                    });
                    ui.add_space(6.0);
                }

                // Viewport rectangle preserving aspect ratio cleanly within `inner_w`
                let natural_h = (inner_w / aspect.max(0.25)).clamp(120.0, 620.0);
                let target_h = match cfg.requested_height {
                    Some(req_h) => req_h.min(natural_h).max(120.0),
                    None => natural_h,
                };
                let (vp_rect, vp_resp) =
                    ui.allocate_exact_size(Vec2::new(inner_w, target_h), Sense::click());

                let painter = ui.painter_at(vp_rect);
                painter.rect_filled(vp_rect, 8.0, Color32::from_rgb(4, 6, 14));

                let display_tex = inst.texture.as_ref().or(cfg.poster_tex.as_ref());
                if let Some(tex) = display_tex {
                    let tsize = tex.size_vec2();
                    let tex_aspect = if tsize.y > 0.0 {
                        tsize.x / tsize.y
                    } else {
                        aspect
                    };
                    let vp_aspect = vp_rect.width() / vp_rect.height().max(1.0);
                    let draw_rect = if vp_aspect > tex_aspect {
                        // Pillarbox cleanly or fit inside
                        let draw_h = vp_rect.height();
                        let draw_w = (draw_h * tex_aspect).min(vp_rect.width());
                        Rect::from_center_size(vp_rect.center(), Vec2::new(draw_w, draw_h))
                    } else {
                        let draw_w = vp_rect.width();
                        let draw_h = (draw_w / tex_aspect.max(0.1)).min(vp_rect.height());
                        Rect::from_center_size(vp_rect.center(), Vec2::new(draw_w, draw_h))
                    };
                    painter.image(
                        tex.id(),
                        draw_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }

                painter.rect_stroke(vp_rect, 8.0, Stroke::new(1.0_f32, cfg.border));

                // Center Play overlay badge if paused
                if !inst.playing && total_frames > 0 {
                    let badge_rect = Rect::from_center_size(vp_rect.center(), Vec2::new(64.0, 44.0));
                    painter.rect_filled(
                        badge_rect,
                        10.0,
                        Color32::from_rgba_unmultiplied(6, 10, 20, 205),
                    );
                    painter.rect_stroke(badge_rect, 10.0, Stroke::new(1.5_f32, cfg.accent));
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "▶",
                        egui::FontId::proportional(22.0),
                        cfg.accent,
                    );
                }

                // Click video canvas to toggle Play / Pause
                if vp_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if vp_resp.clicked() && total_frames > 0 {
                    inst.playing = !inst.playing;
                    if inst.playing {
                        if inst.elapsed_secs >= total_dur - 0.05 {
                            inst.elapsed_secs = 0.0;
                            inst.audio_started_for_cycle = false;
                        }
                        inst.last_tick = Some(Instant::now());
                    }
                    ctx.request_repaint();
                }

                // Interactive Spatial Controls Bar
                if cfg.show_controls {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.x = 8.0;

                        let play_lbl = if inst.playing { "⏸ Pause" } else { "▶ Play" };
                        if ui.button(play_lbl).clicked() {
                            inst.playing = !inst.playing;
                            if inst.playing {
                                if total_dur > 0.0 && inst.elapsed_secs >= total_dur - 0.05 {
                                    inst.elapsed_secs = 0.0;
                                    inst.audio_started_for_cycle = false;
                                }
                                inst.last_tick = Some(Instant::now());
                            }
                            ctx.request_repaint();
                        }

                        if ui.button("↺ Replay").clicked() {
                            inst.elapsed_secs = 0.0;
                            inst.playing = true;
                            inst.last_tick = Some(Instant::now());
                            inst.audio_started_for_cycle = false;
                            inst.sync_or_restart_audio(
                                audio_wav_clone.as_deref(),
                                stream_handle,
                                true,
                            );
                            ctx.request_repaint();
                        }

                        if total_dur > 0.0 {
                            let slider_w = (inner_w - 310.0).clamp(64.0, 360.0);
                            ui.spacing_mut().slider_width = slider_w;
                            let mut scrub = inst.elapsed_secs;
                            let resp = ui.add(
                                egui::Slider::new(&mut scrub, 0.0..=total_dur).show_value(false),
                            );
                            if resp.changed() {
                                inst.elapsed_secs = scrub;
                                if scrub < 0.15 {
                                    inst.audio_started_for_cycle = false;
                                }
                                ctx.request_repaint();
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} / {}",
                                    format_mm_ss(inst.elapsed_secs),
                                    format_mm_ss(total_dur)
                                ))
                                .monospace()
                                .size(11.5)
                                .color(cfg.text_muted),
                            );
                        }

                        let mute_lbl = if inst.muted { "🔇 Muted" } else { "🔊 Audio" };
                        if ui.button(mute_lbl).clicked() {
                            inst.muted = !inst.muted;
                            if !inst.muted {
                                inst.audio_started_for_cycle = false;
                            }
                            ctx.request_repaint();
                        }

                        let loop_lbl = if inst.looping { "🔁 Loop: ON" } else { "➡ Once" };
                        if ui.selectable_label(inst.looping, loop_lbl).clicked() {
                            inst.looping = !inst.looping;
                        }
                    });
                }

                if let Some(cap) = cfg.caption {
                    if !cap.trim().is_empty() {
                        ui.add_space(5.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(cap).size(12.5).color(cfg.text_muted),
                            )
                            .wrap_mode(egui::TextWrapMode::Wrap),
                        );
                    }
                }
                if let Some(mh) = cfg.min_card_height {
                    if mh > 24.0 {
                        let target_inner_h = (mh - 20.0_f32).max(20.0_f32);
                        let natural_inner_h = ui.min_rect().height();
                        if target_inner_h > natural_inner_h {
                            let filler = target_inner_h - natural_inner_h;
                            ui.allocate_rect(
                                Rect::from_min_size(
                                    ui.min_rect().min,
                                    Vec2::new(1.0, target_inner_h),
                                ),
                                Sense::hover(),
                            );
                            added_filler = filler;
                        }
                    }
                }
            });
        added_filler
    }
}
