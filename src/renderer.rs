use crate::audio::init_audio;
use crate::bookmarks_vault::{
    autofill_sml_state, build_webview_autofill_script, render_favorites_and_passwords_window,
    FavoritesStore, PasswordVault, VaultTab, VaultUiAction, VaultUiState,
};
use crate::chrome_style::{
    build_cosmic_backdrop_shape_with_texture, chrome_neon_pill, paint_dual_cosmic_frame,
    paint_neon_halo, render_restyle_window, BrowserChromeStyle, RestyleAction,
};
use crate::dialog_worker::{AsyncDialogQueue, BrowserDialogOutcome};
use crate::downloader::{
    format_bytes, infer_filename_from_url, is_likely_download_file_url,
    is_space_document_url_or_name, reveal_in_file_manager, DownloadManager, DownloadStatus,
};
use crate::editing_tools::{
    attach_rich_text_edit_context_menu, auto_scroll_multiline_on_drag, extract_html_title,
    fallback_title_from_url, render_floating_page_context_menu, EmojiPaletteState, HelpGuideState,
    HistoryWindowAction, HistoryWindowState, PageContextAction, PrintStudioAction,
    PrintStudioWindow, SpellcheckerState,
};
use crate::fonts::{
    install_standard_fonts, normalize_font_name, resolve_font_id, resolve_font_id_with_weight,
    STANDARD_FONTS,
};
use crate::html_converter::{looks_like_html, resolve_url_against_base};
use crate::i18n;
use crate::ide::{SpaceIdeHostAction, SpaceIdeWorkspace};
use crate::image_cache::{
    load_gpu_safe_texture, load_or_recode_local_image_with_mode, prune_media_cache_keep_frequent,
    recode_data_uri_to_temp_file_with_mode, try_decode_animated_gif_file, DecodedGifAnimation,
    ImageLoaderPool, LoadedImageResult,
};
pub use crate::mesh_router::{
    candidate_paths, fetch_from_peer, hex_to_sig, MeshStatus, PageFormat, ResolvedResponse,
};
use crate::mesh_router::{
    build_offline_mesh_portal_sml, enqueue_encrypted_mesh_submission,
    extract_mesh_domain_from_url, init_browser_mesh_subsystems, is_mesh_space_host,
    mesh_status_badge_spec, resolve_dual_network_url, DEFAULT_MESH_SHARED_KEY,
};
use crate::parser::{
    looks_like_sml_document, strip_optional_markdown_fence, SmlContentItem, SmlNode, SmlParser,
};
use crate::spaces::{
    DEFAULT_SML, INTERNET2_CINEMA_SML, INTERNET2_CODE_SML, INTERNET2_IDE_GUIDE_SML,
    INTERNET2_STARDUST_SML, INTERNET2_WEBRING_SML, PORTAL_ANNE_SML, PORTAL_CHESTER_CHORAL_SML,
    PORTAL_CONSERVATORY_SML, PORTAL_DSP_RUST_SML, PORTAL_FOLIO_PRESS_SML,
    PORTAL_HALIDE_GALLERY_SML, PORTAL_PROG_RING_SML, PORTAL_VR180_PAVILION_SML, SML_REFERENCE_SML,
};
use crate::spawn_standalone_space_ide_window;
use crate::sql_db::{
    create_or_seed_demo_sqlite, execute_sql_query, render_sql_result_grid, SqlConnectionConfig,
    SqlDriver, SqlQueryResult, SqlStudioState,
};
use crate::theme::{extract_state, parse_sml_color, SpaceTheme};
use crate::video::{VideoPlayerManager, VideoRenderConfig};
use crate::zen_templates::{ZenPictureStudioState, ZenStudioAction};
use eframe::egui::{
    self, Color32, Pos2, Rect, RichText, Rounding, Sense, Stroke, TextWrapMode, TextureHandle, Vec2,
};
use ed25519_dalek::SigningKey;
use rodio::{Decoder, Sink, Source};
use space_mesh::dns::{pubkey_to_hex, P2pDnsNode};
use space_mesh::queue::PersistentQueue;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use url::Url;

pub const BROWSER_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const OFFICIAL_SPACE_SML_WEBSITE: &str = include_str!("../space_sml_website.space");

enum AsyncNavOutcome {
    RenderSml {
        final_url: String,
        raw_sml: String,
        pending_html: Option<(String, Option<String>)>,
        external_url: Option<String>,
        parsed_ast: Result<SmlNode, String>,
        mesh_status: MeshStatus,
        toast: String,
    },
    RenderWebStandard {
        final_url: String,
        webview_target_url: String,
        html: String,
        title: Option<String>,
        mesh_status: MeshStatus,
        toast: String,
    },
    BinaryDownload {
        final_url: String,
        bytes: Vec<u8>,
    },
    Error(String),
}

fn desktop_dir() -> PathBuf {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Desktop"))
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn read_os_clipboard() -> Option<String> {
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut cb| cb.get_text().ok())
        .filter(|s| !s.is_empty())
}

fn write_os_clipboard(ctx: &egui::Context, text: &str) {
    ctx.copy_text(text.to_string());
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_string());
    }
}

enum CachedTexture {
    Loading,
    Ready(TextureHandle),
    Failed(String),
}

struct GuestbookEntry {
    author: String,
    message: String,
    timestamp: String,
}

enum DeferredUiAction {
    Navigate(String),
    OpenLinkInNewTab(String),
    DownloadDefault {
        url: String,
        suggested_name: Option<String>,
    },
    DownloadSaveAs {
        url: String,
        suggested_name: Option<String>,
    },
}

#[derive(Clone)]
pub struct BrowserTabSnapshot {
    pub id: u64,
    pub title: String,
    pub address_bar: String,
    pub history: Vec<String>,
    pub history_pos: usize,
    pub raw_sml: String,
    pub pending_html_for_ide: Option<(String, Option<String>)>,
    pub pending_external_url: Option<String>,
    pub web_url_mode: bool,
    pub webview_override_url: Option<String>,
    pub webview_page_title: Option<String>,
    pub ast: Result<SmlNode, String>,
    pub theme: SpaceTheme,
    pub initial_state: HashMap<String, String>,
    pub state: HashMap<String, String>,
    pub mesh_status: MeshStatus,
    pub current_base_dir: PathBuf,
    pub current_base_url: Option<Url>,
    pub zoom: f32,
}

pub struct SpaceBrowserApp {
    fonts_initialized: bool,
    pub address_bar: String,
    history: Vec<String>,
    history_pos: usize,
    pub favorites: FavoritesStore,
    pub passwords: PasswordVault,
    pub vault_ui: VaultUiState,
    pub chrome_style: BrowserChromeStyle,
    pub show_restyle_window: bool,
    pub show_home_spacepages_window: bool,
    pub print_studio: PrintStudioWindow,
    pub pending_in_app_print_sheet: Option<PathBuf>,
    pending_print_trigger_at: Option<std::time::Instant>,
    persist_user_data: bool,
    pending_autofill: Option<(String, String)>,
    current_base_dir: PathBuf,
    current_base_url: Option<Url>,
    status_toast: String,
    raw_sml: String,
    pending_html_for_ide: Option<(String, Option<String>)>,
    pending_external_url: Option<String>,
    web_url_mode: bool,
    active_webview: Option<wry::WebView>,
    webview_loaded_url: String,
    webview_override_url: Option<String>,
    webview_page_title: Option<String>,
    wv_live_events: Arc<Mutex<(Option<String>, Option<String>)>>,
    pending_html_fetch: Arc<Mutex<Option<(String, String, Option<String>)>>>,
    last_webview_central_rect: Option<Rect>,
    last_webview_paused_for_overlay: bool,
    pub ast: Result<SmlNode, String>,
    theme: SpaceTheme,
    pub scm_registry: crate::scm::ScmRegistry,
    /// Active 60 FPS GPU book page-turn transition: `(start_time_opt, duration_secs, is_prev, old_bg, old_surface)`.
    page_turn_anim: Option<(Option<f64>, f32, bool, Color32, Color32)>,
    /// Optional explicit direction/duration hint from clicking a `use: "page_turn_*"` button/link.
    pending_page_turn_hint: Option<(f32, bool)>,
    /// Lazily instantiated full native Rust `space_universe::UniverseApplet` N-body simulator (`modules/universe.scm`).
    universe_applet: Option<space_universe::UniverseApplet>,
    initial_state: HashMap<String, String>,
    state: HashMap<String, String>,
    show_source_editor: bool,
    font_override: String,
    zoom: f32,
    find_query: String,
    show_find_bar: bool,

    downloader: DownloadManager,
    show_downloads_panel: bool,
    download_url_input: String,
    pending_ctx_actions: Vec<DeferredUiAction>,

    texture_cache: HashMap<String, CachedTexture>,
    texture_usage: HashMap<String, (u64, u64)>,
    tex_access_seq: u64,
    gif_cache: HashMap<String, Option<DecodedGifAnimation>>,
    gif_frame_textures: HashMap<String, TextureHandle>,
    pending_images: Arc<Mutex<Vec<LoadedImageResult>>>,
    in_flight_images: Arc<AtomicUsize>,

    _audio_stream: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
    track_sink: Option<Sink>,
    ambient_sink: Option<Sink>,

    active_track_title: String,
    active_track_src: String,
    is_playing: bool,
    ambient_active: bool,
    ambient_src: String,
    ambient_volume: f32,
    pub compare_slider: f32,
    guestbook_entries: Vec<GuestbookEntry>,
    new_guestbook_author: String,
    new_guestbook_msg: String,

    ide_mode_active: bool,
    pub embedded_ide: SpaceIdeWorkspace,
    watched_ide_sync_file: Option<(PathBuf, Option<SystemTime>)>,
    last_ide_sync_poll: f64,
    active_form_spec: Option<(String, Vec<String>)>,

    sql_studio: SqlStudioState,
    sql_table_cache: HashMap<String, Result<SqlQueryResult, String>>,
    active_text_effects: (Option<Color32>, Option<Color32>),
    hide_author_override: bool,
    hide_theme_icon_override: bool,
    pending_anchor_scroll: Option<String>,
    pending_anchor_passes: u8,
    anchor_scrolled_this_frame: bool,
    inside_filter_header_depth: usize,
    scroll_content_origin_y: f32,
    desired_scroll_offset_y: Option<f32>,
    current_col_snap_filler: f32,
    nav_seq: Arc<AtomicU64>,
    active_nav_url: Option<String>,
    pending_nav_outcome: Arc<Mutex<Option<(u64, AsyncNavOutcome)>>>,
    pub dialog_queue: AsyncDialogQueue<BrowserDialogOutcome>,
    video_manager: VideoPlayerManager,
    ui_ctx: Option<egui::Context>,
    pending_page_ctx_action: PageContextAction,
    page_bg_context_menu_pos: Option<Pos2>,
    saved_label_selection: Option<egui::text_selection::LabelSelectionState>,
    context_menu_fallback_text: String,
    pending_copy_selection: bool,
    pending_cut_selection: bool,
    studio_undo_stack: Vec<String>,
    studio_redo_stack: Vec<String>,
    studio_burst_active: bool,
    pub spellchecker: SpellcheckerState,
    pub emoji_palette: EmojiPaletteState,
    pub history_win: HistoryWindowState,
    pub help_guide: HelpGuideState,
    pub zen_studio: ZenPictureStudioState,

    pub page_content: Arc<Mutex<String>>,
    pub mesh_status: Arc<Mutex<MeshStatus>>,

    // Left Tab Bar & Multi-Tab State
    pub show_left_tab_bar: bool,
    pub tabs: Vec<BrowserTabSnapshot>,
    pub active_tab_idx: usize,
    next_tab_id: u64,
    wv_new_tab_events: Arc<Mutex<Vec<String>>>,

    // Decentralized Mesh Subsystems
    pub dns_node: P2pDnsNode,
    pub packet_queue: Arc<PersistentQueue>,
    #[allow(non_snake_case)]
    pub node_Identity: SigningKey,
}

impl Default for SpaceBrowserApp {
    fn default() -> Self {
        let raw_sml = DEFAULT_SML.to_string();
        let mut parser = SmlParser::new(&raw_sml);
        let ast = parser.parse_document();
        let theme = ast.as_ref().map(SpaceTheme::from_ast).unwrap_or_default();
        let state = ast.as_ref().map(extract_state).unwrap_or_default();
        let initial_state = state.clone();
        let project_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let current_base_dir = if project_dir.exists() {
            project_dir
        } else {
            desktop_dir()
        };

        let _ = prune_media_cache_keep_frequent(180, 96 * 1024 * 1024);
        let (audio_stream, track_sink, ambient_sink) = init_audio();
        let (dns_node, packet_queue, node_identity) = init_browser_mesh_subsystems();
        let initial_page_content = Arc::new(Mutex::new(raw_sml.clone()));
        let home_addr = "space://home.space".to_string();
        let initial_title = ast
            .as_ref()
            .ok()
            .and_then(|r| r.title.clone())
            .unwrap_or_else(|| "Internet 2 — Where Only Space Is The Limit".to_string());
        let first_tab = BrowserTabSnapshot {
            id: 1,
            title: initial_title,
            address_bar: home_addr.clone(),
            history: vec![home_addr.clone()],
            history_pos: 0,
            raw_sml: raw_sml.clone(),
            pending_html_for_ide: None,
            pending_external_url: None,
            web_url_mode: false,
            webview_override_url: None,
            webview_page_title: None,
            ast: ast.clone(),
            theme: theme.clone(),
            initial_state: initial_state.clone(),
            state: state.clone(),
            mesh_status: MeshStatus::StandardWeb,
            current_base_dir: current_base_dir.clone(),
            current_base_url: None,
            zoom: 1.0,
        };

        let scm_registry = ast
            .as_ref()
            .map(|r| crate::scm::ScmRegistry::load_from_ast(r, Some(current_base_dir.as_path())))
            .unwrap_or_default();
        let mut app = Self {
            fonts_initialized: false,
            address_bar: home_addr.clone(),
            history: vec![home_addr],
            history_pos: 0,
            favorites: FavoritesStore::default(),
            passwords: PasswordVault::default(),
            vault_ui: VaultUiState::default(),
            chrome_style: BrowserChromeStyle::default(),
            show_restyle_window: false,
            show_home_spacepages_window: false,
            print_studio: PrintStudioWindow::default(),
            pending_in_app_print_sheet: None,
            pending_print_trigger_at: None,
            persist_user_data: false,
            pending_autofill: None,
            current_base_dir,
            current_base_url: None,
            status_toast: "Ready — Right-click address bar to Paste & Go, or press Enter".to_string(),
            raw_sml,
            pending_html_for_ide: None,
            pending_external_url: None,
            web_url_mode: false,
            active_webview: None,
            webview_loaded_url: String::new(),
            webview_override_url: None,
            webview_page_title: None,
            wv_live_events: Arc::new(Mutex::new((None, None))),
            pending_html_fetch: Arc::new(Mutex::new(None)),
            last_webview_central_rect: None,
            last_webview_paused_for_overlay: false,
            ast,
            theme,
            scm_registry,
            page_turn_anim: None,
            pending_page_turn_hint: None,
            universe_applet: None,
            initial_state,
            state,
            show_source_editor: false,
            font_override: "auto".to_string(),
            zoom: 1.0,
            find_query: String::new(),
            show_find_bar: false,
            downloader: DownloadManager::default(),
            show_downloads_panel: false,
            download_url_input: String::new(),
            pending_ctx_actions: Vec::new(),
            texture_cache: HashMap::new(),
            texture_usage: HashMap::new(),
            tex_access_seq: 0,
            gif_cache: HashMap::new(),
            gif_frame_textures: HashMap::new(),
            pending_images: Arc::new(Mutex::new(Vec::new())),
            in_flight_images: Arc::new(AtomicUsize::new(0)),
            _audio_stream: audio_stream,
            track_sink,
            ambient_sink,
            active_track_title: "01. Galaxy Rotating & Stardust Dissolve (Master Stem)".to_string(),
            active_track_src: "media/galaxy_soundscape.wav".to_string(),
            is_playing: false,
            ambient_active: false,
            ambient_src: "media/galaxy_soundscape.wav".to_string(),
            ambient_volume: 0.20,
            compare_slider: 0.5,
            guestbook_entries: vec![GuestbookEntry {
                author: "@anne.local".into(),
                message: "Internet 2 — Where Only Space Is The Limit!".into(),
                timestamp: "Just now".into(),
            }],
            new_guestbook_author: "@visitor".into(),
            new_guestbook_msg: String::new(),
            ide_mode_active: false,
            embedded_ide: SpaceIdeWorkspace::default(),
            watched_ide_sync_file: None,
            last_ide_sync_poll: 0.0,
            active_form_spec: None,
            sql_studio: SqlStudioState::default(),
            sql_table_cache: HashMap::new(),
            active_text_effects: (None, None),
            hide_author_override: false,
            hide_theme_icon_override: false,
            pending_anchor_scroll: None,
            pending_anchor_passes: 0,
            anchor_scrolled_this_frame: false,
            inside_filter_header_depth: 0,
            scroll_content_origin_y: 0.0,
            desired_scroll_offset_y: None,
            current_col_snap_filler: 0.0,
            nav_seq: Arc::new(AtomicU64::new(0)),
            active_nav_url: None,
            pending_nav_outcome: Arc::new(Mutex::new(None)),
            dialog_queue: AsyncDialogQueue::default(),
            video_manager: VideoPlayerManager::default(),
            ui_ctx: None,
            pending_page_ctx_action: PageContextAction::None,
            page_bg_context_menu_pos: None,
            saved_label_selection: None,
            context_menu_fallback_text: String::new(),
            pending_copy_selection: false,
            pending_cut_selection: false,
            studio_undo_stack: Vec::new(),
            studio_redo_stack: Vec::new(),
            studio_burst_active: false,
            spellchecker: SpellcheckerState::default(),
            emoji_palette: EmojiPaletteState::default(),
            history_win: HistoryWindowState::default(),
            help_guide: HelpGuideState::default(),
            zen_studio: ZenPictureStudioState::default(),
            page_content: initial_page_content,
            mesh_status: Arc::new(Mutex::new(MeshStatus::StandardWeb)),
            show_left_tab_bar: false,
            tabs: vec![first_tab],
            active_tab_idx: 0,
            next_tab_id: 2,
            wv_new_tab_events: Arc::new(Mutex::new(Vec::new())),
            dns_node,
            packet_queue,
            node_Identity: node_identity,
        };

        app.play_ambient();
        app
    }
}

impl SpaceBrowserApp {
    fn current_local_space_file(&self) -> Option<PathBuf> {
        let addr = self.address_bar.trim();
        if addr.starts_with("http://")
            || addr.starts_with("https://")
            || addr.starts_with("space://")
            || addr.starts_with("file://")
        {
            return None;
        }
        let p = PathBuf::from(addr);
        if p.exists() && !addr.to_ascii_lowercase().ends_with(".html") && !addr.to_ascii_lowercase().ends_with(".htm") {
            Some(p)
        } else {
            None
        }
    }

    /// Returns the accurate title of the active page — using the real HTML `<title>` (or clean URL
    /// domain/filename fallback, NEVER `home.space`) when viewing an HTML website in WebView!
    pub fn current_page_title(&self) -> String {
        if self.web_url_mode {
            if let Some(t) = &self.webview_page_title {
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
            if let Some((ref html, _)) = self.pending_html_for_ide {
                if let Some(t) = extract_html_title(html) {
                    return t;
                }
            }
            return fallback_title_from_url(&self.address_bar);
        }

        self.ast
            .as_ref()
            .ok()
            .and_then(|r| r.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| fallback_title_from_url(&self.address_bar))
    }

    pub fn zoom_level(&self) -> f32 {
        self.zoom
    }

    /// Safely updates page zoom (`70%..=160%`), rebuilding `epaint` font definitions when zoom changes
    /// so Retina macOS `FontAtlas` never overflows and crashes, and syncing `WKWebView` zoom!
    pub fn set_zoom(&mut self, ctx: &egui::Context, target_zoom: f32) {
        let quantized = ((target_zoom.clamp(0.70_f32, 1.60_f32)) * 20.0_f32).round() / 20.0_f32;
        if (self.zoom - quantized).abs() > 0.001_f32 {
            self.zoom = quantized;
            install_standard_fonts(ctx);
            if let Some(wv) = &self.active_webview {
                let _ = wv.zoom(self.zoom as f64);
            }
            self.status_toast = format!("🔍 Page scale: {:.0}%", self.zoom * 100.0_f32);
            ctx.request_repaint();
        }
    }

    pub fn current_mesh_status(&self) -> MeshStatus {
        self.mesh_status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(MeshStatus::StandardWeb)
    }

    pub fn set_mesh_status(&self, status: MeshStatus) {
        if let Ok(mut g) = self.mesh_status.lock() {
            *g = status;
        }
    }

    pub fn sync_active_tab_snapshot(&mut self) {
        if self.tabs.is_empty() {
            let id = self.next_tab_id;
            self.next_tab_id += 1;
            self.tabs.push(BrowserTabSnapshot {
                id,
                title: self.current_page_title(),
                address_bar: self.address_bar.clone(),
                history: self.history.clone(),
                history_pos: self.history_pos,
                raw_sml: self.raw_sml.clone(),
                pending_html_for_ide: self.pending_html_for_ide.clone(),
                pending_external_url: self.pending_external_url.clone(),
                web_url_mode: self.web_url_mode,
                webview_override_url: self.webview_override_url.clone(),
                webview_page_title: self.webview_page_title.clone(),
                ast: self.ast.clone(),
                theme: self.theme.clone(),
                initial_state: self.initial_state.clone(),
                state: self.state.clone(),
                mesh_status: self.current_mesh_status(),
                current_base_dir: self.current_base_dir.clone(),
                current_base_url: self.current_base_url.clone(),
                zoom: self.zoom,
            });
            self.active_tab_idx = 0;
            return;
        }
        if self.active_tab_idx >= self.tabs.len() {
            self.active_tab_idx = self.tabs.len().saturating_sub(1);
        }
        let cur_title = self.current_page_title();
        let cur_mesh = self.current_mesh_status();
        let slot = &mut self.tabs[self.active_tab_idx];
        slot.title = cur_title;
        slot.address_bar = self.address_bar.clone();
        slot.history = self.history.clone();
        slot.history_pos = self.history_pos;
        slot.raw_sml = self.raw_sml.clone();
        slot.pending_html_for_ide = self.pending_html_for_ide.clone();
        slot.pending_external_url = self.pending_external_url.clone();
        slot.web_url_mode = self.web_url_mode;
        slot.webview_override_url = self.webview_override_url.clone();
        slot.webview_page_title = self.webview_page_title.clone();
        slot.ast = self.ast.clone();
        slot.theme = self.theme.clone();
        slot.initial_state = self.initial_state.clone();
        slot.state = self.state.clone();
        slot.mesh_status = cur_mesh;
        slot.current_base_dir = self.current_base_dir.clone();
        slot.current_base_url = self.current_base_url.clone();
        slot.zoom = self.zoom;
    }

    /// Completely unloads any active `.space` document (such as `home.space`), stopping all background
    /// video players, audio track sinks, ambient loops, and clearing the SML/AST state when viewing a web page.
    pub fn close_background_space_page(&mut self) {
        self.video_manager.pause_all();
        self.video_manager.clear();
        if let Some(sink) = &self.track_sink {
            sink.stop();
        }
        self.is_playing = false;
        self.active_track_title.clear();
        self.active_track_src.clear();
        if let Some(sink) = &self.ambient_sink {
            sink.stop();
        }
        self.ambient_active = false;
        self.ambient_src.clear();
        self.raw_sml.clear();
        self.ast = Err("WebView active — background .space page closed".to_string());
        self.state.clear();
        self.initial_state.clear();
        self.sql_table_cache.clear();
    }

    pub fn is_background_space_page_closed(&self) -> bool {
        self.web_url_mode
            && self.raw_sml.is_empty()
            && self.ast.is_err()
            && !self.is_playing
            && !self.ambient_active
    }

    pub fn switch_to_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.sync_active_tab_snapshot();
        if index == self.active_tab_idx {
            return;
        }
        self.cancel_async_navigation();
        self.video_manager.pause_all();
        self.video_manager.clear();
        if let Some(sink) = &self.track_sink {
            sink.stop();
        }
        self.is_playing = false;
        if let Some(sink) = &self.ambient_sink {
            sink.stop();
        }
        self.ambient_active = false;
        self.active_tab_idx = index;
        let snap = self.tabs[index].clone();
        self.address_bar = snap.address_bar;
        self.history = snap.history;
        self.history_pos = snap.history_pos;
        self.raw_sml = snap.raw_sml;
        self.pending_html_for_ide = snap.pending_html_for_ide;
        self.pending_external_url = snap.pending_external_url;
        self.web_url_mode = snap.web_url_mode;
        self.webview_override_url = snap.webview_override_url;
        self.webview_page_title = snap.webview_page_title;
        self.ast = snap.ast;
        self.theme = snap.theme;
        self.initial_state = snap.initial_state;
        self.state = snap.state;
        self.set_mesh_status(snap.mesh_status);
        self.current_base_dir = snap.current_base_dir;
        self.current_base_url = snap.current_base_url;
        self.zoom = snap.zoom;
        if self.web_url_mode {
            self.close_background_space_page();
        }
        self.desired_scroll_offset_y = Some(0.0);
        self.status_toast = format!("🗂 Switched to tab: {}", snap.title);
    }

    pub fn open_new_tab(&mut self, target_url: Option<&str>, switch_to_new: bool) -> usize {
        self.sync_active_tab_snapshot();
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let home_addr = self.chrome_style.effective_home_url().to_string();
        let init_url = target_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| home_addr.clone());
        let is_default_home = init_url == "space://home.space" || init_url == "space://home.space/";
        let (raw_sml, ast, theme, state, initial_state, init_title) = if is_default_home {
            let raw = DEFAULT_SML.to_string();
            let mut parser = SmlParser::new(&raw);
            let parsed = parser.parse_document();
            let th = parsed.as_ref().map(SpaceTheme::from_ast).unwrap_or_default();
            let st = parsed.as_ref().map(extract_state).unwrap_or_default();
            let init_st = st.clone();
            let title = parsed
                .as_ref()
                .ok()
                .and_then(|r| r.title.clone())
                .unwrap_or_else(|| "New Tab".to_string());
            (raw, parsed, th, st, init_st, title)
        } else {
            (
                String::new(),
                Err("Loading page…".to_string()),
                self.theme.clone(),
                HashMap::new(),
                HashMap::new(),
                fallback_title_from_url(&init_url),
            )
        };
        let new_snap = BrowserTabSnapshot {
            id,
            title: init_title,
            address_bar: init_url.clone(),
            history: vec![init_url.clone()],
            history_pos: 0,
            raw_sml,
            pending_html_for_ide: None,
            pending_external_url: None,
            web_url_mode: false,
            webview_override_url: None,
            webview_page_title: None,
            ast,
            theme,
            initial_state,
            state,
            mesh_status: MeshStatus::StandardWeb,
            current_base_dir: self.current_base_dir.clone(),
            current_base_url: None,
            zoom: self.zoom,
        };
        self.tabs.push(new_snap);
        let new_idx = self.tabs.len() - 1;
        if switch_to_new {
            self.switch_to_tab(new_idx);
            self.navigate_to(&init_url);
        }
        new_idx
    }

    pub fn open_link_in_new_tab(&mut self, target: &str) -> usize {
        let trimmed = target.trim();
        let resolved = if trimmed.is_empty() {
            self.chrome_style.effective_home_url().to_string()
        } else {
            self.normalize_address_target(trimmed)
        };
        self.show_left_tab_bar = true;
        let idx = self.open_new_tab(Some(&resolved), true);
        self.status_toast = format!("➕ Opened in new tab: {}", resolved);
        idx
    }

    pub fn duplicate_tab(&mut self, index: usize) -> usize {
        self.sync_active_tab_snapshot();
        if index >= self.tabs.len() {
            return self.active_tab_idx;
        }
        let mut dup = self.tabs[index].clone();
        dup.id = self.next_tab_id;
        self.next_tab_id += 1;
        let insert_idx = index + 1;
        self.tabs.insert(insert_idx, dup);
        self.switch_to_tab(insert_idx);
        insert_idx
    }

    pub fn close_tab(&mut self, index: usize) {
        self.sync_active_tab_snapshot();
        if self.tabs.len() <= 1 {
            self.navigate_to("space://home.space");
            self.sync_active_tab_snapshot();
            return;
        }
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        let next_active = if index < self.active_tab_idx {
            self.active_tab_idx.saturating_sub(1)
        } else if index == self.active_tab_idx {
            index.min(self.tabs.len() - 1)
        } else {
            self.active_tab_idx
        };
        self.active_tab_idx = next_active;
        let snap = self.tabs[next_active].clone();
        self.address_bar = snap.address_bar;
        self.history = snap.history;
        self.history_pos = snap.history_pos;
        self.raw_sml = snap.raw_sml;
        self.pending_html_for_ide = snap.pending_html_for_ide;
        self.pending_external_url = snap.pending_external_url;
        self.web_url_mode = snap.web_url_mode;
        self.webview_override_url = snap.webview_override_url;
        self.webview_page_title = snap.webview_page_title;
        self.ast = snap.ast;
        self.theme = snap.theme;
        self.initial_state = snap.initial_state;
        self.state = snap.state;
        self.set_mesh_status(snap.mesh_status);
        self.current_base_dir = snap.current_base_dir;
        self.current_base_url = snap.current_base_url;
        self.zoom = snap.zoom;
        self.status_toast = format!("✖ Closed tab ({} open)", self.tabs.len());
    }

    pub fn close_other_tabs(&mut self, keep_index: usize) {
        self.sync_active_tab_snapshot();
        if keep_index >= self.tabs.len() {
            return;
        }
        let kept = self.tabs[keep_index].clone();
        self.tabs = vec![kept];
        self.active_tab_idx = 0;
        let snap = self.tabs[0].clone();
        self.address_bar = snap.address_bar;
        self.history = snap.history;
        self.history_pos = snap.history_pos;
        self.raw_sml = snap.raw_sml;
        self.pending_html_for_ide = snap.pending_html_for_ide;
        self.pending_external_url = snap.pending_external_url;
        self.web_url_mode = snap.web_url_mode;
        self.webview_override_url = snap.webview_override_url;
        self.webview_page_title = snap.webview_page_title;
        self.ast = snap.ast;
        self.theme = snap.theme;
        self.initial_state = snap.initial_state;
        self.state = snap.state;
        self.set_mesh_status(snap.mesh_status);
        self.current_base_dir = snap.current_base_dir;
        self.current_base_url = snap.current_base_url;
        self.zoom = snap.zoom;
    }

    fn sync_page_content(&self, content: &str) {
        if let Ok(mut g) = self.page_content.lock() {
            *g = content.to_string();
        }
    }

    /// Packages an outbound message, form, or BBS submission into an encrypted, Ed25519-signed
    /// `MeshPacket` and persists it into `PersistentQueue` for store-and-forward mesh delivery.
    pub fn submit_to_mesh_or_queue(
        &mut self,
        dest_domain: &str,
        path: &str,
        payload: &[u8],
    ) -> Result<u64, String> {
        let envelope = if std::str::from_utf8(payload)
            .map(|s| s.trim_start().starts_with('{'))
            .unwrap_or(false)
        {
            payload.to_vec()
        } else {
            format!(
                "{{\"dest\":\"{}\",\"path\":\"{}\",\"body\":\"{}\"}}",
                dest_domain.replace('"', ""),
                path.replace('"', ""),
                String::from_utf8_lossy(payload)
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
            )
            .into_bytes()
        };
        let pkt = enqueue_encrypted_mesh_submission(
            &self.packet_queue,
            &self.node_Identity,
            dest_domain,
            &envelope,
            &DEFAULT_MESH_SHARED_KEY,
        )?;
        self.set_mesh_status(MeshStatus::OfflineQueued);
        self.status_toast = format!(
            "📦 Host '{}' offline — encrypted MeshPacket #{} queued in Store-and-Forward!",
            pkt.dest_space, pkt.id
        );
        Ok(pkt.id)
    }

    fn spawn_background_html_fetch(&mut self, url_or_file: &str) {
        self.webview_page_title = None;
        self.pending_html_for_ide = None;

        let trimmed = url_or_file.trim();
        if trimmed.starts_with("file://")
            || (!trimmed.starts_with("http://") && !trimmed.starts_with("https://"))
        {
            let local_p = if let Ok(u) = Url::parse(trimmed) {
                u.to_file_path()
                    .unwrap_or_else(|_| self.resolve_local_path(trimmed))
            } else {
                self.resolve_local_path(trimmed)
            };
            if let Ok(html) = std::fs::read_to_string(&local_p) {
                self.webview_page_title = extract_html_title(&html);
                self.sync_page_content(&html);
                let base_u = Url::from_file_path(&local_p)
                    .ok()
                    .map(|u| u.to_string())
                    .or_else(|| Some(trimmed.to_string()));
                self.pending_html_for_ide = Some((html, base_u));
            }
            return;
        }

        let req_url = trimmed.to_string();
        let slot = Arc::clone(&self.pending_html_fetch);
        let nav_seq_ref = Arc::clone(&self.nav_seq);
        let nav_outcome_slot = Arc::clone(&self.pending_nav_outcome);
        let seq = self.nav_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let ui_ctx = self.ui_ctx.clone();
        std::thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(5))
                .timeout_read(Duration::from_secs(10))
                .build();

            // Automatic Path Fallback (`candidate_paths`) for bare domains & directories on Traditional HTTP:
            // Prioritize `index.space` and `index.sml` BEFORE `index.html` and `index.php`!
            if let Ok(parsed_u) = Url::parse(&req_url) {
                let raw_p = parsed_u.path();
                let lower_p = raw_p.to_ascii_lowercase();
                let is_explicit_web = lower_p.ends_with(".html")
                    || lower_p.ends_with(".htm")
                    || lower_p.ends_with(".php");
                if !is_explicit_web && parsed_u.query().is_none() {
                    let mut origin_u = parsed_u.clone();
                    origin_u.set_path("/");
                    origin_u.set_query(None);
                    origin_u.set_fragment(None);
                    let origin_base = origin_u.as_str().trim_end_matches('/');
                    for (cand_path, fmt) in candidate_paths(raw_p) {
                        if fmt != PageFormat::SpaceNative {
                            continue;
                        }
                        if nav_seq_ref.load(Ordering::SeqCst) != seq {
                            return;
                        }
                        let probe_u = format!("{}{}", origin_base, cand_path);
                        if let Some((hit_url, sml_doc)) =
                            Self::probe_remote_sml_document(&agent, &probe_u)
                        {
                            let outcome = Self::build_render_sml_outcome(
                                hit_url.clone(),
                                sml_doc,
                                None,
                                None,
                                MeshStatus::StandardWeb,
                                format!("✔ Discovered & loaded native space: {}", hit_url),
                            );
                            if nav_seq_ref.load(Ordering::SeqCst) == seq {
                                if let Ok(mut g) = nav_outcome_slot.lock() {
                                    *g = Some((seq, outcome));
                                }
                                if let Some(c) = ui_ctx {
                                    c.request_repaint();
                                }
                            }
                            return;
                        }
                    }
                }
            }

            if let Ok(resp) = agent
                .get(&req_url)
                .set("User-Agent", BROWSER_USER_AGENT)
                .set(
                    "Accept",
                    "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5",
                )
                .call()
            {
                let final_url = resp.get_url().to_string();
                let mut bytes = Vec::new();
                if resp
                    .into_reader()
                    .take(8_000_000)
                    .read_to_end(&mut bytes)
                    .is_ok()
                {
                    let html = String::from_utf8_lossy(&bytes).to_string();
                    let cleaned = strip_optional_markdown_fence(&html).to_string();
                    // If a `.php` or extensionless endpoint dynamically emitted native `.space` / `.sml`, render natively!
                    if looks_like_sml_document(&cleaned) && !looks_like_html(&cleaned) {
                        let outcome = Self::build_render_sml_outcome(
                            final_url.clone(),
                            cleaned,
                            None,
                            None,
                            MeshStatus::StandardWeb,
                            format!("✔ Loaded native .space page: {}", final_url),
                        );
                        if nav_seq_ref.load(Ordering::SeqCst) == seq {
                            if let Ok(mut g) = nav_outcome_slot.lock() {
                                *g = Some((seq, outcome));
                            }
                            if let Some(c) = ui_ctx {
                                c.request_repaint();
                            }
                        }
                        return;
                    }
                    let title = extract_html_title(&html);
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some((final_url, html, title));
                    }
                    if let Some(c) = ui_ctx {
                        c.request_repaint();
                    }
                }
            }
        });
    }

    fn poll_webview_and_html_state(&mut self) {
        let mut tab_dirty = self.tabs.is_empty();
        if let Ok(mut guard) = self.pending_html_fetch.lock() {
            if let Some((fetched_url, html, title)) = guard.take() {
                if self.web_url_mode {
                    if self.webview_page_title.is_none() {
                        self.webview_page_title = title;
                    }
                    self.sync_page_content(&html);
                    self.pending_html_for_ide = Some((html, Some(fetched_url)));
                    tab_dirty = true;
                }
            }
        }

        let (nav_url_opt, title_opt) = if let Ok(mut guard) = self.wv_live_events.lock() {
            (guard.0.take(), guard.1.take())
        } else {
            (None, None)
        };

        if let Some(new_url) = nav_url_opt {
            if self.web_url_mode
                && !new_url.is_empty()
                && new_url != "about:blank"
                && new_url != self.address_bar
                && self.webview_override_url.as_deref() != Some(new_url.as_str())
            {
                if extract_mesh_domain_from_url(&new_url).is_some() {
                    self.navigate_to(&new_url);
                } else {
                    self.webview_override_url = None;
                    self.address_bar = new_url.clone();
                    self.webview_loaded_url = new_url.clone();
                    self.push_history(&new_url);
                    self.spawn_background_html_fetch(&new_url);
                }
                tab_dirty = true;
            }
        }
        if let Some(live_title) = title_opt {
            let clean = live_title.trim();
            if !clean.is_empty() && clean != "about:blank" {
                self.webview_page_title = Some(clean.to_string());
                tab_dirty = true;
            }
        }
        let queued_new_tabs: Vec<String> = if let Ok(mut g) = self.wv_new_tab_events.lock() {
            std::mem::take(&mut *g)
        } else {
            Vec::new()
        };
        if !queued_new_tabs.is_empty() {
            tab_dirty = true;
        }
        for new_tab_url in queued_new_tabs {
            self.open_link_in_new_tab(&new_tab_url);
        }
        if tab_dirty {
            self.sync_active_tab_snapshot();
        }
    }

    pub fn ensure_active_html_source(&mut self) -> Option<(String, Option<String>)> {
        if let Some(pair) = self.pending_html_for_ide.clone() {
            return Some(pair);
        }
        if !self.web_url_mode {
            return None;
        }
        let target = self.address_bar.trim().to_string();
        if target.starts_with("file://") || (!target.starts_with("http://") && !target.starts_with("https://")) {
            let local_p = if let Ok(u) = Url::parse(&target) {
                u.to_file_path().unwrap_or_else(|_| self.resolve_local_path(&target))
            } else {
                self.resolve_local_path(&target)
            };
            if let Ok(html) = std::fs::read_to_string(&local_p) {
                if self.webview_page_title.is_none() {
                    self.webview_page_title = extract_html_title(&html);
                }
                let base_u = Url::from_file_path(&local_p)
                    .ok()
                    .map(|u| u.to_string())
                    .or_else(|| Some(target));
                let pair = (html, base_u);
                self.pending_html_for_ide = Some(pair.clone());
                return Some(pair);
            }
        } else {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(2))
                .timeout_read(Duration::from_secs(3))
                .build();
            if let Ok(resp) = agent
                .get(&target)
                .set("User-Agent", BROWSER_USER_AGENT)
                .call()
            {
                let final_u = resp.get_url().to_string();
                let mut bytes = Vec::new();
                if resp.into_reader().take(2_500_000).read_to_end(&mut bytes).is_ok() {
                    let html = String::from_utf8_lossy(&bytes).to_string();
                    if self.webview_page_title.is_none() {
                        self.webview_page_title = extract_html_title(&html);
                    }
                    let pair = (html, Some(final_u));
                    self.pending_html_for_ide = Some(pair.clone());
                    return Some(pair);
                }
            }
        }
        None
    }

    /// Converts the active HTML page directly into a native `.space` page inside SpaceBrowser!
    pub fn convert_active_html_to_space_in_browser(&mut self) -> bool {
        let Some((html, base_url)) = self.ensure_active_html_source() else {
            self.status_toast = "⚠ Could not read HTML source for current page".into();
            return false;
        };
        let converted_sml = match crate::html_converter::try_convert_html_to_sml_with_base(
            &html,
            base_url.as_deref(),
        ) {
            Ok(sml) => sml,
            Err(err) => {
                self.status_toast = format!("⚠ {}", err);
                return false;
            }
        };
        self.web_url_mode = false;
        if let Some(wv) = &self.active_webview {
            let _ = wv.set_visible(false);
        }
        if let Some(ref b) = base_url {
            self.current_base_url = Url::parse(b).ok();
        }
        self.raw_sml = converted_sml;
        self.reparse();
        self.status_toast = "⇄ Converted HTML webpage into live .space SML!".into();
        true
    }

    pub fn open_builtin_ide(&mut self) {
        self.embedded_ide.base_dir = self.current_base_dir.clone();
        if self.web_url_mode {
            if let Some((html, base_url)) = self.ensure_active_html_source() {
                self.embedded_ide
                    .open_html_recode_with_source(html, base_url);
                self.ide_mode_active = true;
                self.status_toast =
                    "⇄ Converted active HTML webpage in SpaceIDE (Visual + Live SML Code)!".into();
                return;
            }
        }
        let local_file = self.current_local_space_file();
        self.embedded_ide
            .load_sml_source(self.raw_sml.clone(), local_file);
        self.ide_mode_active = true;
        self.status_toast = "⊞ Opened Built-in SpaceIDE (Visual + Live Code)".into();
    }

    pub fn open_pending_html_in_ide(&mut self) {
        self.embedded_ide.base_dir = self.current_base_dir.clone();
        if let Some((html, base_url)) = self.ensure_active_html_source() {
            self.embedded_ide
                .open_html_recode_with_source(html, base_url);
            self.ide_mode_active = true;
            self.status_toast =
                "⇄ Opened HTML webpage in SpaceIDE Recoder — converted into clean .space SML!"
                    .into();
        } else {
            let local_file = self.current_local_space_file();
            self.embedded_ide
                .load_sml_source(self.raw_sml.clone(), local_file);
            self.ide_mode_active = true;
            self.embedded_ide.html_recode_modal_open = true;
        }
    }

    pub fn build_non_sml_html_notice_sml(url_or_path: &str) -> String {
        let safe_label = url_or_path.replace('\\', "/").replace('"', "'");
        format!(
            r##"space "HTML Document Notice" (version: "0.9.0", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.92)
        text_primary: #f1f5f9
        text_muted: #94a3b8
        accent: #d4af37
        border: rgba(212, 175, 55, 0.34)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    grid (columns: 12, gap: 18px) {{
        card "HTML Webpage Detected — Native .space / .sml Browser" (span: 12, max_width: 780px, position: "center", lock_middle: true, align: left, padding: 26px) {{
            "SpaceBrowser renders native Spatial Markup Language (.space & .sml) documents directly on the GPU without a legacy HTML/CSS/JS DOM engine."
            "Target address: {safe_label}"
            "If this is a complex HTML web application, open it in your system web browser. If it is a simple HTML page you want to convert into a .space page, open it in SpaceIDE's HTML → SML Recoder!"

            row (gap: 12px, align: left) {{
                button "🌐 Open in Default Web Browser" (action: "open_external_browser", background: "#d4af37", color: "#0b0e14", bold: true)
                button "⊞ Open & Recode Simple HTML in SpaceIDE" (action: "recode_html_in_ide")
                button "🏠 Return to Space Conservatory" (href: "space://saxon.studio/index.space")
                button "🌐 Visit Official Space-SML.com" (href: "https://space-sml.com/index.sml")
            }}
        }}
    }}
}}
"##
        )
    }

    pub fn launch_standalone_ide_window(&mut self) {
        let local_file = self.current_local_space_file();
        match spawn_standalone_space_ide_window(&self.raw_sml, local_file.as_deref()) {
            Ok(sync_path) => {
                let mtime = std::fs::metadata(&sync_path)
                    .ok()
                    .and_then(|m| m.modified().ok());
                self.watched_ide_sync_file = Some((sync_path.clone(), mtime));
                self.status_toast = format!(
                    "🪟 Launched standalone SpaceIDE window (live-syncing {})",
                    sync_path.display()
                );
            }
            Err(err) => {
                self.status_toast = format!("✖ Could not launch standalone SpaceIDE: {}", err);
            }
        }
    }

    fn poll_ide_sync_file(&mut self, now: f64) {
        if (now - self.last_ide_sync_poll) < 0.5 {
            return;
        }
        self.last_ide_sync_poll = now;
        let Some((path, prev_mtime)) = self.watched_ide_sync_file.clone() else {
            return;
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            return;
        };
        let Ok(cur_mtime) = meta.modified() else {
            return;
        };
        if prev_mtime != Some(cur_mtime) {
            self.watched_ide_sync_file = Some((path.clone(), Some(cur_mtime)));
            if let Ok(updated_sml) = std::fs::read_to_string(&path) {
                if updated_sml != self.raw_sml {
                    self.raw_sml = updated_sml;
                    self.reparse();
                    if self.ide_mode_active {
                        self.embedded_ide
                            .load_sml_source(self.raw_sml.clone(), Some(path.clone()));
                    }
                    self.status_toast = format!(
                        "🔄 Live-synced SML saved from standalone SpaceIDE ({})",
                        path.display()
                    );
                }
            }
        }
    }

    fn attach_text_context_menu(
        ctx: &egui::Context,
        resp: &egui::Response,
        text: &mut String,
        single_line: bool,
        can_back: bool,
        can_forward: bool,
        pending_slot: &mut PageContextAction,
    ) {
        let mut dummy_open = false;
        let act = attach_rich_text_edit_context_menu(
            ctx,
            resp,
            text,
            single_line,
            can_back,
            can_forward,
            &mut dummy_open,
        );
        if act != PageContextAction::None {
            *pending_slot = act;
        }
    }

    fn is_preserving_page_text_selection(&self, ctx: &egui::Context) -> bool {
        let sec_active = ctx.input(|i| {
            i.pointer.secondary_pressed()
                || i.pointer.secondary_down()
                || i.pointer.secondary_released()
                || i.pointer.secondary_clicked()
        });
        sec_active
            || self.page_bg_context_menu_pos.is_some()
            || self.pending_copy_selection
            || self.pending_cut_selection
            || egui::menu::BarState::load(ctx, egui::Id::new("__egui::context_menu")).is_some()
    }

    fn render_selectable_label(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        label: egui::Label,
        fallback_text: &str,
    ) -> egui::Response {
        let preserve = self.is_preserving_page_text_selection(ctx);
        if preserve && !egui::text_selection::LabelSelectionState::load(ctx).has_selection() {
            if let Some(saved) = &self.saved_label_selection {
                if saved.has_selection() {
                    saved.clone().store(ctx);
                }
            }
        }
        let (galley_pos, galley, mut response) = label.selectable(true).layout_in_ui(ui);
        if ui.is_rect_visible(response.rect) {
            if galley.elided {
                response = response.on_hover_text(galley.text());
            }
            let response_color = ui.style().visuals.text_color();
            let underline = if response.has_focus() || response.highlighted() {
                Stroke::new(1.0_f32, response_color)
            } else {
                Stroke::NONE
            };
            let mut sel_resp = response.clone();
            if preserve {
                // Prevent right-click or context menu clicks from resetting or clearing
                // egui's `LabelSelectionState`!
                sel_resp.is_pointer_button_down_on = false;
                sel_resp.contains_pointer = false;
                sel_resp.hovered = true;
            }
            if self.active_text_effects.0.is_some() || self.active_text_effects.1.is_some() {
                crate::theme::paint_text_effects(
                    ui.painter(),
                    galley_pos,
                    &galley,
                    self.active_text_effects.0,
                    self.active_text_effects.1,
                );
            }
            egui::text_selection::LabelSelectionState::label_text_selection(
                ui,
                &sel_resp,
                galley_pos,
                galley.clone(),
                response_color,
                underline,
            );

            if crate::parser::has_inline_links(fallback_text) {
                let mut char_cursor = 0usize;
                let mut link_idx = 0usize;
                for seg in crate::parser::parse_inline_links(fallback_text) {
                    match seg {
                        crate::parser::InlineTextSegment::Plain { text: s, .. } => {
                            char_cursor += s.chars().count();
                        }
                        crate::parser::InlineTextSegment::Link { label, href, .. } => {
                            let c_start = char_cursor;
                            let c_end = char_cursor + label.chars().count();
                            char_cursor = c_end;
                            let mut row_rects: Vec<Rect> = Vec::new();
                            for ci in c_start..c_end {
                                let r0 = galley.pos_from_ccursor(egui::text::CCursor::new(ci));
                                let r1 = galley.pos_from_ccursor(egui::text::CCursor::new(ci + 1));
                                let same_row = (r0.min.y - r1.min.y).abs() < 4.0_f32;
                                let min_x = galley_pos.x
                                    + if same_row {
                                        r0.min.x.min(r1.min.x)
                                    } else {
                                        r0.min.x
                                    };
                                let max_x = galley_pos.x
                                    + if same_row {
                                        r0.max.x.max(r1.max.x).max(r0.min.x + 6.0_f32)
                                    } else {
                                        (r0.min.x + 8.0_f32).max(r0.max.x)
                                    };
                                let min_y = galley_pos.y + r0.min.y;
                                let max_y = galley_pos.y + r0.max.y.max(r0.min.y + 10.0_f32);
                                let char_rect = Rect::from_min_max(
                                    Pos2::new(min_x, min_y),
                                    Pos2::new(max_x, max_y),
                                );
                                if let Some(last) = row_rects
                                    .last_mut()
                                    .filter(|lr| (lr.min.y - char_rect.min.y).abs() < 4.0_f32)
                                {
                                    *last = last.union(char_rect);
                                } else {
                                    row_rects.push(char_rect);
                                }
                            }
                            let pre_resolved = if !href.is_empty()
                                && !href.starts_with('#')
                                && self.current_base_url.is_some()
                            {
                                resolve_url_against_base(&href, self.current_base_url.as_ref())
                            } else {
                                href.clone()
                            };
                            let resolved_href = self.normalize_address_target(&pre_resolved);
                            for (row_idx, r_rect) in row_rects.into_iter().enumerate() {
                                let hit_rect = r_rect.expand2(Vec2::new(2.0_f32, 1.5_f32));
                                let hit_resp = ui.interact(
                                    hit_rect,
                                    response.id.with(("inline_link_hit", link_idx, row_idx)),
                                    Sense::click(),
                                );
                                if hit_resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    if !resolved_href.is_empty() {
                                        self.status_toast = format!("🔗 {}", resolved_href);
                                    }
                                    ui.painter().rect_filled(
                                        hit_rect,
                                        Rounding::same(3.0_f32),
                                        Color32::from_rgba_unmultiplied(
                                            self.theme.link_color.r(),
                                            self.theme.link_color.g(),
                                            self.theme.link_color.b(),
                                            26,
                                        ),
                                    );
                                }
                                if hit_resp.clicked() && !resolved_href.is_empty() {
                                    self.navigate_to(&resolved_href);
                                }
                                let menu_href = resolved_href.clone();
                                hit_resp.context_menu(|ui| {
                                    if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked()
                                        && !menu_href.is_empty()
                                    {
                                        self.pending_ctx_actions.push(
                                            DeferredUiAction::OpenLinkInNewTab(menu_href.clone()),
                                        );
                                        ui.close_menu();
                                    }
                                    if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() && !menu_href.is_empty()
                                    {
                                        self.pending_ctx_actions
                                            .push(DeferredUiAction::Navigate(menu_href.clone()));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                                        write_os_clipboard(ctx, &menu_href);
                                        self.status_toast =
                                            format!("📋 Copied link: {}", menu_href);
                                        ui.close_menu();
                                    }
                                });
                            }
                            link_idx += 1;
                        }
                    }
                }
            }
        }
        if response.secondary_clicked()
            || (response.hovered()
                && ctx.input(|i| i.pointer.secondary_pressed() || i.pointer.secondary_clicked()))
        {
            self.context_menu_fallback_text = fallback_text.to_string();
        }
        if !preserve {
            let cur = egui::text_selection::LabelSelectionState::load(ctx);
            if cur.has_selection() {
                self.saved_label_selection = Some(cur);
            }
        }
        response
    }

    pub fn print_current_page(&mut self) {
        if self.web_url_mode {
            let html_source = self
                .ensure_active_html_source()
                .map(|(h, _)| h)
                .unwrap_or_default();
            let title = self.current_page_title();
            self.print_studio
                .open_for_document(&title, &self.address_bar, None, &html_source);
            self.status_toast =
                format!("🖨 Opened SpaceBrowser Native Print Studio for '{}'", title);
            return;
        }
        let title = self.current_page_title();
        let ast_for_print = self.ast.as_ref().ok().or_else(|| {
            if !self.embedded_ide.last_valid_ast.children.is_empty() {
                Some(&self.embedded_ide.last_valid_ast)
            } else {
                None
            }
        });
        self.print_studio.open_for_document(
            &title,
            &self.address_bar,
            ast_for_print,
            &self.raw_sml,
        );
        self.status_toast = format!("🖨 Opened SpaceBrowser Native Print Studio for '{}'", title);
    }

    pub fn select_all_current_page(&mut self, ctx: &egui::Context) {
        if self.web_url_mode {
            if let Some(wv) = &self.active_webview {
                let _ = wv.evaluate_script(
                    "try { var r = document.createRange(); r.selectNodeContents(document.body); var s = window.getSelection(); s.removeAllRanges(); s.addRange(r); } catch(e) {}",
                );
            }
            if let Some((ref html, _)) = self.pending_html_for_ide {
                write_os_clipboard(ctx, html);
            }
            self.status_toast = "☑ Selected all webpage content".into();
            return;
        }

        // Send SelectAll event for any focused text widget or selectable label group, and copy full plain text
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Key {
                key: egui::Key::A,
                physical_key: Some(egui::Key::A),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            });
        });
        let plain = if let Ok(root) = &self.ast {
            Self::collect_node_readable_text(root)
        } else {
            self.raw_sml.clone()
        };
        if !plain.trim().is_empty() {
            write_os_clipboard(ctx, &plain);
        }
        self.status_toast = "☑ Selected all page text & copied to clipboard".into();
    }

    fn collect_node_readable_text(node: &SmlNode) -> String {
        let mut lines = Vec::new();
        Self::collect_node_readable_lines(node, &mut lines);
        lines.join("\n")
    }

    fn collect_node_readable_lines(node: &SmlNode, out: &mut Vec<String>) {
        if node.kind.starts_with('@') || node.bool_prop("hidden", false) {
            return;
        }
        if let Some(t) = &node.title {
            if !t.trim().is_empty() {
                out.push(t.trim().to_string());
            }
        }
        if let Some(hl) = node.raw_prop_clean("headline") {
            if !hl.trim().is_empty() {
                out.push(hl.trim().to_string());
            }
        }
        for b in &node.body_text {
            if !b.trim().is_empty() {
                out.push(b.trim().to_string());
            }
        }
        for c in &node.children {
            Self::collect_node_readable_lines(c, out);
        }
    }

    pub fn save_current_page_as(&mut self) {
        if self.web_url_mode {
            if let Some((html, _)) = self.ensure_active_html_source() {
                let start_dir = self.downloader.default_dir.clone();
                let bytes = html.into_bytes();
                let source_label = self.address_bar.clone();
                let stem = fallback_title_from_url(&self.address_bar)
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect::<String>();
                let suggested_name = format!("{}.html", stem.trim_matches('_'));
                let ctx = self.ui_ctx.clone();
                self.dialog_queue.spawn_dialog(ctx, move || {
                    rfd::FileDialog::new()
                        .set_directory(&start_dir)
                        .set_file_name(&suggested_name)
                        .save_file()
                        .map(|dest| BrowserDialogOutcome::SavePageBytesAs {
                            bytes,
                            source_label,
                            suggested_name,
                            dest,
                        })
                });
                return;
            }
        }
        self.save_current_sml();
    }

    fn flush_page_ctx_action(&mut self, ctx: &egui::Context) {
        let act = std::mem::replace(&mut self.pending_page_ctx_action, PageContextAction::None);
        match act {
            PageContextAction::None => {}
            PageContextAction::CopySelection => {
                let has_sel = self
                    .saved_label_selection
                    .as_ref()
                    .map(|s| s.has_selection())
                    .unwrap_or(false)
                    || egui::text_selection::LabelSelectionState::load(ctx).has_selection();
                if has_sel {
                    self.pending_copy_selection = true;
                    ctx.request_repaint();
                } else if !self.context_menu_fallback_text.trim().is_empty() {
                    write_os_clipboard(ctx, &self.context_menu_fallback_text);
                }
                self.status_toast = "📋 Copied selection to clipboard".into();
            }
            PageContextAction::CutSelection => {
                let has_sel = self
                    .saved_label_selection
                    .as_ref()
                    .map(|s| s.has_selection())
                    .unwrap_or(false)
                    || egui::text_selection::LabelSelectionState::load(ctx).has_selection();
                if has_sel {
                    self.pending_cut_selection = true;
                    ctx.request_repaint();
                } else if !self.context_menu_fallback_text.trim().is_empty() {
                    write_os_clipboard(ctx, &self.context_menu_fallback_text);
                }
                self.status_toast =
                    "✂ Copied selection (open ⊞ IDE or </> Studio to edit page source)".into();
            }
            PageContextAction::Print => {
                self.print_current_page();
            }
            PageContextAction::SaveAs => {
                self.save_current_page_as();
            }
            PageContextAction::Back => {
                self.navigate_back();
            }
            PageContextAction::Forward => {
                self.navigate_forward();
            }
            PageContextAction::Reload => {
                let cur = self.address_bar.clone();
                self.navigate_internal(&cur, false);
            }
            PageContextAction::SelectAllPage => {
                self.select_all_current_page(ctx);
            }
            PageContextAction::PasteIntoPage(clip) => {
                let first_line = clip.lines().next().unwrap_or("").trim().to_string();
                if first_line.starts_with("http://")
                    || first_line.starts_with("https://")
                    || first_line.starts_with("space://")
                    || first_line.starts_with("file://")
                {
                    self.address_bar = first_line;
                    self.status_toast =
                        "📋 Pasted URL into address bar — press Enter or click Go".into();
                } else if self.show_source_editor {
                    self.raw_sml.push('\n');
                    self.raw_sml.push_str(&clip);
                    self.status_toast = "📋 Appended clipboard text to Live SML Source".into();
                } else {
                    self.status_toast =
                        "📋 Text ready on clipboard (click inside any input box or open ⊞ IDE to paste)"
                            .into();
                }
            }
            PageContextAction::Toast(msg) => {
                self.status_toast = msg;
            }
        }
    }

    fn resolve_state_value(&self, raw: &str) -> String {
        let trimmed = raw.trim().trim_matches('"');
        if let Some(key) = trimmed.strip_prefix("@state.") {
            self.state
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.to_string())
        } else {
            trimmed.to_string()
        }
    }

    fn resolve_node_font(&self, node: &SmlNode, role_default: &str) -> String {
        if self.font_override != "auto" {
            return self.font_override.clone();
        }
        if let Some(f) = node.attr_or_prop("font") {
            let resolved = self.resolve_state_value(f);
            return normalize_font_name(&resolved).to_string();
        }
        role_default.to_string()
    }

    fn scaled(&self, base_pt: f32) -> f32 {
        (base_pt * self.zoom).clamp(8.0, 64.0)
    }

    fn styled_text(
        &self,
        text: impl Into<String>,
        font_name: &str,
        base_size: f32,
        color: Color32,
    ) -> RichText {
        let s = text.into();
        let mut rt = RichText::new(&s)
            .font(resolve_font_id(font_name, self.scaled(base_size)))
            .color(color);
        if !self.find_query.trim().is_empty()
            && s.to_ascii_lowercase()
                .contains(&self.find_query.trim().to_ascii_lowercase())
        {
            rt = rt.background_color(Color32::from_rgba_unmultiplied(250, 204, 21, 90));
        }
        rt
    }

    fn styled_node_text(
        &self,
        node: &SmlNode,
        text: impl Into<String>,
        font_name: &str,
        base_size: f32,
        color: Color32,
    ) -> RichText {
        let raw_s = text.into();
        let transformed = match node
            .raw_prop_clean("transform")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "uppercase" => raw_s.to_uppercase(),
            "lowercase" => raw_s.to_lowercase(),
            "capitalize" => raw_s
                .split_whitespace()
                .map(|w| {
                    let mut chars = w.chars();
                    match chars.next() {
                        Some(f) => format!("{}{}", f.to_uppercase(), chars.as_str()),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
            _ => raw_s,
        };
        let is_bold = node
            .raw_prop_clean("weight")
            .map(|w| {
                let wl = w.trim().to_ascii_lowercase();
                matches!(
                    wl.as_str(),
                    "bold" | "semibold" | "600" | "700" | "800" | "900" | "heavy" | "black"
                )
            })
            .unwrap_or(false)
            || node.bool_prop("bold", false)
            || matches!(
                node.kind.as_str(),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading" | "strong" | "b"
            );
        let mut rt = RichText::new(transformed)
            .font(resolve_font_id_with_weight(
                font_name,
                self.scaled(base_size),
                is_bold,
            ))
            .color(color);
        if is_bold {
            rt = rt.strong();
        }
        if node.bool_prop("italic", false) {
            rt = rt.italics();
        }
        if node.bool_prop("underline", false) {
            rt = rt.underline();
        }
        if node.bool_prop("strike", false) {
            rt = rt.strikethrough();
        }
        rt
    }

    pub fn resolve_node_link_color(&self, node: &SmlNode) -> Color32 {
        node.attr_or_prop("link_color")
            .map(|c| parse_sml_color(c, self.theme.link_color))
            .unwrap_or(self.theme.link_color)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn styled_node_aligned_job(
        &self,
        ui: &egui::Ui,
        node: &SmlNode,
        text: impl Into<String>,
        font_name: &str,
        base_size: f32,
        color: Color32,
        align_str: &str,
        wrap_width: f32,
        wrap_enabled: bool,
    ) -> Arc<egui::Galley> {
        let raw_s = text.into();
        let transform_kind = node
            .raw_prop_clean("transform")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let transform_str = |s: &str| -> String {
            match transform_kind.as_str() {
                "uppercase" => s.to_uppercase(),
                "lowercase" => s.to_lowercase(),
                "capitalize" => s
                    .split_whitespace()
                    .map(|w| {
                        let mut chars = w.chars();
                        match chars.next() {
                            Some(f) => format!("{}{}", f.to_uppercase(), chars.as_str()),
                            None => String::new(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => s.to_string(),
            }
        };
        let is_bold = node
            .raw_prop_clean("weight")
            .map(|w| {
                let wl = w.trim().to_ascii_lowercase();
                matches!(
                    wl.as_str(),
                    "bold" | "semibold" | "600" | "700" | "800" | "900" | "heavy" | "black"
                )
            })
            .unwrap_or(false)
            || node.bool_prop("bold", false)
            || matches!(
                node.kind.as_str(),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading" | "strong" | "b"
            );
        let link_color = self.resolve_node_link_color(node);
        let node_has_href = node
            .clean_prop("href")
            .filter(|h| !h.trim().is_empty())
            .is_some();
        let base_col = if node_has_href && node.attr_or_prop("color").is_none() {
            link_color
        } else {
            color
        };
        let node_italic = node.bool_prop("italic", false);
        let node_underline = node.bool_prop("underline", false);
        let node_strike = node.bool_prop("strike", false);
        let node_sub = node.bool_prop("subscript", false);
        let node_sup = node.bool_prop("superscript", false);

        let mut job = egui::text::LayoutJob::default();
        for run in crate::parser::parse_inline_rich_text(&raw_s) {
            let ts = transform_str(&run.text);
            if ts.is_empty() {
                continue;
            }
            let r_bold = is_bold || run.bold;
            let r_italic = node_italic || run.italic;
            let r_is_link = run.href.is_some();
            let r_underline = node_underline || node_has_href || run.underline || r_is_link;
            let r_sub = node_sub || run.subscript;
            let r_sup = node_sup || run.superscript;
            let r_font_name = run.font.as_deref().unwrap_or(font_name);
            let mut r_sz = (run.size.unwrap_or(base_size) * self.zoom).max(8.0);
            let r_valign = if r_sub {
                r_sz = (r_sz * 0.72_f32).max(8.0);
                egui::Align::BOTTOM
            } else if r_sup {
                r_sz = (r_sz * 0.72_f32).max(8.0);
                egui::Align::TOP
            } else {
                egui::Align::Center
            };
            let r_col = if r_is_link {
                run.color
                    .as_deref()
                    .map(|c| parse_sml_color(c, link_color))
                    .unwrap_or(link_color)
            } else {
                run.color
                    .as_deref()
                    .map(|c| parse_sml_color(c, base_col))
                    .unwrap_or(base_col)
            };
            let mut fmt = egui::TextFormat {
                font_id: resolve_font_id_with_weight(r_font_name, r_sz, r_bold),
                color: r_col,
                italics: r_italic,
                valign: r_valign,
                ..Default::default()
            };
            if r_underline {
                fmt.underline = Stroke::new(1.0_f32, r_col);
            }
            if node_strike {
                fmt.strikethrough = Stroke::new(1.0_f32, r_col);
            }
            job.append(&ts, 0.0, fmt);
        }
        match align_str.trim().to_ascii_lowercase().as_str() {
            "center" | "centre" => {
                job.halign = egui::Align::Center;
                job.justify = false;
            }
            "right" => {
                job.halign = egui::Align::Max;
                job.justify = false;
            }
            "justify" | "justified" => {
                job.halign = egui::Align::Min;
                job.justify = true;
            }
            _ => {
                job.halign = egui::Align::Min;
                job.justify = false;
            }
        }
        job.wrap.max_width = if wrap_enabled {
            wrap_width.max(24.0)
        } else {
            f32::INFINITY
        };
        ui.fonts(|f| f.layout_job(job))
    }

    pub fn compute_rollover_fill(
        base_fill: Color32,
        is_dark: bool,
        accent: Color32,
    ) -> (Color32, Color32) {
        if base_fill.a() < 12 {
            let hover_a = if is_dark { 48 } else { 36 };
            let active_a = if is_dark { 82 } else { 64 };
            return (
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), hover_a),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), active_a),
            );
        }
        let lum = (base_fill.r() as u32 * 299
            + base_fill.g() as u32 * 587
            + base_fill.b() as u32 * 114)
            / 1000;
        if lum > 205 {
            // Crisp darkened + accent-tinted rollover for light buttons (e.g. #f8f9fa)
            let blend = |ch: u8, acc: u8, drop: i32| -> u8 {
                let shifted = (ch as i32 - drop).clamp(0, 255) as u32;
                ((shifted * 85 + acc as u32 * 15) / 100) as u8
            };
            let hov = Color32::from_rgba_unmultiplied(
                blend(base_fill.r(), accent.r(), 16),
                blend(base_fill.g(), accent.g(), 14),
                blend(base_fill.b(), accent.b(), 10),
                base_fill.a().max(245),
            );
            let act = Color32::from_rgba_unmultiplied(
                blend(base_fill.r(), accent.r(), 28),
                blend(base_fill.g(), accent.g(), 26),
                blend(base_fill.b(), accent.b(), 20),
                255,
            );
            (hov, act)
        } else if base_fill.a() < 90 {
            // Translucent dark-glass button -> lift brightness + alpha on hover
            let lift = |c: u8, d: u8| c.saturating_add(d);
            let hov = Color32::from_rgba_unmultiplied(
                lift(base_fill.r(), 24),
                lift(base_fill.g(), 24),
                lift(base_fill.b(), 28),
                base_fill.a().saturating_add(36).max(60),
            );
            let act = Color32::from_rgba_unmultiplied(
                accent.r(),
                accent.g(),
                accent.b(),
                95,
            );
            (hov, act)
        } else {
            // Solid colored or dark button -> noticeably brighten on hover, deepen on press
            let hov = Color32::from_rgba_unmultiplied(
                base_fill.r().saturating_add(28),
                base_fill.g().saturating_add(28),
                base_fill.b().saturating_add(28),
                base_fill.a().max(235),
            );
            let act = Color32::from_rgba_unmultiplied(
                base_fill.r().saturating_sub(20),
                base_fill.g().saturating_sub(20),
                base_fill.b().saturating_sub(20),
                255,
            );
            (hov, act)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_rollover_button(
        &self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: Option<&SmlNode>,
        label: impl Into<String>,
        font_name: &str,
        font_size: f32,
        force_strong: bool,
        base_fill: Color32,
        base_fg: Color32,
        border_w: f32,
        border_col: Color32,
        radius: f32,
        min_size: Vec2,
    ) -> egui::Response {
        let raw_s = label.into();
        let transformed = if let Some(n) = node {
            match n
                .raw_prop_clean("transform")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "uppercase" => raw_s.to_uppercase(),
                "lowercase" => raw_s.to_lowercase(),
                "capitalize" => raw_s
                    .split_whitespace()
                    .map(|w| {
                        let mut chars = w.chars();
                        match chars.next() {
                            Some(f) => format!("{}{}", f.to_uppercase(), chars.as_str()),
                            None => String::new(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => raw_s,
            }
        } else {
            raw_s
        };

        let (auto_hover_fill, auto_active_fill) =
            Self::compute_rollover_fill(base_fill, self.theme.is_dark, self.theme.accent);
        let hover_fill = node
            .and_then(|n| n.attr_or_prop("hover_background"))
            .map(|hb| parse_sml_color(hb, auto_hover_fill))
            .unwrap_or(auto_hover_fill);
        let hover_fg = node
            .and_then(|n| n.attr_or_prop("hover_color"))
            .map(|hc| parse_sml_color(hc, base_fg))
            .unwrap_or(base_fg);
        let active_fill = node
            .and_then(|n| {
                n.attr_or_prop("active_background")
                    .or_else(|| n.attr_or_prop("selected_background"))
            })
            .map(|ab| parse_sml_color(ab, auto_active_fill))
            .unwrap_or(auto_active_fill);
        let active_fg = node
            .and_then(|n| {
                n.attr_or_prop("active_color")
                    .or_else(|| n.attr_or_prop("selected_color"))
            })
            .map(|ac| parse_sml_color(ac, hover_fg))
            .unwrap_or(hover_fg);
        let hover_border_col = if border_w > 0.0_f32 {
            Color32::from_rgba_unmultiplied(
                ((border_col.r() as u16 + self.theme.accent.r() as u16) / 2) as u8,
                ((border_col.g() as u16 + self.theme.accent.g() as u16) / 2) as u8,
                ((border_col.b() as u16 + self.theme.accent.b() as u16) / 2) as u8,
                235,
            )
        } else {
            Color32::from_rgba_unmultiplied(
                self.theme.accent.r(),
                self.theme.accent.g(),
                self.theme.accent.b(),
                180,
            )
        };

        // Leave `RichText` without `.color(...)` so `egui::Button` natively applies
        // `inactive.fg_stroke.color` vs `hovered.fg_stroke.color` on the exact frame of rollover!
        let is_bold = force_strong
            || node
                .map(|n| {
                    n.bool_prop("bold", false)
                        || n.raw_prop_clean("weight")
                            .map(|w| {
                                let wl = w.trim().to_ascii_lowercase();
                                wl == "bold" || wl == "600" || wl == "700" || wl == "800" || wl == "900"
                            })
                            .unwrap_or(false)
                })
                .unwrap_or(false);
        let mut rt = RichText::new(&transformed).font(resolve_font_id_with_weight(
            font_name,
            self.scaled(font_size),
            is_bold,
        ));
        if is_bold {
            rt = rt.strong();
        }
        if let Some(n) = node {
            if n.bool_prop("italic", false) {
                rt = rt.italics();
            }
            if n.bool_prop("underline", false) {
                rt = rt.underline();
            }
            if n.bool_prop("strike", false) {
                rt = rt.strikethrough();
            }
        }
        if !self.find_query.trim().is_empty()
            && transformed
                .to_ascii_lowercase()
                .contains(&self.find_query.trim().to_ascii_lowercase())
        {
            rt = rt.background_color(Color32::from_rgba_unmultiplied(250, 204, 21, 90));
        }

        let prev_widgets = ui.visuals().widgets.clone();
        {
            let wv = &mut ui.visuals_mut().widgets;
            wv.inactive.bg_fill = base_fill;
            wv.inactive.weak_bg_fill = base_fill;
            wv.inactive.bg_stroke = Stroke::new(border_w, border_col);
            wv.inactive.fg_stroke = Stroke::new(1.0_f32, base_fg);
            wv.inactive.rounding = Rounding::same(radius);

            wv.hovered.bg_fill = hover_fill;
            wv.hovered.weak_bg_fill = hover_fill;
            wv.hovered.bg_stroke = Stroke::new(border_w.max(1.4_f32), hover_border_col);
            wv.hovered.fg_stroke = Stroke::new(1.2_f32, hover_fg);
            wv.hovered.rounding = Rounding::same(radius);
            wv.hovered.expansion = 1.5_f32;

            wv.active.bg_fill = active_fill;
            wv.active.weak_bg_fill = active_fill;
            wv.active.bg_stroke = Stroke::new(border_w.max(1.6_f32), self.theme.accent);
            wv.active.fg_stroke = Stroke::new(1.2_f32, active_fg);
            wv.active.rounding = Rounding::same(radius);
            wv.active.expansion = 0.5_f32;
        }
        let avail_btn_w = ui.available_width();
        let max_btn_w = ui.max_rect().width().max(48.0_f32);
        let btn_wrap = if transformed.chars().count() > 36
            && avail_btn_w >= 160.0_f32
            && (transformed.chars().count() as f32 * font_size * 0.56_f32 + 24.0_f32) > max_btn_w
        {
            TextWrapMode::Wrap
        } else {
            TextWrapMode::Extend
        };
        let clamped_min = Vec2::new(min_size.x.min(max_btn_w), min_size.y);
        let resp = ui.add(
            egui::Button::new(rt)
                .rounding(Rounding::same(radius))
                .min_size(clamped_min)
                .wrap_mode(btn_wrap),
        );
        ui.visuals_mut().widgets = prev_widgets;

        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }

    fn toggle_page_theme_mode(&mut self) {
        if let Ok(mut root) = self.ast.clone() {
            let next_light = self.theme.is_dark;
            if let Some(theme_node) = root.children.iter_mut().find(|c| c.kind == "@theme") {
                theme_node.set_prop_clean("mode", if next_light { "light" } else { "dark" });
                theme_node.props.retain(|k, _| {
                    !matches!(
                        k.as_str(),
                        "background" | "surface" | "text_primary" | "text_muted" | "border"
                    )
                });
            } else {
                let mut t = SmlNode {
                    kind: "@theme".to_string(),
                    ..Default::default()
                };
                t.set_prop_clean("mode", if next_light { "light" } else { "dark" });
                root.children.insert(0, t);
            }
            self.raw_sml = root.to_sml_string();
            self.theme = SpaceTheme::from_ast(&root);
            self.ast = Ok(root);
        } else {
            self.theme.is_dark = !self.theme.is_dark;
        }
    }

    fn resolve_local_path(&self, raw_input: &str) -> PathBuf {
        let mut s = raw_input
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();

        if let Some(rest) = s.strip_prefix("file://localhost") {
            s = rest.to_string();
        } else if let Some(rest) = s.strip_prefix("file://") {
            s = rest.to_string();
        }

        s = s.replace("%20", " ");
        let home = std::env::var("HOME").unwrap_or_else(|_| "/Users/annesaxon".to_string());

        let base_candidate = if s == "~" {
            PathBuf::from(&home)
        } else if let Some(stripped) = s.strip_prefix("~/") {
            PathBuf::from(&home).join(stripped)
        } else if let Some(stripped) = s.strip_prefix("Desktop/") {
            PathBuf::from(&home).join("Desktop").join(stripped)
        } else {
            let p = Path::new(&s);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                let rel = self.current_base_dir.join(p);
                let proj_rel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p);
                let dl_rel = PathBuf::from(&home).join("Downloads").join(p);
                if rel.exists() {
                    rel
                } else if proj_rel.exists() {
                    proj_rel
                } else if let Some(exe_cand) = std::env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(|d| d.to_path_buf()))
                    .and_then(|exe_dir| {
                        [
                            exe_dir.join(p),
                            exe_dir.join("../Resources").join(p),
                            exe_dir.join("../../..").join(p),
                        ]
                        .into_iter()
                        .find(|c| c.exists())
                    })
                {
                    exe_cand
                } else if dl_rel.exists() {
                    dl_rel
                } else {
                    PathBuf::from(&home).join("Desktop").join(p)
                }
            }
        };

        if base_candidate.exists() {
            if let Some(localized) = i18n::resolve_localized_local_path(&base_candidate) {
                return localized;
            }
            return base_candidate;
        }
        for ext in [
            ".txt",
            ".space",
            ".space.txt",
            ".sml",
            ".md",
            ".sml.md",
            ".space.md",
            ".html",
            ".htm",
        ] {
            let candidate = PathBuf::from(format!("{}{}", base_candidate.display(), ext));
            if candidate.exists() {
                return candidate;
            }
        }

        base_candidate
    }

    fn resolve_media_src(&self, raw_src: &str) -> String {
        let clean = raw_src.trim().trim_matches('"').trim_matches('\'');
        if clean.is_empty() {
            return String::new();
        }
        if let Some(stripped) = clean.strip_prefix("file://") {
            if let Ok(u) = Url::parse(clean) {
                if let Ok(p) = u.to_file_path() {
                    return p.display().to_string();
                }
            }
            return stripped.to_string();
        }
        if clean.starts_with('/') && Path::new(clean).exists() {
            return clean.to_string();
        }
        if clean.starts_with("media/") {
            let local = self.resolve_local_path(clean);
            if local.is_file() {
                return local.display().to_string();
            }
        }
        resolve_url_against_base(clean, self.current_base_url.as_ref())
    }

    fn resolve_chrome_banner_src(&self, raw_src: &str) -> String {
        let clean = raw_src.trim().trim_matches('"').trim_matches('\'');
        if clean.is_empty() {
            return String::new();
        }
        if !clean.starts_with("http://")
            && !clean.starts_with("https://")
            && !clean.starts_with("data:")
            && !clean.starts_with("file://")
        {
            let local = self.resolve_local_path(clean);
            if local.exists() {
                return local.display().to_string();
            }
            let manifest_local = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(clean);
            if manifest_local.exists() {
                return manifest_local.display().to_string();
            }
        }
        self.resolve_media_src(clean)
    }

    fn normalize_address_target(&self, raw_target: &str) -> String {
        let trimmed = raw_target
            .trim()
            .trim_matches('"')
            .trim_matches('\'');
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.contains("://")
            || trimmed.starts_with('~')
            || trimmed.starts_with("data:")
            || trimmed.starts_with("mailto:")
        {
            return trimmed.to_string();
        }

        if trimmed.starts_with('/') {
            if Path::new(trimmed).exists() {
                return trimmed.to_string();
            }
            if let Some(base) = &self.current_base_url {
                if matches!(base.scheme(), "http" | "https") {
                    if let Ok(joined) = base.join(trimmed) {
                        return joined.to_string();
                    }
                }
            }
            return trimmed.to_string();
        }

        let first_seg = trimmed.split(&['/', '?', '#'][..]).next().unwrap_or("");
        let first_seg_lower = first_seg.to_ascii_lowercase();
        let is_localhost_seg =
            first_seg_lower == "localhost" || first_seg_lower.starts_with("localhost:");
        let is_bare_page_filename = !trimmed.contains('/')
            && (is_space_document_url_or_name(first_seg)
                || first_seg_lower.ends_with(".html")
                || first_seg_lower.ends_with(".htm")
                || first_seg_lower.ends_with(".php"));

        // Check if a relative link should resolve against the active remote web/space page's base URL
        if let Some(base) = &self.current_base_url {
            if matches!(base.scheme(), "http" | "https")
                && (trimmed.starts_with("./")
                    || trimmed.starts_with("../")
                    || (!first_seg.contains('.') && !is_localhost_seg)
                    || is_bare_page_filename)
            {
                if let Ok(joined) = base.join(trimmed) {
                    return joined.to_string();
                }
            }
        }

        // If it exists locally on disk, keep as local file
        if self.resolve_local_path(trimmed).exists() {
            return trimmed.to_string();
        }

        if !trimmed.contains(' ') && is_localhost_seg {
            return format!("http://{}", trimmed);
        }

        // Route bare `.space` mesh domains (e.g. `mygame.space` or `node.space/dashboard.space`) over `http://`
        // so the `.space` Mesh Interceptor resolves them via `P2pDnsNode` instead of local filesystem!
        if !trimmed.contains(' ')
            && !trimmed.starts_with("./")
            && !trimmed.starts_with("../")
            && is_mesh_space_host(first_seg)
            && !matches!(
                first_seg_lower.as_str(),
                "reference.space" | "space_sml_website.space"
            )
        {
            return format!("http://{}", trimmed);
        }

        // If user typed or pasted a domain or domain/path (including `yoursite.com/page.space`), prepend `https://`
        if !trimmed.contains(' ')
            && (trimmed.starts_with("www.")
                || (!trimmed.starts_with("./")
                    && !trimmed.starts_with("../")
                    && trimmed.contains('/')
                    && first_seg.contains('.'))
                || (trimmed.contains('.')
                    && !trimmed.ends_with(".space")
                    && !trimmed.ends_with(".sml")
                    && !trimmed.ends_with(".txt")
                    && !trimmed.ends_with(".md")))
        {
            return format!("https://{}", trimmed);
        }

        trimmed.to_string()
    }

    pub fn decode_renderable_http_document(
        request_url: &str,
        final_url: &str,
        content_type: &str,
        content_disp: &str,
        bytes: &[u8],
    ) -> Option<String> {
        let ct = content_type.to_ascii_lowercase();
        let cd = content_disp.to_ascii_lowercase();

        let is_space_target = is_space_document_url_or_name(request_url)
            || is_space_document_url_or_name(final_url)
            || is_space_document_url_or_name(content_disp)
            || ct.contains("space")
            || ct.contains("sml");

        let is_web_text_mime = ct.starts_with("text/")
            || ct.contains("html")
            || ct.contains("xml")
            || ct.contains("json")
            || ct.contains("javascript");

        // Decode UTF-16 LE / BE if saved with a BOM
        if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
            let u16s: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let decoded = String::from_utf16_lossy(&u16s)
                .trim_start_matches('\u{feff}')
                .to_string();
            if is_space_target || looks_like_sml_document(&decoded) || looks_like_html(&decoded) {
                return Some(decoded);
            }
        } else if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
            let u16s: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            let decoded = String::from_utf16_lossy(&u16s)
                .trim_start_matches('\u{feff}')
                .to_string();
            if is_space_target || looks_like_sml_document(&decoded) || looks_like_html(&decoded) {
                return Some(decoded);
            }
        }

        // Guard against binary files (ZIP, PDF, audio, images, executables) containing NUL bytes
        let probe_len = bytes.len().min(4096);
        if bytes[..probe_len].contains(&0) {
            return None;
        }

        let decoded = match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) if is_space_target || is_web_text_mime => String::from_utf8_lossy(bytes)
                .trim_start_matches('\u{feff}')
                .to_string(),
            Err(_) => return None,
        };

        // Always render `.space` / `.sml` documents in SpaceBrowser even if the web host sends
        // `Content-Type: application/octet-stream` or `Content-Disposition: attachment`!
        if is_space_target || looks_like_sml_document(&decoded) {
            return Some(decoded);
        }

        if !cd.contains("attachment") && (is_web_text_mime || looks_like_html(&decoded)) {
            return Some(decoded);
        }

        None
    }

    fn play_ambient(&mut self) {
        if !self.ambient_active {
            if let Some(sink) = &self.ambient_sink {
                sink.stop();
            }
            return;
        }

        let candidate = self.resolve_local_path(&self.ambient_src);
        if let Ok(file) = File::open(&candidate) {
            if let Ok(source) = Decoder::new(BufReader::new(file)) {
                if let Some(sink) = &self.ambient_sink {
                    sink.stop();
                    sink.append(source.repeat_infinite());
                    sink.set_volume(self.ambient_volume.clamp(0.0_f32, 1.0_f32));
                    self.status_toast =
                        format!("🎵 Playing ambient drone: {}", candidate.display());
                }
            }
        }
    }

    fn toggle_track(&mut self, track_title: &str, track_src: &str) {
        let same_track =
            self.active_track_title == track_title && self.active_track_src == track_src;
        self.active_track_title = track_title.to_string();
        self.active_track_src = track_src.to_string();

        if same_track {
            if let Some(sink) = &self.track_sink {
                if !sink.empty() && self.is_playing {
                    sink.pause();
                    self.is_playing = false;
                    self.status_toast = format!("⏸ Paused track: {}", track_title);
                    return;
                } else if !sink.empty() && !self.is_playing {
                    sink.play();
                    self.is_playing = true;
                    self.status_toast = format!("▶ Resumed track: {}", track_title);
                    return;
                }
            }
        }

        let candidate = self.resolve_local_path(track_src);

        match File::open(&candidate) {
            Ok(file) => match Decoder::new(BufReader::new(file)) {
                Ok(source) => {
                    if let Some(sink) = &self.track_sink {
                        sink.stop();
                        sink.append(source);
                        sink.set_volume(0.85);
                        sink.play();
                        self.is_playing = true;
                        self.status_toast = format!("▶ Playing: {}", candidate.display());
                    }
                }
                Err(e) => {
                    self.status_toast = format!("✖ Audio decode error: {}", e);
                }
            },
            Err(_) => {
                self.is_playing = if same_track { !self.is_playing } else { true };
                self.status_toast = format!(
                    "ℹ Visualizer mode for '{}' (place audio at '{}')",
                    track_title,
                    candidate.display()
                );
            }
        }
    }

    fn reparse(&mut self) {
        self.desired_scroll_offset_y = Some(0.0_f32);
        self.video_manager.pause_all();
        self.video_manager.clear();
        if let Some(sink) = &self.track_sink {
            sink.stop();
        }
        self.is_playing = false;
        let cleaned = strip_optional_markdown_fence(&self.raw_sml).to_string();
        if looks_like_html(&cleaned) {
            let base_str = self
                .current_base_url
                .as_ref()
                .map(|u| u.as_str().to_string());
            let label = self.address_bar.clone();
            self.pending_html_for_ide = Some((cleaned, base_str));
            self.pending_external_url = Some(label.clone());
            self.raw_sml = Self::build_non_sml_html_notice_sml(&label);
            self.status_toast =
                "ℹ HTML document detected — open in your Web Browser or recode simple HTML in SpaceIDE".into();
        } else {
            self.raw_sml = cleaned;
        }
        self.sync_page_content(&self.raw_sml);

        let mut parser = SmlParser::new(&self.raw_sml);
        self.ast = match parser.parse_document() {
            Ok(root) => Ok(root),
            Err(strict_err) => {
                let mut lossy_parser = SmlParser::new(&self.raw_sml);
                let (recovered, warnings) = lossy_parser.parse_document_lossy();
                if !recovered.children.is_empty()
                    || !recovered.body_text.is_empty()
                    || !recovered.props.is_empty()
                    || !recovered.attrs.is_empty()
                {
                    self.status_toast = format!(
                        "⚠ Rendered webpage with SML error recovery ({} warning(s): {})",
                        warnings.len().max(1),
                        strict_err
                    );
                    Ok(recovered)
                } else {
                    Err(strict_err)
                }
            }
        };
        self.sql_table_cache.clear();
        if let Ok(root) = &mut self.ast {
            if let Some(meta) = root.children.iter().find(|c| c.kind == "@meta") {
                if let Some(base_prop) = meta.raw_prop_clean("base") {
                    if let Ok(parsed_url) = Url::parse(&base_prop) {
                        self.current_base_url = Some(parsed_url);
                    }
                }
            }
            if let Err(err) = crate::theme::apply_sml_stylesheet(
                root,
                self.current_base_url.as_ref(),
                None,
            ) {
                self.status_toast = format!("⚠ {}", err);
            }
            let old_bg = self.theme.background;
            let old_surface = self.theme.surface;
            self.theme = SpaceTheme::from_ast(root);
            self.scm_registry = crate::scm::ScmRegistry::load_from_ast(
                root,
                Some(self.current_base_dir.as_path()),
            );
            if self.pending_page_turn_hint.is_some()
                || self.scm_registry.has_page_turn_module()
            {
                let (dur, is_prev) = self
                    .pending_page_turn_hint
                    .take()
                    .unwrap_or((0.68_f32, false));
                self.page_turn_anim = Some((None, dur, is_prev, old_bg, old_surface));
            }
            self.state = extract_state(root);
            if let Some((u, p)) = &self.pending_autofill {
                autofill_sml_state(&mut self.state, u, p);
            }
            self.initial_state = self.state.clone();
            if let Some(amb) = root.children.iter().find(|c| c.kind == "@ambient") {
                if let Some(vol) = amb.f32_prop("volume") {
                    self.ambient_volume = vol.clamp(0.0_f32, 1.0_f32);
                }
                if let Some(src) = amb.attr_or_prop("src") {
                    self.ambient_src = src.trim_matches('"').to_string();
                    self.play_ambient();
                }
            } else {
                if let Some(sink) = &self.ambient_sink {
                    sink.stop();
                }
                self.ambient_active = false;
                self.ambient_src.clear();
            }
        }
        self.apply_chrome_page_theme_override_if_enabled();
    }

    fn push_history(&mut self, addr: &str) {
        if self.history.get(self.history_pos).map(|s| s.as_str()) == Some(addr) {
            return;
        }
        if self.history_pos + 1 < self.history.len() {
            self.history.truncate(self.history_pos + 1);
        }
        self.history.push(addr.to_string());
        self.history_pos = self.history.len() - 1;
    }

    fn navigate_back(&mut self) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            let target = self.history[self.history_pos].clone();
            self.navigate_internal(&target, false);
        }
    }

    fn navigate_forward(&mut self) {
        if self.history_pos + 1 < self.history.len() {
            self.history_pos += 1;
            let target = self.history[self.history_pos].clone();
            self.navigate_internal(&target, false);
        }
    }

    fn start_download_default(
        &mut self,
        ctx: &egui::Context,
        raw_url: &str,
        suggested_name: Option<&str>,
    ) {
        let resolved = self.resolve_media_src(raw_url);
        if resolved.is_empty() {
            return;
        }
        let local_fb = if !resolved.starts_with("http://") && !resolved.starts_with("https://") {
            Some(self.resolve_local_path(&resolved))
        } else {
            None
        };
        let dest = self.downloader.download_to_default_dir(
            ctx,
            &resolved,
            suggested_name,
            local_fb,
        );
        self.show_downloads_panel = true;
        self.status_toast = format!("⬇ Downloading to {}", dest.display());
    }

    fn start_download_save_as(
        &mut self,
        ctx: &egui::Context,
        raw_url: &str,
        suggested_name: Option<&str>,
    ) {
        let resolved = self.resolve_media_src(raw_url);
        if resolved.is_empty() {
            return;
        }
        let local_fb = if !resolved.starts_with("http://") && !resolved.starts_with("https://") {
            Some(self.resolve_local_path(&resolved))
        } else {
            None
        };
        let fname = suggested_name
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| infer_filename_from_url(&resolved));
        let start_dir = self.downloader.default_dir.clone();
        self.dialog_queue
            .spawn_dialog(Some(ctx.clone()), move || {
                rfd::FileDialog::new()
                    .set_directory(&start_dir)
                    .set_file_name(&fname)
                    .save_file()
                    .map(|dest| BrowserDialogOutcome::DownloadSaveAs {
                        source: resolved,
                        dest,
                        local_fallback: local_fb,
                    })
            });
    }

    fn flush_deferred_actions(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.pending_ctx_actions);
        for act in actions {
            match act {
                DeferredUiAction::Navigate(target) => {
                    self.navigate_to(&target);
                }
                DeferredUiAction::OpenLinkInNewTab(target) => {
                    self.open_link_in_new_tab(&target);
                }
                DeferredUiAction::DownloadDefault {
                    url,
                    suggested_name,
                } => {
                    self.start_download_default(ctx, &url, suggested_name.as_deref());
                }
                DeferredUiAction::DownloadSaveAs {
                    url,
                    suggested_name,
                } => {
                    self.start_download_save_as(ctx, &url, suggested_name.as_deref());
                }
            }
        }
        self.sync_active_tab_snapshot();
    }

    fn request_anchor_scroll(&mut self, target: impl Into<String>) {
        let s = target.into();
        if !s.trim().is_empty() {
            self.pending_anchor_scroll = Some(s);
            self.pending_anchor_passes = 2;
        }
    }

    fn is_section_jump_state_key(key: &str) -> bool {
        matches!(
            key,
            "view_mode"
                | "section_filter"
                | "cat"
                | "tab"
                | "active_category"
                | "active_tab"
                | "ref_section"
        )
    }

    fn map_anchor_to_state_filter(clean_hash: &str) -> String {
        match clean_hash.to_ascii_lowercase().as_str() {
            "overview"
            | "all"
            | "top"
            | "home"
            | "showcase"
            | "audio_bus"
            | "state_deck"
            | "code_compare"
            | "sql_telemetry"
            | "starship_bridge"
            | "observatory_plates"
            | "webring_portals" => "all".to_string(),
            "cinema" | "video" => "cinema".to_string(),
            "lab" | "stardust" | "split" => "lab".to_string(),
            "code" | "html" | "compare" => "code".to_string(),
            "spacebrowser" | "browser" => "browser".to_string(),
            "spaceide" | "ide" => "ide".to_string(),
            "spacemint" | "mint" | "linux" => "spacemint".to_string(),
            "syntax" | "fonts" | "template" | "spec" => "spec".to_string(),
            "downloads" | "download" => "downloads".to_string(),
            other => other.to_string(),
        }
    }

    fn slugify_anchor_token(raw: &str) -> String {
        let mut out = String::new();
        let mut prev_sep = false;
        for ch in raw.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_sep = false;
            } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !out.is_empty() && !prev_sep
            {
                out.push('-');
                prev_sep = true;
            }
        }
        out.trim_matches('-').to_string()
    }

    fn node_contains_state_filter_controls(node: &SmlNode) -> bool {
        if matches!(node.kind.as_str(), "button" | "nav_link" | "link" | "a") {
            if let Some(set_expr) = node.raw_prop_clean("set") {
                for pair in set_expr.split(';') {
                    if let Some((k, _)) = pair.split_once('=') {
                        let clean_k = k.trim().strip_prefix("@state.").unwrap_or(k.trim());
                        if Self::is_section_jump_state_key(clean_k) {
                            return true;
                        }
                    }
                }
            }
            if let Some(act_expr) = node.raw_prop_clean("action") {
                let act = act_expr.trim();
                if matches!(act, "set_stage" | "set_bio" | "set_music" | "set_gallery") {
                    return true;
                }
                if let Some((k, _)) = act.split_once('=') {
                    let clean_k = k.trim().strip_prefix("@state.").unwrap_or(k.trim());
                    if Self::is_section_jump_state_key(clean_k) {
                        return true;
                    }
                }
            }
        }
        node.children
            .iter()
            .any(Self::node_contains_state_filter_controls)
    }

    fn visible_if_mentions_value(vis_expr: &str, target_val: &str) -> bool {
        let tv = target_val.trim().trim_matches('"').trim_matches('\'');
        if tv.is_empty() || tv.eq_ignore_ascii_case("all") {
            return false;
        }
        for or_part in vis_expr.split("||") {
            for clause in or_part.split("&&") {
                if let Some((_, rhs)) = clause.split_once("==") {
                    let clean_rhs = rhs.trim().trim_matches('"').trim_matches('\'');
                    if clean_rhs.eq_ignore_ascii_case(tv) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn node_matches_anchor(node: &SmlNode, anchor: &str) -> bool {
        let target = anchor.trim().trim_start_matches('#');
        if target.is_empty() {
            return false;
        }
        if let Some(id_val) = node.raw_prop_clean("id") {
            if id_val.trim().eq_ignore_ascii_case(target) {
                return true;
            }
        }
        if let Some(name_val) = node.raw_prop_clean("name") {
            if name_val.trim().eq_ignore_ascii_case(target) {
                return true;
            }
        }
        if matches!(
            node.kind.as_str(),
            "hero"
                | "panel"
                | "card"
                | "section"
                | "article"
                | "video"
                | "gallery"
                | "deck"
                | "sql_table"
                | "table"
                | "portals"
                | "guestbook"
                | "image_map"
                | "map_image"
                | "mapped_image"
                | "h1"
                | "h2"
                | "h3"
                | "heading"
        ) {
            let target_slug = Self::slugify_anchor_token(target);
            if let Some(title) = &node.title {
                let title_slug = Self::slugify_anchor_token(title);
                if !target_slug.is_empty()
                    && (title_slug == target_slug
                        || title_slug.starts_with(&format!("{}-", target_slug)))
                {
                    return true;
                }
            }
            // Skip Hero/header panels that themselves host the top section-filter buttons so
            // clicking any top showcase button smoothly moves DOWN past the Hero panel!
            if !Self::node_contains_state_filter_controls(node) {
                let lower_target = target.to_ascii_lowercase();
                if matches!(lower_target.as_str(), "all" | "overview" | "showcase")
                    && matches!(
                        node.kind.as_str(),
                        "panel"
                            | "card"
                            | "section"
                            | "article"
                            | "video"
                            | "gallery"
                            | "deck"
                            | "sql_table"
                            | "table"
                            | "portals"
                            | "guestbook"
                            | "image_map"
                            | "map_image"
                            | "mapped_image"
                    )
                {
                    return true;
                }
                if matches!(
                    lower_target.as_str(),
                    "bridge" | "cockpit" | "starship" | "image_map" | "map"
                ) && matches!(
                    node.kind.as_str(),
                    "image_map" | "map_image" | "mapped_image"
                ) {
                    return true;
                }
                if let Some(vis) = node.attr_or_prop("visible_if") {
                    if Self::visible_if_mentions_value(vis, target) {
                        return true;
                    }
                    let mapped_vis = Self::map_anchor_to_state_filter(target);
                    if Self::visible_if_mentions_value(vis, &mapped_vis) {
                        return true;
                    }
                }
                let combined_hdr = format!(
                    "{} {}",
                    node.title.as_deref().unwrap_or(""),
                    node.raw_prop_clean("headline").unwrap_or_default()
                )
                .to_ascii_lowercase();
                let mapped = Self::map_anchor_to_state_filter(target);
                match mapped.as_str() {
                    "cinema"
                        if node.kind == "video"
                            || combined_hdr.contains("galaxy rotating")
                            || combined_hdr.contains("cinema") =>
                    {
                        return true;
                    }
                    "lab"
                        if node.kind == "gallery"
                            || combined_hdr.contains("texture lab")
                            || combined_hdr.contains("stardust") =>
                    {
                        return true;
                    }
                    "code"
                        if combined_hdr.contains("space code")
                            || combined_hdr.contains("reactive @state") =>
                    {
                        return true;
                    }
                    "browser" if combined_hdr.contains("spacebrowser") => return true,
                    "ide" if combined_hdr.contains("spaceide") => return true,
                    "spacemint"
                        if combined_hdr.contains("space-mint")
                            || combined_hdr.contains("spacemint") =>
                    {
                        return true;
                    }
                    "spec"
                        if combined_hdr.contains("10 canonical sml fonts")
                            || combined_hdr.contains("global directives")
                            || combined_hdr.contains("cross-platform typography")
                            || combined_hdr.contains("sml syntax") =>
                    {
                        return true;
                    }
                    "downloads"
                        if combined_hdr.contains("direct binary package")
                            || combined_hdr.contains("downloads")
                            || node.children.iter().any(|c| c.kind == "download") =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }
        }
        false
    }

    fn apply_anchor_hash(&mut self, hash: &str) {
        let clean_hash = hash.trim();
        if clean_hash.contains('=') {
            let mut scroll_target: Option<String> = None;
            for pair in clean_hash.split(';') {
                if let Some((k, v)) = pair.split_once('=') {
                    let key = k
                        .trim()
                        .strip_prefix("@state.")
                        .unwrap_or(k.trim())
                        .to_string();
                    let val = v.trim().trim_matches('"').to_string();
                    if Self::is_section_jump_state_key(&key) {
                        scroll_target = Some(val.clone());
                    }
                    self.state.insert(key.clone(), val.clone());
                    self.status_toast = format!("✔ Focused view: {} = {}", key, val);
                }
            }
            if let Some(st) = scroll_target {
                self.request_anchor_scroll(st);
            }
        } else if !clean_hash.is_empty() {
            // Map `#anchor` links to reactive @state filters if present AND scroll to the section
            let mapped_filter = Self::map_anchor_to_state_filter(clean_hash);
            if matches!(
                mapped_filter.as_str(),
                "all"
                    | "cinema"
                    | "lab"
                    | "code"
                    | "browser"
                    | "ide"
                    | "spacemint"
                    | "spec"
                    | "downloads"
            ) {
                for state_key in [
                    "view_mode",
                    "section_filter",
                    "cat",
                    "tab",
                    "active_category",
                    "active_tab",
                    "ref_section",
                ] {
                    if self.state.contains_key(state_key) {
                        self.state.insert(state_key.into(), mapped_filter.clone());
                    }
                }
            }
            self.request_anchor_scroll(clean_hash.to_string());
            self.status_toast = format!("⚓ Jumped to section: #{}", clean_hash);
        }
    }

    pub fn navigate_to(&mut self, target: &str) {
        self.navigate_internal(target, true);
    }

    fn navigate_internal(&mut self, target: &str, record_history: bool) {
        let normalized = self.normalize_address_target(target);
        if normalized.is_empty() {
            return;
        }

        // Support `#key=value` state hash links AND `#section` anchor links
        if let Some(hash) = normalized.strip_prefix('#') {
            self.apply_anchor_hash(hash);
            return;
        }

        // Also treat same-document `url#fragment` links as in-page anchor/state jumps
        if let Some((base_part, frag_part)) = normalized.split_once('#') {
            if !base_part.is_empty() {
                let curr_addr_base = self.address_bar.split('#').next().unwrap_or("").trim();
                let curr_url_base = self
                    .current_base_url
                    .as_ref()
                    .map(|u| u.as_str().split('#').next().unwrap_or(""))
                    .unwrap_or("");
                if (!curr_addr_base.is_empty() && base_part == curr_addr_base)
                    || (!curr_url_base.is_empty() && base_part == curr_url_base)
                {
                    self.apply_anchor_hash(frag_part);
                    return;
                }
            }
        }

        // Support `mailto:` email links directly in SpaceBrowser!
        if normalized.to_ascii_lowercase().starts_with("mailto:") {
            let _ = webbrowser::open(&normalized);
            self.status_toast = format!("✉ Opening email composer: {}", normalized);
            return;
        }

        // Auto-route downloadable binary/archive/audio/PDF links straight to the File Downloader!
        if is_likely_download_file_url(&normalized) {
            self.pending_ctx_actions
                .push(DeferredUiAction::DownloadDefault {
                    url: normalized,
                    suggested_name: None,
                });
            return;
        }

        self.webview_override_url = None;

        // Handle Offline Store-and-Forward Node Portal form submissions (`space://mesh.queue/submit?...`)
        if normalized.starts_with("space://mesh.queue/submit") {
            self.handle_mesh_portal_url_submission(&normalized);
            return;
        }

        self.address_bar = normalized.clone();
        if record_history {
            self.push_history(&normalized);
        }

        let target_mesh_domain = extract_mesh_domain_from_url(&normalized);
        let has_live_mesh_peer = target_mesh_domain
            .as_deref()
            .and_then(|d| self.dns_node.get_peer_record(d))
            .is_some();

        // Route standard web URLs (HTML, PHP, or missing .space/.sml extension on NON-.space domains) to WebView
        // (`spawn_background_html_fetch` automatically probes `index.space` / `index.sml` first via `candidate_paths`!)
        let path_part = normalized.split(&['?', '#'][..]).next().unwrap_or(&normalized);
        let lower_path = path_part.to_ascii_lowercase();
        let has_sml_ext = lower_path.ends_with(".space")
            || lower_path.ends_with(".sml")
            || lower_path.ends_with(".space.txt")
            || lower_path.ends_with(".sml.md")
            || lower_path.ends_with(".space.md");
        let is_legacy_ext = lower_path.ends_with(".html")
            || lower_path.ends_with(".htm")
            || lower_path.ends_with(".php");

        if (normalized.starts_with("http://") || normalized.starts_with("https://"))
            && target_mesh_domain.is_none()
            && !has_sml_ext
            && !Self::is_official_space_sml_root_or_index(&normalized)
            && !Self::is_reference_space_path(&normalized)
        {
            self.close_background_space_page();
            self.set_mesh_status(MeshStatus::StandardWeb);
            self.web_url_mode = true;
            self.active_nav_url = None;
            self.spawn_background_html_fetch(&normalized);
            self.status_toast = format!("🌐 Loading in WebView: {}", normalized);
            if let Some(wv) = &self.active_webview {
                let _ = wv.load_url(&normalized);
                self.webview_loaded_url = normalized;
            }
            self.sync_active_tab_snapshot();
            return;
        }

        if is_legacy_ext && target_mesh_domain.is_none() && !normalized.starts_with("space://") {
            let file_url = if normalized.starts_with("file://") {
                normalized.clone()
            } else {
                let p = self.resolve_local_path(&normalized);
                Url::from_file_path(&p)
                    .map(|u| u.to_string())
                    .unwrap_or_else(|_| format!("file://{}", p.display()))
            };
            self.close_background_space_page();
            self.set_mesh_status(MeshStatus::StandardWeb);
            self.web_url_mode = true;
            self.address_bar = file_url.clone();
            self.spawn_background_html_fetch(&file_url);
            self.status_toast = format!("🌐 Opened local HTML/PHP in WebView: {}", file_url);
            if let Some(wv) = &self.active_webview {
                let _ = wv.load_url(&file_url);
                self.webview_loaded_url = file_url;
            }
            self.sync_active_tab_snapshot();
            return;
        }

        // Native .space / .sml / Mesh Router mode — hide or drop WebView until resolved
        self.video_manager.pause_all();
        self.web_url_mode = false;
        self.webview_page_title = None;
        if let Some(wv) = &self.active_webview {
            let _ = wv.set_visible(false);
        }
        self.address_bar = normalized.clone();
        if record_history {
            self.push_history(&normalized);
        }

        if !has_live_mesh_peer {
            match normalized.as_str() {
                "space://anne.local/index.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_ANNE_SML.to_string();
                    self.status_toast = "Loaded built-in space: Anne's Lyric Study".into();
                    self.reparse();
                    return;
                }
                "space://home.space"
                | "space://home.space/"
                | "space://internet2.space"
                | "space://internet2.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let base_disk_p = self.current_base_dir.join("home.space");
                    let disk_p =
                        i18n::resolve_localized_local_path(&base_disk_p).unwrap_or(base_disk_p);
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| DEFAULT_SML.to_string());
                    self.status_toast =
                        "🛰 Loaded SpaceBrowser Home: Interactive Starship Bridge Command Deck"
                            .into();
                    self.reparse();
                    return;
                }
                "space://internet2.space/cinema.space"
                | "space://cinema.space"
                | "space://cinema.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let disk_p = self.current_base_dir.join("cinema.space");
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| INTERNET2_CINEMA_SML.to_string());
                    self.status_toast =
                        "🎬 Loaded Internet 2: 1080p Cinema & Stereo Sound Stage".into();
                    self.reparse();
                    return;
                }
                "space://internet2.space/stardust.space"
                | "space://stardust.space"
                | "space://stardust.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let disk_p = self.current_base_dir.join("stardust.space");
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| INTERNET2_STARDUST_SML.to_string());
                    self.status_toast =
                        "✨ Loaded Internet 2: Stardust Split-Lab, Animated GIFs & Observatory"
                            .into();
                    self.reparse();
                    return;
                }
                "space://internet2.space/code.space"
                | "space://code.space"
                | "space://code.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let disk_p = self.current_base_dir.join("code.space");
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| INTERNET2_CODE_SML.to_string());
                    self.status_toast =
                        "⚡ Loaded Internet 2: Why Space Code, Reactive @state & Live SQLite"
                            .into();
                    self.reparse();
                    return;
                }
                "space://internet2.space/ide-guide.space"
                | "space://ide-guide.space"
                | "space://ide.space"
                | "space://ide.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let disk_p = self.current_base_dir.join("ide-guide.space");
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| INTERNET2_IDE_GUIDE_SML.to_string());
                    self.status_toast =
                        "🎨 Loaded Internet 2: Learn SpaceIDE — Visual Website Builder Guide"
                            .into();
                    self.reparse();
                    return;
                }
                "space://internet2.space/webring.space"
                | "space://webring.space"
                | "space://webring.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    if proj_dir.exists() {
                        self.current_base_dir = proj_dir;
                    }
                    let disk_p = self.current_base_dir.join("webring.space");
                    self.raw_sml = std::fs::read_to_string(&disk_p)
                        .unwrap_or_else(|_| INTERNET2_WEBRING_SML.to_string());
                    self.status_toast =
                        "🌐 Loaded Internet 2: Spatial Webring, Directory Search & Pioneer Log"
                            .into();
                    self.reparse();
                    return;
                }
                "space://conservatory.space"
                | "space://conservatory.space/"
                | "space://saxon.studio/index.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_CONSERVATORY_SML.to_string();
                    self.status_toast = "Loaded built-in space: The Amber Conservatory".into();
                    self.reparse();
                    return;
                }
                "space://sml.docs/reference.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = SML_REFERENCE_SML.to_string();
                    self.status_toast = "Loaded SML Standard Tag & Font Suite Reference".into();
                    self.reparse();
                    return;
                }
                "space://prog.ring/hub.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_PROG_RING_SML.to_string();
                    self.status_toast = "Loaded Webring portal: Prog Opera Guild Hub".into();
                    self.reparse();
                    return;
                }
                "space://dsp.rust/main.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_DSP_RUST_SML.to_string();
                    self.status_toast = "Loaded Webring portal: Rust Audio DSP Lab".into();
                    self.reparse();
                    return;
                }
                "space://halide.gallery/plates.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_HALIDE_GALLERY_SML.to_string();
                    self.status_toast =
                        "Loaded gallery space: Silver Halide Glass Plate Archive".into();
                    self.reparse();
                    return;
                }
                "space://vr180.art/pavilion.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_VR180_PAVILION_SML.to_string();
                    self.status_toast =
                        "Loaded VR180 exhibition: Solstice Stereoscopic VR180 Pavilion".into();
                    self.reparse();
                    return;
                }
                "space://choral.chester.uk/consort.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_CHESTER_CHORAL_SML.to_string();
                    self.status_toast =
                        "Loaded music space: Chester Early Music & Choral Consort".into();
                    self.reparse();
                    return;
                }
                "space://foliopress.org/issue04.space" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    self.raw_sml = PORTAL_FOLIO_PRESS_SML.to_string();
                    self.status_toast =
                        "Loaded literary space: Northern Folio & Broadside Press".into();
                    self.reparse();
                    return;
                }
                "space://spacelist.space"
                | "space://spacelist.space/"
                | "space://yellowpages.space"
                | "space://yellowpages.space/" => {
                    self.set_mesh_status(MeshStatus::StandardWeb);
                    self.current_base_url = None;
                    let local_portal = self.current_base_dir.join("spacelist.space");
                    if local_portal.exists() {
                        if let Ok(disk_sml) = std::fs::read_to_string(&local_portal) {
                            self.raw_sml = disk_sml;
                            self.status_toast =
                                "📒 Loaded SpacePages Directory (spacelist.space)".into();
                            self.reparse();
                            return;
                        }
                    }
                    let index = crate::directory::DirectoryIndex::from_entries(
                        crate::directory::default_seed_entries(),
                    );
                    self.raw_sml = index.to_spacelist_portal_sml();
                    self.status_toast =
                        "📒 Loaded SpacePages Decentralized Directory (spacelist.space)".into();
                    self.reparse();
                    return;
                }
                _ => {}
            }
        }

        if normalized.starts_with("space://spacelist.space/submit")
            || normalized.starts_with("https://spacelist.space/submit")
        {
            self.handle_directory_submission(&normalized);
            return;
        }

        let normalized = if let Some(rest) = normalized.strip_prefix("space://") {
            let host = rest.split('/').next().unwrap_or("");
            if host == "localhost"
                || host.starts_with("localhost:")
                || is_mesh_space_host(host)
            {
                format!("http://{}", rest)
            } else if host.contains('.') && !host.ends_with(".local") {
                format!("https://{}", rest)
            } else {
                normalized
            }
        } else {
            normalized
        };

        if normalized.starts_with("http://") || normalized.starts_with("https://") {
            self.start_async_http_navigation(normalized);
            return;
        }

        self.set_mesh_status(MeshStatus::StandardWeb);
        let mut resolved_path = self.resolve_local_path(&normalized);
        if !resolved_path.exists() {
            let file_tail = Path::new(&normalized)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if file_tail == "reference.space" {
                self.current_base_url = None;
                self.pending_html_for_ide = None;
                self.pending_external_url = None;
                self.address_bar = "space://sml.docs/reference.space".to_string();
                self.raw_sml = SML_REFERENCE_SML.to_string();
                self.status_toast = "Loaded SML Standard Tag & Font Suite Reference".into();
                self.reparse();
                return;
            }
            if file_tail == "space_sml_website.space" {
                self.current_base_url = Url::parse("https://space-sml.com/index.sml").ok();
                self.pending_html_for_ide = None;
                self.pending_external_url = None;
                self.address_bar = "https://space-sml.com/index.sml".to_string();
                self.raw_sml = OFFICIAL_SPACE_SML_WEBSITE.to_string();
                self.status_toast = "Loaded Space-SML v0.9 Official Ecosystem".into();
                self.reparse();
                return;
            }
            if let Ok(cwd) = std::env::current_dir() {
                let cwd_candidate = cwd.join(Path::new(&normalized).file_name().unwrap_or_default());
                if cwd_candidate.exists() {
                    resolved_path = cwd_candidate;
                }
            }
        }

        match std::fs::read_to_string(&resolved_path) {
            Ok(contents) => {
                if let Some(parent) = resolved_path.parent() {
                    self.current_base_dir = parent.to_path_buf();
                }
                self.current_base_url = Url::from_file_path(&resolved_path).ok();
                self.prune_texture_cache_if_needed();
                let addr_str = resolved_path.display().to_string();
                self.address_bar = addr_str.clone();
                let is_html_ext = resolved_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
                    .unwrap_or(false);
                if is_html_ext || looks_like_html(&contents) {
                    let file_url_str = self
                        .current_base_url
                        .as_ref()
                        .map(|u| u.as_str().to_string());
                    self.pending_html_for_ide = Some((contents, file_url_str.clone()));
                    self.pending_external_url =
                        file_url_str.or_else(|| Some(addr_str.clone()));
                    self.raw_sml = Self::build_non_sml_html_notice_sml(&addr_str);
                    self.status_toast = format!(
                        "ℹ Local HTML file '{}' — open in Web Browser or recode in SpaceIDE",
                        resolved_path.display()
                    );
                } else {
                    self.pending_html_for_ide = None;
                    self.pending_external_url = None;
                    self.raw_sml = strip_optional_markdown_fence(&contents).to_string();
                    self.status_toast =
                        format!("✔ Opened local space: {}", resolved_path.display());
                }
                self.reparse();
            }
            Err(e) => {
                self.status_toast =
                    format!("✖ Could not open '{}' ({})", resolved_path.display(), e);
            }
        }
    }

    fn handle_mesh_portal_url_submission(&mut self, submission_url: &str) {
        let Ok(parsed) = Url::parse(submission_url) else {
            return;
        };
        let mut dest = String::new();
        let mut path = "/".to_string();
        let mut sender = self
            .state
            .get("mesh_sender")
            .cloned()
            .unwrap_or_else(|| "@sovereign.peer".to_string());
        let mut subject = self.state.get("mesh_subject").cloned().unwrap_or_default();
        let mut message = self.state.get("mesh_message").cloned().unwrap_or_default();

        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "dest" => dest = v.into_owned(),
                "path" => path = v.into_owned(),
                "mesh_sender" => sender = v.into_owned(),
                "mesh_subject" => subject = v.into_owned(),
                "mesh_message" => message = v.into_owned(),
                _ => {}
            }
        }
        if dest.trim().is_empty() {
            dest = extract_mesh_domain_from_url(&self.address_bar)
                .unwrap_or_else(|| "offline.space".to_string());
        }
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let payload = format!(
            "{{\"type\":\"mesh_form\",\"dest\":\"{}\",\"path\":\"{}\",\"sender\":\"{}\",\"subject\":\"{}\",\"message\":\"{}\"}}",
            esc(&dest),
            esc(&path),
            esc(&sender),
            esc(&subject),
            esc(&message)
        );
        match self.submit_to_mesh_or_queue(&dest, &path, payload.as_bytes()) {
            Ok(_) => {
                let toast_keep = self.status_toast.clone();
                let node_pk_hex = pubkey_to_hex(&self.node_Identity.verifying_key().to_bytes());
                self.raw_sml = build_offline_mesh_portal_sml(
                    &dest,
                    &path,
                    self.packet_queue.pending_count(),
                    &node_pk_hex,
                );
                self.address_bar = format!("http://{}{}", dest, path);
                self.reparse();
                self.status_toast = toast_keep;
            }
            Err(e) => {
                self.status_toast = format!("✖ Mesh queue error: {}", e);
            }
        }
    }

    fn is_official_space_sml_root_or_index(url_str: &str) -> bool {
        let Ok(u) = Url::parse(url_str) else {
            return false;
        };
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        if host != "space-sml.com" && host != "www.space-sml.com" {
            return false;
        }
        let path = u.path().trim_end_matches('/').to_ascii_lowercase();
        matches!(
            path.as_str(),
            "" | "/index.sml" | "/index.space" | "/space_sml_website.space"
        )
    }

    fn is_reference_space_path(url_str: &str) -> bool {
        Url::parse(url_str)
            .ok()
            .map(|u| {
                u.path()
                    .to_ascii_lowercase()
                    .ends_with("/reference.space")
            })
            .unwrap_or_else(|| {
                url_str
                    .split(&['?', '#'][..])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .ends_with("/reference.space")
            })
    }

    fn probe_remote_sml_document(agent: &ureq::Agent, probe_url: &str) -> Option<(String, String)> {
        let resp = agent
            .get(probe_url)
            .set("User-Agent", BROWSER_USER_AGENT)
            .set(
                "Accept",
                "application/space+sml,text/space,text/sml,text/plain;q=0.9,*/*;q=0.5",
            )
            .call()
            .ok()?;
        let final_u = resp.get_url().to_string();
        let ct = resp.header("Content-Type").unwrap_or("").to_string();
        let cd = resp.header("Content-Disposition").unwrap_or("").to_string();
        let mut buf = Vec::new();
        resp.into_reader()
            .take(10_000_000)
            .read_to_end(&mut buf)
            .ok()?;
        let decoded =
            Self::decode_renderable_http_document(probe_url, &final_u, &ct, &cd, &buf)?;
        let cleaned = strip_optional_markdown_fence(&decoded).to_string();
        if looks_like_sml_document(&cleaned) && !looks_like_html(&cleaned) {
            Some((final_u, cleaned))
        } else {
            None
        }
    }

    fn build_render_sml_outcome(
        final_url: String,
        raw_sml: String,
        pending_html: Option<(String, Option<String>)>,
        external_url: Option<String>,
        mesh_status: MeshStatus,
        toast: String,
    ) -> AsyncNavOutcome {
        let mut parser = SmlParser::new(&raw_sml);
        let parsed_ast = match parser.parse_document() {
            Ok(root) => Ok(root),
            Err(strict_err) => {
                let mut lossy_parser = SmlParser::new(&raw_sml);
                let (recovered, _warnings) = lossy_parser.parse_document_lossy();
                if !recovered.children.is_empty()
                    || !recovered.body_text.is_empty()
                    || !recovered.props.is_empty()
                    || !recovered.attrs.is_empty()
                {
                    Ok(recovered)
                } else {
                    Err(strict_err)
                }
            }
        };
        AsyncNavOutcome::RenderSml {
            final_url,
            raw_sml,
            pending_html,
            external_url,
            parsed_ast,
            mesh_status,
            toast,
        }
    }

    fn fallback_builtin_for_remote_url(target_url: &str) -> Option<AsyncNavOutcome> {
        if Self::is_reference_space_path(target_url) {
            return Some(Self::build_render_sml_outcome(
                "space://sml.docs/reference.space".to_string(),
                SML_REFERENCE_SML.to_string(),
                None,
                None,
                MeshStatus::StandardWeb,
                "✔ Opened built-in SML Standard Tag & Font Suite Reference".to_string(),
            ));
        }
        if Self::is_official_space_sml_root_or_index(target_url) {
            return Some(Self::build_render_sml_outcome(
                "https://space-sml.com/index.sml".to_string(),
                OFFICIAL_SPACE_SML_WEBSITE.to_string(),
                None,
                None,
                MeshStatus::StandardWeb,
                "✔ Loaded Space-SML v0.9 Ecosystem (https://space-sml.com/index.sml)".to_string(),
            ));
        }
        None
    }

    fn outcome_from_resolved_response(
        resolved: ResolvedResponse,
        mesh_st: MeshStatus,
        seq: u64,
    ) -> AsyncNavOutcome {
        let status_prefix = match &mesh_st {
            MeshStatus::VerifiedOnline(pk) => {
                let hex = pubkey_to_hex(pk);
                format!("🛡 Verified .space Peer ({}…)", &hex[..8])
            }
            MeshStatus::ServingMirror => "🪞 Loaded from Neighbor Mirror".to_string(),
            MeshStatus::OfflineQueued => {
                "📦 Host offline — Store-and-Forward Queue ready".to_string()
            }
            MeshStatus::StandardWeb => "✔ Loaded".to_string(),
        };
        match resolved.format {
            PageFormat::SpaceNative => Self::build_render_sml_outcome(
                resolved.final_url.clone(),
                resolved.content,
                None,
                None,
                mesh_st,
                format!("{}: {}", status_prefix, resolved.final_url),
            ),
            PageFormat::WebStandard => {
                let webview_target_url = if matches!(mesh_st, MeshStatus::StandardWeb) {
                    resolved.final_url.clone()
                } else {
                    // For `.space` mesh hosts serving `.html` / `.php`, write to a local temp HTML file
                    // so `wry` renders it without ever querying ICANN OS DNS!
                    let tmp_html = std::env::temp_dir().join(format!(
                        "space_mesh_web_{}_{}.html",
                        std::process::id(),
                        seq
                    ));
                    let _ = std::fs::write(&tmp_html, resolved.content.as_bytes());
                    Url::from_file_path(&tmp_html)
                        .map(|u| u.to_string())
                        .unwrap_or_else(|_| format!("file://{}", tmp_html.display()))
                };
                let title = extract_html_title(&resolved.content);
                AsyncNavOutcome::RenderWebStandard {
                    final_url: resolved.final_url.clone(),
                    webview_target_url,
                    html: resolved.content,
                    title,
                    mesh_status: mesh_st,
                    toast: format!("{} (WebStandard): {}", status_prefix, resolved.final_url),
                }
            }
        }
    }

    fn start_async_http_navigation(&mut self, normalized: String) {
        let seq = self.nav_seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.active_nav_url = Some(normalized.clone());
        self.status_toast = format!("⟳ Loading {}…", normalized);
        if let Ok(mut pending) = self.pending_nav_outcome.lock() {
            *pending = None;
        }

        let nav_seq_ref = Arc::clone(&self.nav_seq);
        let outcome_slot = Arc::clone(&self.pending_nav_outcome);
        let ui_ctx_clone = self.ui_ctx.clone();
        let dns_node_clone = self.dns_node.clone();
        let pending_q_len = self.packet_queue.pending_count();
        let node_pk_hex = pubkey_to_hex(&self.node_Identity.verifying_key().to_bytes());

        std::thread::spawn(move || {
            // =========================================================================
            // STEP 3 & 4: `.space` URL Interceptor & Cryptographic Peer Router
            // =========================================================================
            if extract_mesh_domain_from_url(&normalized).is_some() {
                let outcome = match resolve_dual_network_url(
                    &normalized,
                    &dns_node_clone,
                    pending_q_len,
                    &node_pk_hex,
                    BROWSER_USER_AGENT,
                ) {
                    Ok((resolved, mesh_st)) => {
                        Self::outcome_from_resolved_response(resolved, mesh_st, seq)
                    }
                    Err(sec_err) => {
                        let safe_err = sec_err.replace('\\', "\\\\").replace('"', "\\\"");
                        let safe_url = normalized.replace('\\', "\\\\").replace('"', "\\\"");
                        let alert_sml = format!(
                            r#"space "Cryptographic Security Alert" (version: "0.9.0") {{
    @theme {{
        mode: dark
        background: #14080c
        surface: #220c14
        border: #ef4444
        text_primary: #fee2e2
        text_muted: #fca5a5
        accent: #ef4444
    }}
    hero "🚨 Ed25519 Signature Verification Failed" (subtitle: "{safe_url}") {{
        badge "BLOCKED BY SPACE_MESH CRYPTOGRAPHIC GUARD"
        "{safe_err}"
        "SpaceBrowser refused to render this peer response because its X-Space-Sig header did not match the Ed25519 public key discovered on the gossip mesh."
    }}
}}"#
                        );
                        Self::build_render_sml_outcome(
                            normalized.clone(),
                            alert_sml,
                            None,
                            None,
                            MeshStatus::StandardWeb,
                            format!("🚨 {}", sec_err),
                        )
                    }
                };
                if nav_seq_ref.load(Ordering::SeqCst) != seq {
                    return;
                }
                if let Ok(mut guard) = outcome_slot.lock() {
                    *guard = Some((seq, outcome));
                }
                if let Some(ctx) = ui_ctx_clone {
                    ctx.request_repaint();
                }
                return;
            }

            // =========================================================================
            // Traditional `http://` / `https://` Web Servers (with `.space` -> `.sml` -> `.html` -> `.php` fallback)
            // =========================================================================
            let lower_no_q = normalized
                .split(&['?', '#'][..])
                .next()
                .unwrap_or(&normalized)
                .to_ascii_lowercase();
            if lower_no_q.ends_with(".space")
                && !Self::is_reference_space_path(&normalized)
                && !Self::is_official_space_sml_root_or_index(&normalized)
            {
                if let Ok((resolved, mesh_st)) = resolve_dual_network_url(
                    &normalized,
                    &dns_node_clone,
                    pending_q_len,
                    &node_pk_hex,
                    BROWSER_USER_AGENT,
                ) {
                    if nav_seq_ref.load(Ordering::SeqCst) == seq {
                        let outcome = Self::outcome_from_resolved_response(resolved, mesh_st, seq);
                        if let Ok(mut guard) = outcome_slot.lock() {
                            *guard = Some((seq, outcome));
                        }
                        if let Some(ctx) = ui_ctx_clone {
                            ctx.request_repaint();
                        }
                    }
                    return;
                }
            }

            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(6))
                .timeout_read(Duration::from_secs(12))
                .build();

            let is_bare_origin_root = Url::parse(&normalized)
                .ok()
                .map(|u| {
                    let p = u.path();
                    (p.is_empty() || p == "/") && u.query().is_none()
                })
                .unwrap_or(false);

            let try_origin_sml_probes = |base_url_str: &str| -> Option<(String, String)> {
                let base_u = Url::parse(base_url_str).ok()?;
                for (cand_path, fmt) in candidate_paths("/") {
                    if fmt != PageFormat::SpaceNative {
                        continue;
                    }
                    if nav_seq_ref.load(Ordering::SeqCst) != seq {
                        return None;
                    }
                    if let Ok(cand_u) = base_u.join(&cand_path) {
                        if let Some(hit) = Self::probe_remote_sml_document(&agent, cand_u.as_str())
                        {
                            return Some(hit);
                        }
                    }
                }
                None
            };

            let outcome = match agent
                .get(&normalized)
                .set("User-Agent", BROWSER_USER_AGENT)
                .set(
                    "Accept",
                    "application/space+sml,text/space,text/sml,text/plain;q=0.9,text/html;q=0.5,*/*;q=0.4",
                )
                .set("Accept-Language", "en-GB,en-US;q=0.9,en;q=0.8")
                .call()
            {
                Ok(resp) => {
                    if nav_seq_ref.load(Ordering::SeqCst) != seq {
                        return;
                    }
                    let final_url = resp.get_url().to_string();
                    let content_type = resp
                        .header("Content-Type")
                        .unwrap_or("text/plain")
                        .to_string();
                    let content_disp = resp
                        .header("Content-Disposition")
                        .unwrap_or("")
                        .to_string();

                    let mut bytes = Vec::new();
                    match resp
                        .into_reader()
                        .take(50_000_000)
                        .read_to_end(&mut bytes)
                    {
                        Ok(_) => {
                            if nav_seq_ref.load(Ordering::SeqCst) != seq {
                                return;
                            }
                            if let Some(body) = Self::decode_renderable_http_document(
                                &normalized,
                                &final_url,
                                &content_type,
                                &content_disp,
                                &bytes,
                            ) {
                                let cleaned = strip_optional_markdown_fence(&body).to_string();
                                if !looks_like_html(&cleaned) && looks_like_sml_document(&cleaned) {
                                    Self::build_render_sml_outcome(
                                        final_url.clone(),
                                        cleaned,
                                        None,
                                        None,
                                        MeshStatus::StandardWeb,
                                        format!("✔ Loaded remote .space page: {}", final_url),
                                    )
                                } else {
                                    let probed_sml = if is_bare_origin_root {
                                        try_origin_sml_probes(&final_url)
                                    } else {
                                        None
                                    };
                                    if let Some((sml_url, sml_doc)) = probed_sml {
                                        Self::build_render_sml_outcome(
                                            sml_url.clone(),
                                            sml_doc,
                                            None,
                                            None,
                                            MeshStatus::StandardWeb,
                                            format!("✔ Discovered & loaded {}", sml_url),
                                        )
                                    } else if let Some(fb) =
                                        Self::fallback_builtin_for_remote_url(&final_url)
                                            .or_else(|| Self::fallback_builtin_for_remote_url(&normalized))
                                    {
                                        fb
                                    } else if looks_like_html(&cleaned) {
                                        let notice = Self::build_non_sml_html_notice_sml(&final_url);
                                        Self::build_render_sml_outcome(
                                            final_url.clone(),
                                            notice,
                                            Some((body, Some(final_url.clone()))),
                                            Some(final_url.clone()),
                                            MeshStatus::StandardWeb,
                                            format!(
                                                "ℹ '{}' is an HTML webpage — open in Web Browser or recode in SpaceIDE",
                                                final_url
                                            ),
                                        )
                                    } else {
                                        Self::build_render_sml_outcome(
                                            final_url.clone(),
                                            cleaned,
                                            None,
                                            None,
                                            MeshStatus::StandardWeb,
                                            format!("✔ Loaded remote document: {}", final_url),
                                        )
                                    }
                                }
                            } else {
                                AsyncNavOutcome::BinaryDownload { final_url, bytes }
                            }
                        }
                        Err(e) => AsyncNavOutcome::Error(format!("✖ HTTP read error: {}", e)),
                    }
                }
                Err(e) => {
                    let probed = if is_bare_origin_root {
                        try_origin_sml_probes(&normalized)
                    } else {
                        None
                    };
                    if let Some((sml_url, sml_doc)) = probed {
                        Self::build_render_sml_outcome(
                            sml_url.clone(),
                            sml_doc,
                            None,
                            None,
                            MeshStatus::StandardWeb,
                            format!("✔ Loaded {}", sml_url),
                        )
                    } else if let Some(fb) = Self::fallback_builtin_for_remote_url(&normalized) {
                        fb
                    } else {
                        AsyncNavOutcome::Error(format!(
                            "✖ Network error loading '{}': {}",
                            normalized, e
                        ))
                    }
                }
            };

            if nav_seq_ref.load(Ordering::SeqCst) != seq {
                return;
            }
            if let Ok(mut guard) = outcome_slot.lock() {
                *guard = Some((seq, outcome));
            }
            if let Some(ctx) = ui_ctx_clone {
                ctx.request_repaint();
            }
        });
    }

    fn cancel_async_navigation(&mut self) {
        self.nav_seq.fetch_add(1, Ordering::SeqCst);
        if let Some(url) = self.active_nav_url.take() {
            self.status_toast = format!("⏹ Stopped loading {}", url);
        }
        if let Ok(mut guard) = self.pending_nav_outcome.lock() {
            *guard = None;
        }
    }

    fn poll_async_navigation(&mut self) {
        let ready = if let Ok(mut guard) = self.pending_nav_outcome.lock() {
            guard.take()
        } else {
            None
        };
        let Some((seq, outcome)) = ready else {
            return;
        };
        if seq != self.nav_seq.load(Ordering::SeqCst) {
            return;
        };
        self.active_nav_url = None;
        match outcome {
            AsyncNavOutcome::RenderSml {
                final_url,
                raw_sml,
                pending_html,
                external_url,
                parsed_ast,
                mesh_status,
                toast,
            } => {
                self.web_url_mode = false;
                self.webview_override_url = None;
                if let Some(wv) = &self.active_webview {
                    let _ = wv.set_visible(false);
                }
                self.set_mesh_status(mesh_status);
                self.current_base_url = if final_url.starts_with("http://")
                    || final_url.starts_with("https://")
                {
                    Url::parse(&final_url).ok()
                } else {
                    None
                };
                self.address_bar = final_url;
                self.prune_texture_cache_if_needed();
                self.pending_html_for_ide = pending_html;
                self.pending_external_url = external_url;
                self.raw_sml = raw_sml;
                self.sync_page_content(&self.raw_sml);
                self.ast = parsed_ast;
                self.sql_table_cache.clear();
                if let Ok(root) = &self.ast {
                    let old_bg = self.theme.background;
                    let old_surface = self.theme.surface;
                    self.theme = SpaceTheme::from_ast(root);
                    self.scm_registry = crate::scm::ScmRegistry::load_from_ast(
                        root,
                        Some(self.current_base_dir.as_path()),
                    );
                    if self.pending_page_turn_hint.is_some()
                        || self.scm_registry.has_page_turn_module()
                    {
                        let (dur, is_prev) = self
                            .pending_page_turn_hint
                            .take()
                            .unwrap_or((0.68_f32, false));
                        self.page_turn_anim = Some((None, dur, is_prev, old_bg, old_surface));
                    }
                    self.state = extract_state(root);
                    self.initial_state = self.state.clone();
                    if let Some(meta) = root.children.iter().find(|c| c.kind == "@meta") {
                        if let Some(base_prop) = meta.raw_prop_clean("base") {
                            if let Ok(parsed_url) = Url::parse(&base_prop) {
                                self.current_base_url = Some(parsed_url);
                            }
                        }
                    }
                    if let Some(amb) = root.children.iter().find(|c| c.kind == "@ambient") {
                        if let Some(vol) = amb.f32_prop("volume") {
                            self.ambient_volume = vol.clamp(0.0_f32, 1.0_f32);
                        }
                        if let Some(src) = amb.attr_or_prop("src") {
                            self.ambient_src = src.trim_matches('"').to_string();
                            self.play_ambient();
                        }
                    }
                }
                self.status_toast = toast;
            }
            AsyncNavOutcome::RenderWebStandard {
                final_url,
                webview_target_url,
                html,
                title,
                mesh_status,
                toast,
            } => {
                self.close_background_space_page();
                self.set_mesh_status(mesh_status);
                self.address_bar = final_url.clone();
                self.webview_override_url = if webview_target_url != final_url {
                    Some(webview_target_url.clone())
                } else {
                    None
                };
                self.webview_page_title = title;
                self.pending_html_for_ide = Some((html.clone(), Some(final_url)));
                self.sync_page_content(&html);
                self.web_url_mode = true;
                if let Some(wv) = &self.active_webview {
                    let _ = wv.load_url(&webview_target_url);
                    self.webview_loaded_url = webview_target_url;
                }
                self.status_toast = toast;
                self.sync_active_tab_snapshot();
            }
            AsyncNavOutcome::BinaryDownload { final_url, bytes } => {
                let fname = infer_filename_from_url(&final_url);
                match self
                    .downloader
                    .save_bytes_with_choice(&bytes, &final_url, &fname, false)
                {
                    Ok(saved_path) => {
                        self.show_downloads_panel = true;
                        self.status_toast = format!("⬇ Downloaded to {}", saved_path.display());
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Download save failed: {}", e);
                    }
                }
            }
            AsyncNavOutcome::Error(msg) => {
                self.status_toast = msg;
            }
        }
    }

    fn open_local_file_dialog(&mut self) {
        let dir = self.current_base_dir.clone();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter(
                    "Space Documents (.space, .sml)",
                    &["space", "sml", "md", "txt"],
                )
                .add_filter("HTML Web Documents (.html, .htm)", &["html", "htm"])
                .pick_file()
                .map(BrowserDialogOutcome::OpenDocument)
        });
    }

    fn save_current_sml(&mut self) {
        let dir = self.current_base_dir.clone();
        let sml_payload = self.raw_sml.clone();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name("index.space")
                .save_file()?;
            let res = std::fs::write(&path, sml_payload.as_bytes())
                .map(|_| path)
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::SavedCurrentSml(res))
        });
    }

    fn poll_dialog_outcomes(&mut self, ctx: &egui::Context) {
        for outcome in self.dialog_queue.drain() {
            match outcome {
                BrowserDialogOutcome::OpenDocument(path) => {
                    self.navigate_to(&path.display().to_string());
                }
                BrowserDialogOutcome::SavedCurrentSml(res) => match res {
                    Ok(path) => {
                        self.status_toast = format!("💾 Saved SML to {}", path.display());
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Save failed: {}", e);
                    }
                },
                BrowserDialogOutcome::FormFileInput { state_key, path } => {
                    self.state.insert(state_key, path.display().to_string());
                }
                BrowserDialogOutcome::DefaultDownloadFolder(folder) => {
                    self.status_toast = format!(
                        "📂 Default download folder set to {}",
                        folder.display()
                    );
                    self.downloader.default_dir = folder;
                }
                BrowserDialogOutcome::DownloadSaveAs {
                    source,
                    dest,
                    local_fallback,
                } => {
                    self.downloader
                        .spawn_download_to_path(ctx, &source, dest.clone(), local_fallback);
                    self.show_downloads_panel = true;
                    self.status_toast = format!("⬇ Saving file to {}", dest.display());
                }
                BrowserDialogOutcome::SavePageBytesAs {
                    bytes,
                    source_label,
                    suggested_name,
                    dest,
                } => match std::fs::write(&dest, &bytes) {
                    Ok(_) => {
                        self.downloader.record_saved_bytes(
                            dest.clone(),
                            bytes.len(),
                            &source_label,
                            &suggested_name,
                        );
                        self.status_toast = format!("💾 Saved page to {}", dest.display());
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Save failed: {}", e);
                    }
                },
                BrowserDialogOutcome::LoadChromeTheme(res) => match res {
                    Ok((path, json)) => match BrowserChromeStyle::from_json(&json) {
                        Ok(loaded) => {
                            self.chrome_style = loaded;
                            self.apply_chrome_page_theme_override_if_enabled();
                            self.maybe_persist_chrome_style();
                            self.status_toast = format!(
                                "🎨 Loaded colour theme '{}' from {}",
                                self.chrome_style.preset_name,
                                path.display()
                            );
                        }
                        Err(e) => {
                            self.status_toast = format!("✖ Invalid colour theme JSON: {}", e);
                        }
                    },
                    Err(e) => {
                        self.status_toast = format!("✖ Could not load colour theme: {}", e);
                    }
                },
                BrowserDialogOutcome::SaveChromeTheme(res) => match res {
                    Ok(path) => {
                        self.status_toast =
                            format!("💾 Saved colour theme to {}", path.display());
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Theme save failed: {}", e);
                    }
                },
                BrowserDialogOutcome::PickHeaderBgImage(path) => {
                    let path_str = path.display().to_string();
                    let resolved = self.resolve_media_src(&path_str);
                    self.texture_cache.remove(&resolved);
                    self.texture_cache.remove(&path_str);
                    self.chrome_style.header_bg_image_path = Some(path_str);
                    self.chrome_style.show_starfield = false;
                    self.chrome_style.show_nebula = false;
                    self.maybe_persist_chrome_style();
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("image");
                    self.status_toast =
                        format!("🖼 Applied custom menu bar picture: {}", fname);
                }
                BrowserDialogOutcome::ImportBookmarksFile(res) => match res {
                    Ok((path, content)) => {
                        let hint = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("File");
                        match self.favorites.import_bookmarks_from_str(&content, hint) {
                            Ok((added, fmt_name)) => {
                                self.maybe_persist_favorites();
                                let msg = format!(
                                    "✔ Imported {} new bookmark(s) ({}) from {}",
                                    added,
                                    fmt_name,
                                    path.display()
                                );
                                self.vault_ui.status_banner = msg.clone();
                                self.status_toast = msg;
                            }
                            Err(e) => {
                                let msg = format!("✖ Bookmark import failed: {}", e);
                                self.vault_ui.status_banner = msg.clone();
                                self.status_toast = msg;
                            }
                        }
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Could not read bookmarks file: {}", e);
                    }
                },
                BrowserDialogOutcome::ExportBookmarksFile(res) => match res {
                    Ok(path) => {
                        let msg = format!("💾 Exported favorites to {}", path.display());
                        self.vault_ui.status_banner = msg.clone();
                        self.status_toast = msg;
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Export failed: {}", e);
                    }
                },
                BrowserDialogOutcome::ImportPasswordsFile(res) => match res {
                    Ok((path, content)) => match self.passwords.import_passwords_from_str(&content)
                    {
                        Ok((added, updated, fmt_name)) => {
                            self.maybe_persist_passwords();
                            let msg = format!(
                                "🔑 Imported {} new + {} updated login(s) ({}) from {}",
                                added,
                                updated,
                                fmt_name,
                                path.display()
                            );
                            self.vault_ui.status_banner = msg.clone();
                            self.status_toast = msg;
                        }
                        Err(e) => {
                            let msg = format!("✖ Password import failed: {}", e);
                            self.vault_ui.status_banner = msg.clone();
                            self.status_toast = msg;
                        }
                    },
                    Err(e) => {
                        self.status_toast = format!("✖ Could not read passwords file: {}", e);
                    }
                },
                BrowserDialogOutcome::ExportPasswordsFile(res) => match res {
                    Ok(path) => {
                        let msg = format!("💾 Exported passwords to {}", path.display());
                        self.vault_ui.status_banner = msg.clone();
                        self.status_toast = msg;
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Export failed: {}", e);
                    }
                },
                BrowserDialogOutcome::PickCustomSpacepagesFile(path) => {
                    let path_str = path.display().to_string();
                    self.chrome_style.custom_spacepages_url = path_str.clone();
                    self.chrome_style.use_custom_spacepages = true;
                    self.maybe_persist_chrome_style();
                    self.status_toast = format!(
                        "📒 Set SpacePages button to your own .space page: {}",
                        path_str
                    );
                }
                BrowserDialogOutcome::ImportLanguagePack(res) => match res {
                    Ok((path, raw)) => {
                        let hint = path.file_stem().and_then(|s| s.to_str());
                        match i18n::import_language_pack_json(&raw, hint) {
                            Ok(pack) => {
                                self.status_toast = format!(
                                    "🌐 {}: {}",
                                    i18n::tr("Imported language pack"),
                                    pack.display_label()
                                );
                            }
                            Err(e) => {
                                self.status_toast =
                                    format!("✖ Failed to import language pack: {}", e);
                            }
                        }
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Failed reading language pack: {}", e);
                    }
                },
                BrowserDialogOutcome::ExportLanguageTemplate(res) => match res {
                    Ok(path) => {
                        self.status_toast = format!(
                            "📤 {}: {}",
                            i18n::tr("Exported English template"),
                            path.display()
                        );
                    }
                    Err(e) => {
                        self.status_toast = format!("✖ Export failed: {}", e);
                    }
                },
            }
        }
    }

    fn open_import_language_pack_dialog(&self) {
        let dir = i18n::external_languages_dir()
            .or_else(|| i18n::user_languages_dir().filter(|d| d.is_dir()))
            .unwrap_or_else(|| self.current_base_dir.clone());
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter("Language Pack (.json)", &["json"])
                .pick_file()?;
            let res = std::fs::read_to_string(&path)
                .map(|s| (path, s))
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::ImportLanguagePack(res))
        });
    }

    fn open_export_language_template_dialog(&self) {
        let dir = i18n::user_languages_dir()
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| self.current_base_dir.clone());
        let json_payload = i18n::export_english_template_json();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name("en.json")
                .add_filter("Language Pack (.json)", &["json"])
                .save_file()?;
            let res = std::fs::write(&path, json_payload.as_bytes())
                .map(|_| path)
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::ExportLanguageTemplate(res))
        });
    }

    fn render_languages_menu_contents(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(275.0_f32);
        let active = i18n::active_pack();
        let packs = i18n::available_packs();

        for pack in &packs {
            let is_cur = pack.code == active.code;
            let suffix = if pack.is_user_imported { " ★" } else { "" };
            let label = if is_cur {
                format!("✔ {}{}", pack.display_label(), suffix)
            } else {
                format!("   {}{}", pack.display_label(), suffix)
            };
            if ui.button(label).clicked() {
                if let Some(switched) = i18n::set_language(&pack.code) {
                    self.status_toast = format!(
                        "🌐 {}: {}",
                        i18n::tr("Language switched to"),
                        switched.display_label()
                    );
                }
                ui.close_menu();
            }
        }

        ui.separator();

        // Regional & Local Websites submenu for the active language
        let local_sites_lbl = format!(
            "🌍 {} ({})",
            i18n::tr("Local Websites"),
            active.native_name
        );
        ui.menu_button(local_sites_lbl, |ui| {
            ui.set_min_width(260.0_f32);
            if active.local_sites.is_empty() {
                ui.label("No local websites defined in this language pack.");
            } else {
                for site in &active.local_sites {
                    if ui
                        .button(format!("🔗 {}", site.label))
                        .on_hover_text(&site.url)
                        .clicked()
                    {
                        self.show_left_tab_bar = true;
                        self.pending_ctx_actions
                            .push(DeferredUiAction::OpenLinkInNewTab(site.url.clone()));
                        ui.close_menu();
                    }
                }
            }
        });

        let mut prefer_local = i18n::prefer_localized_sites();
        if ui
            .checkbox(
                &mut prefer_local,
                format!("🗺 {}", i18n::tr("Prefer Localized .space Pages")),
            )
            .on_hover_text(
                "Automatically load localized siblings (e.g. home.es.space or es/home.space) when available",
            )
            .changed()
        {
            i18n::set_prefer_localized_sites(prefer_local);
        }

        ui.separator();

        if ui
            .add_enabled(
                !self.dialog_queue.is_busy(),
                egui::Button::new(format!("📥 {}", i18n::tr("Import Language Pack (.json)…"))),
            )
            .clicked()
        {
            self.open_import_language_pack_dialog();
            ui.close_menu();
        }
        if ui
            .add_enabled(
                !self.dialog_queue.is_busy(),
                egui::Button::new(format!(
                    "📤 {}",
                    i18n::tr("Export English Template (en.json)…")
                )),
            )
            .clicked()
        {
            self.open_export_language_template_dialog();
            ui.close_menu();
        }
        if ui
            .button(format!("🔄 {}", i18n::tr("Reload Language Packs")))
            .clicked()
        {
            let count = i18n::reload_packs();
            self.status_toast = format!("🔄 {} ({})", i18n::tr("Reloaded language packs"), count);
            ui.close_menu();
        }
    }

    pub fn open_pick_custom_spacepages_dialog(&mut self) {
        let dir = self.current_base_dir.clone();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter("Space Pages (.space, .sml)", &["space", "sml"])
                .pick_file()
                .map(BrowserDialogOutcome::PickCustomSpacepagesFile)
        });
    }

    fn render_home_and_spacepages_window(&mut self, ctx: &egui::Context) {
        if !self.show_home_spacepages_window {
            return;
        }
        let mut keep_open = self.show_home_spacepages_window;
        let mut changed = false;
        let mut nav_target: Option<String> = None;
        let mut pick_file = false;
        let cur_addr = self.address_bar.clone();
        let is_busy = self.dialog_queue.is_busy();

        egui::Window::new("🏠 Home Button & 📒 SpacePages Settings")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(540.0)
            .show(ctx, |ui| {
                ui.heading(
                    RichText::new("🏠 Custom Home Button Address")
                        .size(14.5)
                        .color(Color32::from_rgb(56, 189, 248)),
                );
                ui.label(
                    RichText::new(
                        "Set your 🏠 Home button to any web address (e.g. https://www.google.com) or any .space page:",
                    )
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Home URL:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.chrome_style.custom_home_url)
                                .hint_text("https://www.google.com or space://home.space")
                                .desired_width(360.0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("📌 Use Current Page as Home").clicked() {
                        self.chrome_style.custom_home_url = cur_addr.clone();
                        changed = true;
                    }
                    if ui.button("🔍 Set Home to Google").clicked() {
                        self.chrome_style.custom_home_url = "https://www.google.com".to_string();
                        changed = true;
                    }
                    if ui.button("🌌 Reset to Default (space://home.space)").clicked() {
                        self.chrome_style.custom_home_url = "space://home.space".to_string();
                        changed = true;
                    }
                    if ui.button("🚀 Test Home Button Now").clicked() {
                        nav_target = Some(self.chrome_style.effective_home_url().to_string());
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.heading(
                    RichText::new("📒 SpacePages Button Toggle (Directory ↔ Your Own .space Page)")
                        .size(14.5)
                        .color(Color32::from_rgb(192, 132, 252)),
                );
                ui.label(
                    RichText::new(
                        "Toggle whether the top-bar 📒 SpacePages button opens the SpacePages Directory (space://spacelist.space) or your own custom .space page:",
                    )
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(
                            !self.chrome_style.use_custom_spacepages,
                            "📒 SpacePages Directory (space://spacelist.space)",
                        )
                        .clicked()
                    {
                        self.chrome_style.use_custom_spacepages = false;
                        changed = true;
                    }
                    if ui
                        .selectable_label(
                            self.chrome_style.use_custom_spacepages,
                            "📄 My Own .space Page",
                        )
                        .clicked()
                    {
                        self.chrome_style.use_custom_spacepages = true;
                        changed = true;
                    }
                });

                if ui
                    .checkbox(
                        &mut self.chrome_style.use_custom_spacepages,
                        "Toggle 📒 SpacePages button to open my own .space page",
                    )
                    .changed()
                {
                    changed = true;
                }

                ui.horizontal(|ui| {
                    ui.label("My .space Page:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(
                                &mut self.chrome_style.custom_spacepages_url,
                            )
                            .hint_text("space://my_page.space or /path/to/my_page.space")
                            .desired_width(330.0),
                        )
                        .changed()
                    {
                        self.chrome_style.use_custom_spacepages = true;
                        changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !is_busy,
                            egui::Button::new("📂 Choose Local .space File…"),
                        )
                        .clicked()
                    {
                        pick_file = true;
                    }
                    if ui.button("📌 Use Current Page for SpacePages").clicked() {
                        self.chrome_style.custom_spacepages_url = cur_addr.clone();
                        self.chrome_style.use_custom_spacepages = true;
                        changed = true;
                    }
                    if ui.button("🚀 Open Active SpacePages Target").clicked() {
                        nav_target =
                            Some(self.chrome_style.effective_spacepages_url().to_string());
                    }
                });
            });

        self.show_home_spacepages_window = keep_open;
        if changed {
            self.maybe_persist_chrome_style();
            self.status_toast = format!(
                "✔ Saved Home ('{}') & SpacePages ('{}') settings",
                self.chrome_style.effective_home_url(),
                self.chrome_style.effective_spacepages_url()
            );
        }
        if pick_file {
            self.open_pick_custom_spacepages_dialog();
        }
        if let Some(t) = nav_target {
            self.navigate_to(&t);
        }
    }

    pub fn load_persisted_user_data(&mut self) {
        self.persist_user_data = true;
        if let Some(mut style) = BrowserChromeStyle::load_from_default_disk() {
            let mut migrated = false;
            if style.preset_name == "Internet 2 Cosmic Neon"
                && style.header_bg_image_path.is_none()
                && style.show_starfield
            {
                style.header_bg_image_path = Some("media/Space.jpeg".to_string());
                style.show_starfield = false;
                style.show_nebula = false;
                style.header_bg_image_dim = 0.22_f32;
                migrated = true;
            }
            self.chrome_style = style;
            self.apply_chrome_page_theme_override_if_enabled();
            if migrated {
                self.maybe_persist_chrome_style();
            }
        }
        if let Some(favs) = FavoritesStore::load_from_default_disk() {
            if !favs.entries.is_empty() {
                self.favorites = favs;
            }
        }
        if let Some(pw) = PasswordVault::load_from_default_disk() {
            self.passwords = pw;
        }
    }

    fn maybe_persist_chrome_style(&self) {
        if self.persist_user_data {
            let _ = self.chrome_style.save_to_default_disk();
        }
    }

    fn maybe_persist_favorites(&self) {
        if self.persist_user_data {
            let _ = self.favorites.save_to_default_disk();
        }
    }

    fn maybe_persist_passwords(&self) {
        if self.persist_user_data {
            let _ = self.passwords.save_to_default_disk();
        }
    }

    pub fn apply_chrome_page_theme_override_if_enabled(&mut self) {
        if self.chrome_style.override_page_colours {
            let lum = (self.chrome_style.page_bg.r() as u32 * 299
                + self.chrome_style.page_bg.g() as u32 * 587
                + self.chrome_style.page_bg.b() as u32 * 114)
                / 1000;
            self.theme.is_dark = lum < 145;
            self.theme.background = self.chrome_style.page_bg;
            self.theme.surface = self.chrome_style.page_surface;
            self.theme.text_primary = self.chrome_style.page_text;
            self.theme.accent = self.chrome_style.page_accent;
            self.theme.border = Color32::from_rgba_unmultiplied(
                self.chrome_style.page_accent.r(),
                self.chrome_style.page_accent.g(),
                self.chrome_style.page_accent.b(),
                84,
            );
        } else if let Ok(root) = &self.ast {
            self.theme = SpaceTheme::from_ast(root);
        }
    }

    fn stamp_chrome_page_colours_into_sml(&mut self) {
        let bg_hex = BrowserChromeStyle::color_to_hex(self.chrome_style.page_bg);
        let surf_hex = BrowserChromeStyle::color_to_hex(self.chrome_style.page_surface);
        let txt_hex = BrowserChromeStyle::color_to_hex(self.chrome_style.page_text);
        let acc_hex = BrowserChromeStyle::color_to_hex(self.chrome_style.page_accent);
        let mode_str = if (self.chrome_style.page_bg.r() as u32 * 299
            + self.chrome_style.page_bg.g() as u32 * 587
            + self.chrome_style.page_bg.b() as u32 * 114)
            / 1000
            < 145
        {
            "dark"
        } else {
            "light"
        };

        if self.raw_sml.contains("@theme") {
            let mut updated_lines = Vec::new();
            let mut in_theme = false;
            for line in self.raw_sml.lines() {
                let t = line.trim();
                if t.starts_with("@theme") && t.contains('{') {
                    in_theme = true;
                    updated_lines.push(line.to_string());
                    continue;
                }
                if in_theme {
                    if t.starts_with('}') {
                        in_theme = false;
                        updated_lines.push(line.to_string());
                        continue;
                    }
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    if t.starts_with("mode:") {
                        updated_lines.push(format!("{}mode: {}", indent, mode_str));
                        continue;
                    }
                    if t.starts_with("background:") {
                        updated_lines.push(format!("{}background: {}", indent, bg_hex));
                        continue;
                    }
                    if t.starts_with("surface:") {
                        updated_lines.push(format!("{}surface: {}", indent, surf_hex));
                        continue;
                    }
                    if t.starts_with("text_primary:") {
                        updated_lines.push(format!("{}text_primary: {}", indent, txt_hex));
                        continue;
                    }
                    if t.starts_with("accent:") {
                        updated_lines.push(format!("{}accent: {}", indent, acc_hex));
                        continue;
                    }
                }
                updated_lines.push(line.to_string());
            }
            self.raw_sml = updated_lines.join("\n");
        }
        self.reparse();
        self.status_toast = "✨ Stamped custom palette into active .space @theme block!".into();
    }

    fn open_load_chrome_theme_dialog(&self) {
        let dir = BrowserChromeStyle::default_config_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| self.current_base_dir.clone());
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter("JSON Colour Theme (.json)", &["json"])
                .pick_file()?;
            let res = std::fs::read_to_string(&path)
                .map(|s| (path, s))
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::LoadChromeTheme(res))
        });
    }

    fn open_save_chrome_theme_dialog(&self) {
        let dir = BrowserChromeStyle::default_config_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| self.current_base_dir.clone());
        let json_payload = self.chrome_style.to_json_pretty();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name("cosmic_chrome_theme.json")
                .add_filter("JSON Colour Theme (.json)", &["json"])
                .save_file()?;
            let res = std::fs::write(&path, json_payload.as_bytes())
                .map(|_| path)
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::SaveChromeTheme(res))
        });
    }

    fn open_pick_header_bg_image_dialog(&self) {
        let dir = desktop_dir();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter(
                    "Pictures (PNG, JPG, WebP, GIF, BMP, SVG)",
                    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg"],
                )
                .pick_file()?;
            Some(BrowserDialogOutcome::PickHeaderBgImage(path))
        });
    }

    fn open_import_bookmarks_dialog(&self) {
        let dir = desktop_dir();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter(
                    "Browser Bookmarks (HTML, JSON, Plist, CSV)",
                    &["html", "htm", "json", "plist", "xml", "csv"],
                )
                .add_filter("All Files (e.g. Chrome 'Bookmarks')", &["*"])
                .pick_file()?;
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = if ext == "plist" {
                #[cfg(target_os = "macos")]
                {
                    std::process::Command::new("/usr/bin/plutil")
                        .args(["-convert", "xml1", "-o", "-"])
                        .arg(&path)
                        .output()
                        .map_err(|e| e.to_string())
                        .and_then(|o| {
                            if o.status.success() {
                                String::from_utf8(o.stdout)
                                    .map(|s| (path.clone(), s))
                                    .map_err(|e| e.to_string())
                            } else {
                                std::fs::read_to_string(&path)
                                    .map(|s| (path.clone(), s))
                                    .map_err(|e| e.to_string())
                            }
                        })
                }
                #[cfg(not(target_os = "macos"))]
                {
                    std::fs::read_to_string(&path)
                        .map(|s| (path, s))
                        .map_err(|e| e.to_string())
                }
            } else {
                std::fs::read_to_string(&path)
                    .map(|s| (path, s))
                    .map_err(|e| e.to_string())
            };
            Some(BrowserDialogOutcome::ImportBookmarksFile(res))
        });
    }

    fn open_export_bookmarks_dialog(&self) {
        let dir = desktop_dir();
        let html_payload = self.favorites.to_netscape_html();
        let json_payload = self.favorites.to_json();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name("space_browser_favorites.html")
                .add_filter("HTML Bookmarks (.html)", &["html"])
                .add_filter("JSON Favorites (.json)", &["json"])
                .save_file()?;
            let is_json = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let payload = if is_json { &json_payload } else { &html_payload };
            let res = std::fs::write(&path, payload.as_bytes())
                .map(|_| path)
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::ExportBookmarksFile(res))
        });
    }

    fn open_import_passwords_dialog(&self) {
        let dir = desktop_dir();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .add_filter("Password Exports (CSV, JSON)", &["csv", "json", "txt"])
                .pick_file()?;
            let res = std::fs::read_to_string(&path)
                .map(|s| (path, s))
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::ImportPasswordsFile(res))
        });
    }

    fn open_export_passwords_dialog(&self) {
        let dir = desktop_dir();
        let csv_payload = self.passwords.to_chrome_compatible_csv();
        let json_payload = self.passwords.to_json();
        let ctx = self.ui_ctx.clone();
        self.dialog_queue.spawn_dialog(ctx, move || {
            let path = rfd::FileDialog::new()
                .set_directory(&dir)
                .set_file_name("space_browser_passwords.csv")
                .add_filter("CSV Passwords (.csv)", &["csv"])
                .add_filter("JSON Credentials (.json)", &["json"])
                .save_file()?;
            let is_json = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let payload = if is_json { &json_payload } else { &csv_payload };
            let res = std::fs::write(&path, payload.as_bytes())
                .map(|_| path)
                .map_err(|e| e.to_string());
            Some(BrowserDialogOutcome::ExportPasswordsFile(res))
        });
    }

    fn prune_texture_cache_if_needed(&mut self) {
        if self.texture_cache.len() > 192 {
            self.texture_cache
                .retain(|_, v| !matches!(v, CachedTexture::Failed(_)));
            let cur_seq = self.tex_access_seq;
            let usage_ref = &self.texture_usage;
            self.texture_cache.retain(|k, v| {
                if matches!(v, CachedTexture::Loading) {
                    return true;
                }
                if let Some((hits, last_seq)) = usage_ref.get(k) {
                    *hits >= 3 || cur_seq.saturating_sub(*last_seq) < 64
                } else {
                    false
                }
            });
            self.texture_usage
                .retain(|k, _| self.texture_cache.contains_key(k));
            let _ = prune_media_cache_keep_frequent(180, 96 * 1024 * 1024);
        }
    }

    fn drain_loaded_images(&mut self, ctx: &egui::Context) {
        let (batch, has_more) = {
            if let Ok(mut guard) = self.pending_images.lock() {
                let take_n = guard.len().min(12);
                let items: Vec<LoadedImageResult> = guard.drain(..take_n).collect();
                let more = !guard.is_empty();
                (items, more)
            } else {
                (Vec::new(), false)
            }
        };

        for item in batch {
            match item.result {
                Ok((width, height, pixels)) => {
                    let tex = load_gpu_safe_texture(ctx, &item.key, width, height, &pixels);
                    self.texture_cache
                        .insert(item.key, CachedTexture::Ready(tex));
                }
                Err(reason) => {
                    self.texture_cache
                        .insert(item.key, CachedTexture::Failed(reason));
                }
            }
        }

        if has_more {
            ctx.request_repaint();
        }
    }

    fn request_or_get_texture(&mut self, ctx: &egui::Context, raw_src: &str) -> Option<TextureHandle> {
        self.request_or_get_texture_with_mode(ctx, raw_src, false)
    }

    fn request_or_get_texture_with_mode(
        &mut self,
        ctx: &egui::Context,
        raw_src: &str,
        full_res: bool,
    ) -> Option<TextureHandle> {
        let resolved = self.resolve_media_src(raw_src);
        if resolved.is_empty() {
            return None;
        }
        let cache_key = if full_res {
            format!("{}#full", resolved)
        } else {
            resolved.clone()
        };

        self.tex_access_seq = self.tex_access_seq.wrapping_add(1);
        let seq = self.tex_access_seq;
        let usage = self.texture_usage.entry(cache_key.clone()).or_insert((0, seq));
        usage.0 = usage.0.saturating_add(1);
        usage.1 = seq;

        if let Some(entry) = self.texture_cache.get(&cache_key) {
            return match entry {
                CachedTexture::Ready(h) => Some(h.clone()),
                _ => None,
            };
        }

        // 1. Inline `data:image/...` URI -> recode into normalized `.png` inside temp folder!
        if resolved.starts_with("data:") {
            if let Some(temp_png) = recode_data_uri_to_temp_file_with_mode(&resolved, full_res) {
                if let Ok(recoded) = load_or_recode_local_image_with_mode(&temp_png, full_res) {
                    let handle = load_gpu_safe_texture(
                        ctx,
                        &cache_key,
                        recoded.width,
                        recoded.height,
                        &recoded.pixels,
                    );
                    self.texture_cache
                        .insert(cache_key, CachedTexture::Ready(handle.clone()));
                    return Some(handle);
                }
            }
            self.texture_cache.insert(
                cache_key,
                CachedTexture::Failed("Skipped spacer or unsupported data URI".into()),
            );
            return None;
        }

        // 2. Remote `http://` or `https://` -> enqueue on persistent 16-worker connection-pooled loader (recodes to temp PNG!)
        if resolved.starts_with("http://") || resolved.starts_with("https://") {
            self.texture_cache
                .insert(cache_key.clone(), CachedTexture::Loading);
            ImageLoaderPool::global().enqueue_with_mode(
                &cache_key,
                &resolved,
                self.current_base_url.as_ref(),
                full_res,
                Arc::clone(&self.pending_images),
                Some(Arc::clone(&self.in_flight_images)),
                ctx,
            );
            return None;
        }

        // 3. Local filesystem path (including `/tmp/space_browser_media_cache/img_<hash>.png` or local WebP/JPEG/SVG!)
        let candidate = self.resolve_local_path(&resolved);
        match load_or_recode_local_image_with_mode(&candidate, full_res) {
            Ok(recoded) => {
                let handle = load_gpu_safe_texture(
                    ctx,
                    &cache_key,
                    recoded.width,
                    recoded.height,
                    &recoded.pixels,
                );
                self.texture_cache
                    .insert(cache_key, CachedTexture::Ready(handle.clone()));
                Some(handle)
            }
            Err(err) => {
                self.texture_cache
                    .insert(cache_key, CachedTexture::Failed(err));
                None
            }
        }
    }

    fn request_or_get_animated_gif_frame(
        &mut self,
        ctx: &egui::Context,
        raw_src: &str,
        time: f64,
    ) -> Option<TextureHandle> {
        let resolved = self.resolve_media_src(raw_src);
        let base_no_q = resolved.split(&['?', '#'][..]).next().unwrap_or(&resolved);
        if !base_no_q.to_ascii_lowercase().ends_with(".gif")
            || resolved.starts_with("http://")
            || resolved.starts_with("https://")
            || resolved.starts_with("data:")
        {
            return None;
        }
        let candidate = self.resolve_local_path(&resolved);
        if !self.gif_cache.contains_key(&resolved) {
            let decoded = try_decode_animated_gif_file(&candidate);
            self.gif_cache.insert(resolved.clone(), decoded);
        }
        let anim = self.gif_cache.get(&resolved)?.as_ref()?;
        if anim.frames.len() <= 1 || anim.total_duration_ms == 0 {
            return None;
        }
        let elapsed_ms = ((time.max(0.0) * 1000.0) as u64) % anim.total_duration_ms.max(1);
        let mut acc = 0u64;
        let mut frame_idx = 0usize;
        let mut delay_ms = 60u64;
        for (idx, fr) in anim.frames.iter().enumerate() {
            let d = (fr.delay_ms as u64).max(20);
            if elapsed_ms < acc + d {
                frame_idx = idx;
                delay_ms = d;
                break;
            }
            acc += d;
        }
        ctx.request_repaint_after(Duration::from_millis(delay_ms.clamp(20, 250)));
        let frame_key = format!("{}#gif_f{}", resolved, frame_idx);
        if let Some(handle) = self.gif_frame_textures.get(&frame_key) {
            return Some(handle.clone());
        }
        let fr = &anim.frames[frame_idx];
        let handle = load_gpu_safe_texture(ctx, &frame_key, anim.width, anim.height, &fr.pixels);
        self.gif_frame_textures
            .insert(frame_key, handle.clone());
        Some(handle)
    }

    fn handle_directory_submission(&mut self, submit_url: &str) {
        let mut params: HashMap<String, String> = self.state.clone();
        if let Ok(parsed) = Url::parse(submit_url) {
            for (k, v) in parsed.query_pairs() {
                params.insert(k.to_string(), v.to_string());
            }
        }
        let title = params
            .get("sub_title")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let url = params
            .get("sub_url")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() || url.is_empty() || url == "https://" {
            self.address_bar = "space://spacelist.space".into();
            self.status_toast =
                "⚠ Please provide both a Site Title and a .space URL to register!".into();
            return;
        }
        let cat_raw = params
            .get("sub_category")
            .cloned()
            .unwrap_or_else(|| "Webrings & Portals".into());
        let cat = crate::directory::DirectoryCategory::from_raw(&cat_raw);
        let author = params
            .get("sub_author")
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Independent Creator".into());
        let tags: Vec<String> = params
            .get("sub_tags")
            .cloned()
            .unwrap_or_default()
            .split([',', ';'])
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let description = params
            .get("sub_desc")
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Community-submitted Spatial Web (.space) site.".into());
        let space_uri = if url.starts_with("space://") {
            url.clone()
        } else if let Some(rest) = url.strip_prefix("https://") {
            format!("space://{}", rest)
        } else if let Some(rest) = url.strip_prefix("http://") {
            format!("space://{}", rest)
        } else {
            format!("space://{}", url)
        };

        let reg_path = self.current_base_dir.join("directory").join("registry.sml");
        let mut entries = if reg_path.exists() {
            std::fs::read_to_string(&reg_path)
                .ok()
                .and_then(|raw| {
                    crate::directory::extract_entries_from_sml(&raw, "https://spacelist.space").ok()
                })
                .filter(|v| !v.is_empty())
                .unwrap_or_else(crate::directory::default_seed_entries)
        } else {
            crate::directory::default_seed_entries()
        };

        entries.push(crate::directory::RegistryEntry {
            id: crate::directory::RegistryEntry::slug_id(&title, &url),
            title: title.clone(),
            url: url.clone(),
            space_uri,
            category: cat,
            category_label: cat.display_name().to_string(),
            author,
            version: "0.9.0".into(),
            tags,
            description,
            verified: true,
            peer_portals: Vec::new(),
        });

        let index = crate::directory::DirectoryIndex::from_entries(entries);
        let _ = crate::directory::write_directory_artifacts(&index, &self.current_base_dir);
        self.current_base_url = None;
        self.address_bar = "space://spacelist.space".into();
        self.raw_sml = index.to_spacelist_portal_sml();
        self.reparse();
        self.state
            .insert("active_category".into(), cat.slug().to_string());
        self.status_toast = format!(
            "✔ Registered '{}' in SpacePages Directory & updated registry.sml!",
            title
        );
    }

    fn eval_single_clause(&self, clause: &str) -> bool {
        let c = clause.trim().trim_matches('"');
        if c.is_empty() {
            return true;
        }
        if let Some((lhs, rhs)) = c.split_once("==") {
            let key = lhs.trim().strip_prefix("@state.").unwrap_or(lhs.trim());
            let expected = rhs.trim().trim_matches('"').trim_matches('\'');
            return self.state.get(key).map(|v| v.as_str()) == Some(expected);
        }
        if let Some((lhs, rhs)) = c.split_once("!=") {
            let key = lhs.trim().strip_prefix("@state.").unwrap_or(lhs.trim());
            let expected = rhs.trim().trim_matches('"').trim_matches('\'');
            return self.state.get(key).map(|v| v.as_str()) != Some(expected);
        }
        true
    }

    fn eval_condition(&self, cond: &str) -> bool {
        let c = cond.trim().trim_matches('"');
        if c.contains("||") || c.contains("&&") {
            return c.split("||").any(|or_branch| {
                or_branch
                    .split("&&")
                    .all(|and_clause| self.eval_single_clause(and_clause))
            });
        }
        self.eval_single_clause(c)
    }

    fn check_visibility(&self, node: &SmlNode) -> bool {
        if node.bool_prop("hidden", false) || node.kind == "registry" || node.kind == "@registry" {
            return false;
        }
        if let Some(cond) = node.attr_or_prop("visible_if") {
            if !self.eval_condition(cond) {
                return false;
            }
        }
        // Live reactive search filtering for Directory `card` entries when `@state.search_query` is active!
        if node.kind == "card"
            && (node.raw_prop_clean("badge").is_some()
                || node.raw_prop_clean("tags").is_some()
                || node.bool_prop("searchable", false))
        {
            if let Some(q) = self.state.get("search_query") {
                let q_trimmed = q.trim();
                if !q_trimmed.is_empty() {
                    let haystack = format!(
                        "{} {} {} {} {} {}",
                        node.title.as_deref().unwrap_or(""),
                        node.raw_prop_clean("badge").unwrap_or_default(),
                        node.raw_prop_clean("author").unwrap_or_default(),
                        node.raw_prop_clean("tags").unwrap_or_default(),
                        node.raw_prop_clean("href").unwrap_or_default(),
                        node.plain_text()
                    )
                    .to_ascii_lowercase();
                    for tok in q_trimmed.split_whitespace() {
                        if !haystack.contains(&tok.to_ascii_lowercase()) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    fn collect_form_fields(&mut self, node: &SmlNode, fields: &mut Vec<String>) {
        if matches!(node.kind.as_str(), "input" | "textarea" | "select") {
            let input_type = node
                .raw_prop_clean("type")
                .unwrap_or_else(|| "text".into())
                .to_ascii_lowercase();
            if let Some(name) = node.raw_prop_clean("name") {
                if !name.is_empty() {
                    if input_type == "hidden" {
                        let def_val = node.raw_prop_clean("value").unwrap_or_default();
                        self.state.entry(name.clone()).or_insert(def_val);
                    }
                    if !matches!(
                        input_type.as_str(),
                        "submit" | "reset" | "button" | "image" | "file"
                    ) && !fields.contains(&name)
                    {
                        fields.push(name);
                    }
                }
            }
        }
        for child in &node.children {
            self.collect_form_fields(child, fields);
        }
    }

    fn submit_active_form(&mut self, submit_btn_kv: Option<(String, String)>) -> bool {
        let Some((action_raw, fields)) = self.active_form_spec.clone() else {
            return false;
        };
        let trimmed_action = action_raw.trim();
        let target_base = if trimmed_action.is_empty() {
            self.current_base_url
                .as_ref()
                .map(|u| u.as_str().to_string())
                .unwrap_or_else(|| self.address_bar.clone())
        } else if trimmed_action.starts_with("space://mesh.queue/submit") {
            trimmed_action.to_string()
        } else {
            self.normalize_address_target(trimmed_action)
        };

        // Step 5: Route Offline `.space` Submissions to Encrypted Store-and-Forward `PersistentQueue`
        let is_explicit_mesh_portal = target_base.starts_with("space://mesh.queue/submit");
        let target_mesh_dom = extract_mesh_domain_from_url(&target_base)
            .or_else(|| extract_mesh_domain_from_url(&self.address_bar));
        let should_queue_offline = is_explicit_mesh_portal
            || target_mesh_dom.as_deref().is_some_and(|dom| {
                self.dns_node.resolve(dom).is_err()
                    || matches!(
                        self.current_mesh_status(),
                        MeshStatus::OfflineQueued | MeshStatus::ServingMirror
                    )
            });

        if should_queue_offline {
            let mut dest_dom = target_mesh_dom.unwrap_or_else(|| "offline.space".to_string());
            let mut dest_path = Url::parse(&target_base)
                .ok()
                .map(|u| u.path().to_string())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| "/".to_string());

            if is_explicit_mesh_portal {
                if let Ok(parsed_q) = Url::parse(&target_base) {
                    for (k, v) in parsed_q.query_pairs() {
                        if k == "dest" && !v.trim().is_empty() {
                            dest_dom = v.into_owned();
                        } else if k == "path" && !v.trim().is_empty() {
                            dest_path = v.into_owned();
                        }
                    }
                }
            }

            let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
            let mut field_pairs = Vec::new();
            for field in &fields {
                if let Some(val) = self.state.get(field) {
                    field_pairs.push(format!("\"{}\":\"{}\"", esc(field), esc(val)));
                }
            }
            if let Some((ref bk, ref bv)) = submit_btn_kv {
                if !bk.is_empty() {
                    field_pairs.push(format!("\"{}\":\"{}\"", esc(bk), esc(bv)));
                }
            }
            let json_payload = format!(
                "{{\"type\":\"form_submit\",\"dest\":\"{}\",\"path\":\"{}\",\"fields\":{{{}}}}}",
                esc(&dest_dom),
                esc(&dest_path),
                field_pairs.join(",")
            );
            match self.submit_to_mesh_or_queue(&dest_dom, &dest_path, json_payload.as_bytes()) {
                Ok(_) => {
                    if is_explicit_mesh_portal {
                        let toast_keep = self.status_toast.clone();
                        let node_pk_hex =
                            pubkey_to_hex(&self.node_Identity.verifying_key().to_bytes());
                        self.raw_sml = build_offline_mesh_portal_sml(
                            &dest_dom,
                            &dest_path,
                            self.packet_queue.pending_count(),
                            &node_pk_hex,
                        );
                        self.reparse();
                        self.status_toast = toast_keep;
                    }
                }
                Err(e) => {
                    self.status_toast = format!("✖ Mesh queue error: {}", e);
                }
            }
            return true;
        }

        let Ok(mut url) = Url::parse(&target_base) else {
            return false;
        };
        {
            let mut qp = url.query_pairs_mut();
            for field in &fields {
                if let Some(val) = self.state.get(field) {
                    qp.append_pair(field, val);
                }
            }
            if let Some((bk, bv)) = submit_btn_kv {
                if !bk.is_empty() {
                    qp.append_pair(&bk, &bv);
                }
            }
        }
        let final_url = url.to_string();
        self.status_toast = format!("🔍 Submitting form → {}", final_url);
        self.pending_ctx_actions
            .push(DeferredUiAction::Navigate(final_url));
        true
    }

    fn node_matches_active_state(&self, node: &SmlNode) -> bool {
        if let Some(set_expr) = node.raw_prop_clean("set") {
            let mut checked = 0usize;
            for pair in set_expr.split(';') {
                if let Some((k, v)) = pair.split_once('=') {
                    let key = k.trim().strip_prefix("@state.").unwrap_or(k.trim());
                    let expected = v.trim().trim_matches('"').trim_matches('\'');
                    if self.state.get(key).map(|s| s.as_str()) != Some(expected) {
                        return false;
                    }
                    checked += 1;
                }
            }
            if checked > 0 {
                return true;
            }
        }
        false
    }

    fn trigger_button_action(&mut self, node: &SmlNode) {
        let mut handled_mutation = false;
        let mut scroll_target: Option<String> = None;

        // Live Declarative SQLite Mutation (`sql: "UPDATE ..."`, `db: "zen_cms_demo.sqlite"`)
        if let Some(raw_sql) = node
            .raw_prop_clean("sql")
            .or_else(|| node.raw_prop_clean("sql_exec"))
        {
            let mut interpolated = raw_sql;
            for (k, v) in &self.state {
                let token = format!("{{{{{}}}}}", k);
                if interpolated.contains(&token) {
                    let sql_safe = v.replace('\'', "''");
                    interpolated = interpolated.replace(&token, &sql_safe);
                }
            }
            let db_target = node
                .raw_prop_clean("db")
                .or_else(|| node.raw_prop_clean("database"))
                .unwrap_or_else(|| "zen_cms_demo.sqlite".to_string());
            let base_dir = self
                .current_base_url
                .as_ref()
                .and_then(|u| u.to_file_path().ok())
                .and_then(|p| p.parent().map(|d| d.to_path_buf()));
            let cfg = crate::sql_db::SqlConnectionConfig {
                driver: crate::sql_db::SqlDriver::Sqlite,
                connection_target: db_target,
                auth_token_or_user: String::new(),
                password: String::new(),
            };
            match crate::sql_db::execute_sql_query(&cfg, &interpolated, base_dir.as_deref()) {
                Ok(_) => {
                    self.sql_table_cache.clear();
                    self.status_toast =
                        "✔ SQLite updated! Live linked page now shows your changes.".into();
                    handled_mutation = true;
                }
                Err(err) => {
                    self.status_toast = format!("⚠ SQLite update failed: {}", err);
                    handled_mutation = true;
                }
            }
        }

        if let Some(set_expr) = node.raw_prop_clean("set") {
            for pair in set_expr.split(';') {
                if let Some((k, v)) = pair.split_once('=') {
                    let key = k
                        .trim()
                        .strip_prefix("@state.")
                        .unwrap_or(k.trim())
                        .to_string();
                    let val = v.trim().trim_matches('"').to_string();
                    if Self::is_section_jump_state_key(&key) {
                        scroll_target = Some(val.clone());
                    }
                    self.status_toast = format!("✔ State updated: {} = {}", key, val);
                    self.state.insert(key, val);
                    handled_mutation = true;
                }
            }
        }
        // Declarative `.scm` Bootstrap / jQuery `action: "set(key, \"val\")"` and `action: "toggle(key)"`
        if let Some(act_expr) = node.raw_prop_clean("action") {
            for stmt in act_expr.split(';') {
                let st = stmt.trim();
                let st_lc = st.to_ascii_lowercase();
                if st_lc.starts_with("set(") && st.ends_with(')') {
                    let inner = &st[4..st.len() - 1];
                    if let Some((k, v)) = inner.split_once(',') {
                        let key = k
                            .trim()
                            .trim_matches('"')
                            .strip_prefix("@state.")
                            .unwrap_or(k.trim().trim_matches('"'))
                            .to_string();
                        let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
                        if !key.is_empty() {
                            self.state.insert(key.clone(), val.clone());
                            self.status_toast = format!("✔ {} = {}", key, val);
                            handled_mutation = true;
                        }
                    }
                } else if st_lc.starts_with("toggle(") && st.ends_with(')') {
                    let key = st[7..st.len() - 1]
                        .trim()
                        .trim_matches('"')
                        .strip_prefix("@state.")
                        .unwrap_or(st[7..st.len() - 1].trim().trim_matches('"'))
                        .to_string();
                    if !key.is_empty() {
                        let cur = self
                            .state
                            .get(&key)
                            .map(|s| s.trim().to_ascii_lowercase())
                            .unwrap_or_default();
                        let next = if cur == "true" || cur == "1" || cur == "yes" || cur == "on" {
                            "false"
                        } else {
                            "true"
                        };
                        self.state.insert(key.clone(), next.to_string());
                        self.status_toast = format!("🔀 Toggled {} → {}", key, next);
                        handled_mutation = true;
                    }
                }
            }
        }
        if let Some(st) = scroll_target {
            self.request_anchor_scroll(st);
        }
        if let Some(btn_type) = node.raw_prop_clean("type") {
            match btn_type.to_ascii_lowercase().as_str() {
                "reset" => {
                    if let Some((_, ref fields)) = self.active_form_spec {
                        if !fields.is_empty() {
                            for f in fields {
                                if let Some(init_v) = self.initial_state.get(f).cloned() {
                                    self.state.insert(f.clone(), init_v);
                                } else {
                                    self.state.insert(f.clone(), String::new());
                                }
                            }
                            self.status_toast = "↺ Form fields reset to initial defaults".into();
                            return;
                        }
                    }
                    self.state = self.initial_state.clone();
                    self.status_toast = "↺ Form state reset to initial defaults".into();
                    return;
                }
                "submit" => {
                    let submit_kv = node.raw_prop_clean("name").map(|n| {
                        let v = node
                            .raw_prop_clean("value")
                            .or_else(|| node.title.clone())
                            .unwrap_or_default();
                        (n, v)
                    });
                    if !self.submit_active_form(submit_kv) {
                        self.status_toast = "✔ Form submitted cleanly to active @state!".into();
                    }
                    return;
                }
                _ => {}
            }
        }
        if let Some(action) = node.raw_prop_clean("action") {
            if let Some((k, v)) = action.split_once('=') {
                let key = k
                    .trim()
                    .strip_prefix("@state.")
                    .unwrap_or(k.trim())
                    .to_string();
                let val = v.trim().trim_matches('"').to_string();
                if Self::is_section_jump_state_key(&key) {
                    self.request_anchor_scroll(val.clone());
                }
                self.state.insert(key.clone(), val.clone());
                self.status_toast = format!("✔ Action: {} = {}", key, val);
                handled_mutation = true;
            } else {
                match action.as_str() {
                    "open_external_browser" => {
                        let ext_target = self
                            .pending_external_url
                            .clone()
                            .unwrap_or_else(|| self.address_bar.clone());
                        let _ = webbrowser::open(&ext_target);
                        self.status_toast = format!("🌐 Opened in Web Browser: {}", ext_target);
                        handled_mutation = true;
                    }
                    "recode_html_in_ide" => {
                        self.open_pending_html_in_ide();
                        return;
                    }
                    "set_stage" | "set_bio" => {
                        self.state.insert("active_tab".into(), "stage".into());
                        self.request_anchor_scroll("stage");
                        self.status_toast = "Switched view: stage".into();
                        handled_mutation = true;
                    }
                    "set_music" => {
                        self.state.insert("active_tab".into(), "music".into());
                        self.request_anchor_scroll("music");
                        self.status_toast = "Switched view: music".into();
                        handled_mutation = true;
                    }
                    "set_gallery" => {
                        self.state.insert("active_tab".into(), "gallery".into());
                        self.request_anchor_scroll("gallery");
                        self.status_toast = "Switched view: gallery".into();
                        handled_mutation = true;
                    }
                    "set_verse1" => {
                        self.state.insert("current_verse".into(), "Verse I".into());
                        handled_mutation = true;
                    }
                    "set_verse2" => {
                        self.state.insert("current_verse".into(), "Verse II".into());
                        handled_mutation = true;
                    }
                    "play_master_stem" | "toggle_audio" => {
                        self.toggle_track(
                            "01. Galaxy Rotating & Stardust Dissolve (Master Stem)",
                            "media/galaxy_soundscape.wav",
                        );
                        self.status_toast =
                            "🎵 Toggled Cosmic Synth & Stardust Audio Bus (Master Stem)".into();
                        handled_mutation = true;
                    }
                    "play_conservatory_stem" => {
                        self.toggle_track(
                            "02. Autumn's Approach (Conservatory Reference)",
                            "audio/autumns_approach.flac",
                        );
                        self.status_toast =
                            "🎵 Toggled Conservatory Reference Stem (FLAC)".into();
                        handled_mutation = true;
                    }
                    other => {
                        self.status_toast = format!("⚡ Triggered action: {}", other);
                        handled_mutation = true;
                    }
                }
            }
        }
        if let Some(href) = node.clean_prop("href").or_else(|| node.clean_prop("target")) {
            let trimmed_href = href.trim();
            if !trimmed_href.is_empty()
                && !trimmed_href.starts_with('_')
                && !(handled_mutation && trimmed_href == "#")
            {
                self.navigate_to(trimmed_href);
            }
        }
    }

    const CARD_H_OVERHEAD: f32 = 38.0_f32;

    fn card_frame(&self) -> egui::Frame {
        egui::Frame::none()
            .fill(self.theme.surface)
            .stroke(Stroke::new(1.0_f32, self.theme.border))
            .rounding(Rounding::same(12.0_f32))
            .inner_margin(egui::Margin::same(18.0_f32))
    }

    fn subtle_section_frame(&self) -> egui::Frame {
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 6))
            .stroke(Stroke::new(1.0_f32, self.theme.border))
            .rounding(Rounding::same(8.0_f32))
            .inner_margin(egui::Margin::same(12.0_f32))
    }

    fn render_grid(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, grid: &SmlNode, time: f64) {
        let avail_w = ui.available_width().max(120.0_f32);
        let gap = grid
            .resolve_dim_px("gap", avail_w)
            .unwrap_or(16.0_f32)
            .clamp(0.0_f32, avail_w * 0.25_f32);
        let explicit_max_w = grid
            .f32_prop("max_width")
            .or_else(|| grid.f32_prop("width"))
            .filter(|&w| w >= 160.0_f32);
        let lock_middle = grid.bool_prop("lock_middle", false)
            || grid
                .raw_prop_clean("position")
                .map(|p| p.eq_ignore_ascii_case("center"))
                .unwrap_or(false);
        let grid_bg = grid
            .attr_or_prop("background")
            .map(|c| parse_sml_color(c, Color32::TRANSPARENT));
        let grid_bg_img = grid.raw_prop_clean("bg_image");
        let grid_bg_mode = grid
            .raw_prop_clean("bg_mode")
            .unwrap_or_else(|| "cover".into());
        let grid_pad = grid.f32_prop("padding").unwrap_or(0.0_f32).clamp(0.0, 48.0);

        if explicit_max_w.is_none()
            && !lock_middle
            && grid_bg.is_none()
            && grid_bg_img.is_none()
            && grid_pad <= 0.5_f32
        {
            self.render_span_aware_blocks(ctx, ui, &grid.children, gap, true, time);
            return;
        }

        let target_w = explicit_max_w
            .map(|w| w.min(avail_w).max(200.0_f32))
            .unwrap_or(avail_w);
        let left_pad = if lock_middle && avail_w > target_w + 1.0_f32 {
            ((avail_w - target_w) * 0.5_f32).floor()
        } else {
            0.0_f32
        };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            if left_pad > 0.5_f32 {
                ui.add_space(left_pad);
            }
            let bg_tex = grid_bg_img
                .as_deref()
                .and_then(|s| self.request_or_get_texture(ctx, s));
            let bg_shape_idx = if bg_tex.is_some() {
                Some(ui.painter().add(egui::Shape::Noop))
            } else {
                None
            };
            let mut frame = egui::Frame::none().inner_margin(egui::Margin::same(grid_pad));
            if let Some(bg) = grid_bg {
                frame = frame.fill(bg);
            }
            let f_resp = frame.show(ui, |ui| {
                let inner_w = (target_w - grid_pad * 2.0_f32).max(120.0_f32);
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, 0.0_f32),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        self.render_span_aware_blocks(ctx, ui, &grid.children, gap, true, time);
                    },
                );
            });
            if let (Some(idx), Some(ref tex)) = (bg_shape_idx, &bg_tex) {
                let shapes = crate::theme::build_wallpaper_shapes_clipped(
                    f_resp.response.rect,
                    ui.clip_rect(),
                    tex,
                    &grid_bg_mode,
                    255,
                );
                if !shapes.is_empty() {
                    ui.painter().set(idx, egui::Shape::Vec(shapes));
                }
            }
        });
    }

    fn render_span_aware_blocks(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        children: &[SmlNode],
        gap: f32,
        always_add_row_gap: bool,
        time: f64,
    ) {
        let total_width = ui.available_width().max(120.0_f32);
        let stack_narrow = total_width < 460.0_f32;
        let col_w = ((total_width - 11.0_f32 * gap) / 12.0_f32).max(8.0_f32);

        let mut idx = 0usize;
        let mut rendered_any_row = false;
        while idx < children.len() {
            let mut row: Vec<&SmlNode> = Vec::new();
            let mut current_span = 0usize;

            while idx < children.len() {
                let cand = &children[idx];
                if cand.kind.starts_with('@') || !self.check_visibility(cand) {
                    idx += 1;
                    continue;
                }
                let s = if stack_narrow {
                    12
                } else {
                    cand.span().clamp(1, 12)
                };
                let cur_used_pct = (current_span as f32 / 12.0_f32) * 100.0_f32;
                let cand_x_pct = cand
                    .resolve_dim_px("offset_x", total_width)
                    .map(|px| (px / total_width) * 100.0_f32);
                let prev_blocks_side_by_side = row.len() == 1
                    && row[0].attr_or_prop("offset_x").is_some()
                    && row[0]
                        .resolve_dim_px("offset_x", total_width)
                        .map(|px| (px / total_width) * 100.0_f32)
                        .unwrap_or(0.0_f32)
                        > 2.0_f32;
                let cand_overlaps_prev = !row.is_empty()
                    && cand_x_pct
                        .map(|pct| pct < cur_used_pct - 2.0_f32)
                        .unwrap_or(false);
                if (current_span + s > 12 || prev_blocks_side_by_side || cand_overlaps_prev)
                    && !row.is_empty()
                {
                    break;
                }
                row.push(cand);
                current_span += s;
                idx += 1;
                if current_span >= 12 {
                    break;
                }
            }

            if row.is_empty() {
                break;
            }
            if rendered_any_row {
                ui.add_space(gap);
            }
            rendered_any_row = true;

            if row.len() == 1
                && (stack_narrow
                    || row[0].span() >= 12
                    || row[0].attr_or_prop("offset_x").is_some())
            {
                ui.allocate_ui_with_layout(
                    Vec2::new(total_width, 0.0_f32),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(total_width);
                        ui.set_max_width(total_width);
                        self.render_sml_node(ctx, ui, row[0], time);
                    },
                );
            } else {
                let is_snap_candidate = |n: &SmlNode| -> bool {
                    matches!(
                        n.kind.as_str(),
                        "panel"
                            | "card"
                            | "deck"
                            | "gallery"
                            | "video"
                            | "portals"
                            | "guestbook"
                            | "sql_table"
                            | "datatable"
                            | "sql"
                            | "compare"
                            | "image_map"
                            | "map_image"
                            | "mapped_image"
                            | "hero"
                            | "section"
                            | "article"
                            | "aside"
                            | "div"
                            | "box"
                            | "container"
                    )
                };
                let row_auto_snap = row.len() >= 2
                    && (row.iter().any(|w| {
                        w.bool_prop("snap_vertical", false)
                            || w.bool_prop("equal_height", false)
                            || w.bool_prop("match_height", false)
                    }) || (row.iter().all(|w| is_snap_candidate(w))
                        && row
                            .iter()
                            .any(|w| w.f32_prop("min_height").unwrap_or(0.0_f32) > 20.0_f32)));
                let row_snap_id = ui.next_auto_id().with((
                    "row_vsnap_max_h",
                    (self.zoom * 100.0_f32).round() as i32,
                ));
                let cached_row_max_h = if row_auto_snap {
                    ctx.data(|d| d.get_temp::<f32>(row_snap_id))
                        .unwrap_or(0.0_f32)
                } else {
                    0.0_f32
                };

                // Guarantee the sum of column widths + inter-column gaps NEVER exceeds `total_width`
                let row_gaps = (row.len().saturating_sub(1) as f32) * gap;
                let max_cols_sum = (total_width - row_gaps).max(40.0_f32);
                let mut raw_widths: Vec<f32> = row
                    .iter()
                    .map(|w| {
                        let s = w.span().clamp(1, 12);
                        (s as f32 * col_w + (s.saturating_sub(1) as f32) * gap).max(32.0_f32)
                    })
                    .collect();
                let sum_raw: f32 = raw_widths.iter().sum();
                if sum_raw > max_cols_sum && sum_raw > 0.0_f32 {
                    let scale = max_cols_sum / sum_raw;
                    for rw in &mut raw_widths {
                        *rw = (*rw * scale).floor().max(24.0_f32);
                    }
                } else if current_span == 12 && !raw_widths.is_empty() {
                    // Snap the final column of a full 12-span row so right edges align flush without floating-point drift
                    let prev_sum: f32 = raw_widths[..raw_widths.len() - 1].iter().sum();
                    if let Some(last_w) = raw_widths.last_mut() {
                        *last_w = (max_cols_sum - prev_sum).max(24.0_f32);
                    }
                }

                let mut measured_natural_max_h = 0.0_f32;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (&widget, outer_w) in row.iter().zip(raw_widths.into_iter()) {
                        let needs_snap_override = row_auto_snap && is_snap_candidate(widget);
                        let strip_multi_col_ox =
                            row.len() >= 2 && widget.attr_or_prop("offset_x").is_some();
                        let mut eff_storage: Option<SmlNode> =
                            if needs_snap_override || strip_multi_col_ox {
                                let mut w = widget.clone();
                                if needs_snap_override {
                                    if cached_row_max_h > 24.0_f32 {
                                        w.set_attr_clean(
                                            "min_height",
                                            format!("{:.1}px", cached_row_max_h),
                                        );
                                    } else {
                                        w.attrs.remove("min_height");
                                        w.props.remove("min_height");
                                    }
                                }
                                if strip_multi_col_ox {
                                    w.attrs.remove("offset_x");
                                    w.props.remove("offset_x");
                                }
                                Some(w)
                            } else {
                                None
                            };
                        let eff_widget: &SmlNode = eff_storage.as_ref().unwrap_or(widget);
                        let prev_filler = self.current_col_snap_filler;
                        self.current_col_snap_filler = 0.0_f32;
                        let col_resp = ui.allocate_ui_with_layout(
                            Vec2::new(outer_w, 0.0_f32),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(outer_w);
                                ui.set_max_width(outer_w);
                                ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                                self.render_sml_node(ctx, ui, eff_widget, time);
                            },
                        );
                        let _ = &mut eff_storage;
                        let added_filler = self.current_col_snap_filler;
                        self.current_col_snap_filler = prev_filler;
                        let natural_col_h =
                            (col_resp.response.rect.height() - added_filler).max(20.0_f32);
                        if natural_col_h > measured_natural_max_h {
                            measured_natural_max_h = natural_col_h;
                        }
                    }
                });
                if row_auto_snap && measured_natural_max_h > 24.0_f32 {
                    let target_h = measured_natural_max_h.ceil();
                    if cached_row_max_h <= 1.0_f32 || (target_h - cached_row_max_h).abs() > 3.0_f32 {
                        ctx.data_mut(|d| d.insert_temp(row_snap_id, target_h));
                        ctx.request_repaint();
                    }
                }
            }
        }
        if rendered_any_row && always_add_row_gap {
            ui.add_space(gap);
        }
    }

    fn is_inline_kind(kind: &str) -> bool {
        matches!(
            kind,
            "span" | "strong" | "b" | "em" | "i" | "u" | "ins" | "del" | "s" | "strike" | "mark"
                | "small" | "sub" | "sup" | "code" | "kbd" | "samp" | "var" | "cite" | "dfn"
                | "abbr" | "time" | "q" | "bdi" | "bdo" | "link" | "a" | "br" | "wbr" | "svg"
        )
    }

    fn render_image_widget(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        click_href: Option<&str>,
    ) {
        let raw_src = node
            .clean_prop("src")
            .or_else(|| {
                node.children
                    .iter()
                    .find_map(|c| c.clean_prop("src").or_else(|| c.clean_prop("srcset")))
            })
            .unwrap_or_default();
        let resolved_src = self.resolve_media_src(&raw_src);
        let own_href = node
            .clean_prop("href")
            .or_else(|| node.clean_prop("target"))
            .filter(|h| !h.trim().is_empty() && !h.starts_with('_'));
        let effective_href_owned: Option<String> = click_href
            .map(|s| s.to_string())
            .or_else(|| own_href.map(|h| self.normalize_address_target(&h)))
            .filter(|h| !h.trim().is_empty());
        let effective_href = effective_href_owned.as_deref();

        let alt = node
            .raw_prop_clean("alt")
            .or_else(|| node.title.clone())
            .unwrap_or_else(|| "Image".into());
        let in_horiz_row = ui.layout().is_horizontal();
        let is_centered = !in_horiz_row
            && (ui.layout().horizontal_align() == egui::Align::Center
                || node
                    .raw_prop_clean("align")
                    .map(|a| a.eq_ignore_ascii_case("center"))
                    .unwrap_or(false)
                || node
                    .raw_prop_clean("position")
                    .map(|p| {
                        matches!(
                            p.to_ascii_lowercase().as_str(),
                            "center" | "middle" | "hold_middle"
                        )
                    })
                    .unwrap_or(false)
                || node.bool_prop("lock_middle", false));
        let fit_mode = node
            .raw_prop_clean("fit")
            .or_else(|| node.raw_prop_clean("object_fit"))
            .unwrap_or_else(|| "contain".into())
            .to_ascii_lowercase();
        let img_radius = node.f32_prop("radius").unwrap_or(0.0_f32).clamp(0.0_f32, 64.0_f32);

        let max_row_w = ui.max_rect().width().max(32.0_f32);
        let avail_w = if in_horiz_row && ui.layout().main_wrap() {
            max_row_w
        } else {
            ui.available_width().max(24.0_f32)
        };
        let full_res = node.bool_prop("full_resolution", false);
        let explicit_width = node.raw_prop_clean("width");
        let explicit_px_w = node.explicit_px_prop("width");
        let explicit_px_h = node.explicit_px_prop("height");
        let desired_w = node
            .resolve_dim_px("width", avail_w)
            .map(|w| {
                if explicit_px_w.is_some() {
                    (w * self.zoom).clamp(16.0_f32, avail_w)
                } else {
                    w.clamp(24.0_f32, avail_w)
                }
            })
            .unwrap_or(avail_w);

        let sense = Sense::click();
        let now_t = ctx.input(|i| i.time);
        let loaded_tex = self
            .request_or_get_animated_gif_frame(ctx, &raw_src, now_t)
            .or_else(|| self.request_or_get_texture_with_mode(ctx, &raw_src, full_res));

        if let Some(tex) = loaded_tex {
            let tex_size = tex.size_vec2();
            let aspect = if tex_size.y > 0.0_f32 {
                tex_size.x / tex_size.y
            } else {
                1.6_f32
            };
            // Let wide/banner images or `fit: cover|fill` images fill `desired_w`, while keeping smaller inline graphics at zoomed pixel width
            let zoomed_natural_w = tex_size.x * self.zoom;
            let final_w = if explicit_width.is_none()
                && !matches!(fit_mode.as_str(), "cover" | "fill" | "stretch")
                && zoomed_natural_w < desired_w
            {
                if tex_size.x >= 420.0_f32 {
                    desired_w
                } else {
                    zoomed_natural_w.clamp(24.0_f32, avail_w)
                }
            } else {
                desired_w
            };
            let final_h = if let Some(eh) = explicit_px_h {
                let zoomed_eh = eh * self.zoom;
                let scaled_h = match explicit_px_w {
                    Some(ew)
                        if ew * self.zoom > final_w + 0.5_f32
                            && !matches!(fit_mode.as_str(), "cover") =>
                    {
                        zoomed_eh * (final_w / (ew * self.zoom).max(1.0_f32))
                    }
                    _ => zoomed_eh,
                };
                scaled_h.clamp(16.0_f32, 960.0_f32)
            } else {
                (final_w / aspect).clamp(20.0_f32, 960.0_f32)
            };

            let side_pad = if is_centered && avail_w > final_w {
                (avail_w - final_w) * 0.5_f32
            } else {
                0.0_f32
            };

            let paint_image_in_ui = |ui: &mut egui::Ui| -> egui::Response {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(final_w, final_h), sense);
                let box_aspect = final_w / final_h.max(1.0_f32);
                let (draw_rect, uv_rect) = match fit_mode.as_str() {
                    "cover" => {
                        let uv = if (aspect - box_aspect).abs() < 0.005_f32 {
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32))
                        } else if aspect > box_aspect {
                            let vis_u = (box_aspect / aspect).clamp(0.05_f32, 1.0_f32);
                            let u0 = (1.0_f32 - vis_u) * 0.5_f32;
                            Rect::from_min_max(
                                Pos2::new(u0, 0.0_f32),
                                Pos2::new(u0 + vis_u, 1.0_f32),
                            )
                        } else {
                            let vis_v = (aspect / box_aspect).clamp(0.05_f32, 1.0_f32);
                            let v0 = (1.0_f32 - vis_v) * 0.5_f32;
                            Rect::from_min_max(
                                Pos2::new(0.0_f32, v0),
                                Pos2::new(1.0_f32, v0 + vis_v),
                            )
                        };
                        (rect, uv)
                    }
                    "fill" | "stretch" => (
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                    ),
                    _ if explicit_px_h.is_some() => {
                        // `contain` inside definable `width` x `height` frame (preserves aspect ratio on resize!)
                        let (cw, ch) = if aspect > box_aspect {
                            (final_w, (final_w / aspect).min(final_h))
                        } else {
                            ((final_h * aspect).min(final_w), final_h)
                        };
                        if let Some(bg_raw) = node.attr_or_prop("background") {
                            let bg_col = parse_sml_color(bg_raw, Color32::TRANSPARENT);
                            if bg_col.a() > 0 {
                                ui.painter()
                                    .rect_filled(rect, Rounding::same(img_radius), bg_col);
                            }
                        }
                        (
                            Rect::from_center_size(rect.center(), Vec2::new(cw, ch)),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                        )
                    }
                    _ => (
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                    ),
                };

                ui.painter()
                    .image(tex.id(), draw_rect, uv_rect, Color32::WHITE);
                if img_radius > 0.5_f32 || node.f32_prop("border_width").is_some() {
                    let bw = node.f32_prop("border_width").unwrap_or(1.0_f32);
                    let bc = node
                        .attr_or_prop("border_color")
                        .map(|c| parse_sml_color(c, self.theme.border))
                        .unwrap_or(self.theme.border);
                    ui.painter()
                        .rect_stroke(rect, Rounding::same(img_radius), Stroke::new(bw, bc));
                }
                if r.hovered() && effective_href.is_some() {
                    ui.painter().rect_stroke(
                        rect.expand(1.5_f32),
                        Rounding::same(img_radius.max(4.0_f32)),
                        Stroke::new(2.0_f32, self.theme.accent),
                    );
                }
                r
            };

            let resp = if in_horiz_row {
                paint_image_in_ui(ui)
            } else {
                ui.horizontal(|ui| {
                    if side_pad > 0.5_f32 {
                        ui.add_space(side_pad);
                    }
                    paint_image_in_ui(ui)
                })
                .inner
            };

            let src_for_menu = resolved_src.clone();
            let href_for_menu = effective_href_owned.clone();
            resp.context_menu(|ui| {
                if ui.button("⬇ Save Image to Downloads").clicked() {
                    self.pending_ctx_actions
                        .push(DeferredUiAction::DownloadDefault {
                            url: src_for_menu.clone(),
                            suggested_name: None,
                        });
                    ui.close_menu();
                }
                if ui.button("📂 Save Image As… (Choose Folder)").clicked() {
                    self.pending_ctx_actions
                        .push(DeferredUiAction::DownloadSaveAs {
                            url: src_for_menu.clone(),
                            suggested_name: None,
                        });
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("📋 Copy Image URL").clicked() {
                    write_os_clipboard(ctx, &src_for_menu);
                    ui.close_menu();
                }
                if let Some(href) = &href_for_menu {
                    ui.separator();
                    if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() {
                        self.pending_ctx_actions
                            .push(DeferredUiAction::OpenLinkInNewTab(href.clone()));
                        ui.close_menu();
                    }
                    if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() {
                        self.pending_ctx_actions
                            .push(DeferredUiAction::Navigate(href.clone()));
                        ui.close_menu();
                    }
                    if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                        write_os_clipboard(ctx, href);
                        ui.close_menu();
                    }
                }
            });

            if let Some(href) = effective_href {
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    self.status_toast = format!("🔗 {}", href);
                }
                if resp.clicked() {
                    let target = href.to_string();
                    self.navigate_to(&target);
                }
                resp.on_hover_text(format!("{} → {}", alt, href));
            } else {
                resp.on_hover_text(format!("{} (Right-click to Save Image)", alt));
            }
        } else {
            let status_entry = self.texture_cache.get(&resolved_src);
            let placeholder_w = (desired_w - 24.0_f32).clamp(36.0_f32, (avail_w - 24.0_f32).max(36.0_f32));
            match status_entry {
                Some(CachedTexture::Loading) => {
                    egui::Frame::none()
                        .fill(self.theme.surface)
                        .stroke(Stroke::new(1.0_f32, self.theme.border))
                        .rounding(Rounding::same(8.0_f32))
                        .inner_margin(egui::Margin::symmetric(12.0_f32, 10.0_f32))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(placeholder_w, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(placeholder_w);
                                    ui.set_max_width(placeholder_w);
                                    ui.add(
                                        egui::Label::new(self.styled_text(
                                            format!("⏳ Loading: {}…", alt),
                                            &self.theme.font_body,
                                            11.5_f32,
                                            self.theme.text_muted,
                                        ))
                                        .wrap_mode(TextWrapMode::Wrap),
                                    );
                                },
                            );
                        });
                }
                Some(CachedTexture::Failed(reason)) => {
                    let err_msg = reason.clone();
                    let resp = self
                        .subtle_section_frame()
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(placeholder_w, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(placeholder_w);
                                    ui.set_max_width(placeholder_w);
                                    ui.add(
                                        egui::Label::new(self.styled_text(
                                            format!("🖼 {}", alt),
                                            &self.theme.font_body,
                                            11.5_f32,
                                            self.theme.text_muted,
                                        ))
                                        .wrap_mode(TextWrapMode::Wrap),
                                    );
                                },
                            );
                        })
                        .response;
                    resp.on_hover_text(err_msg);
                }
                _ => {}
            }
        }
    }

    fn render_svg_node(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        click_href: Option<&str>,
    ) {
        let w = node.f32_prop("width").unwrap_or(22.0_f32).clamp(14.0_f32, 240.0_f32);
        let h = node.f32_prop("height").unwrap_or(22.0_f32).clamp(14.0_f32, 240.0_f32);
        if w <= 1.0_f32 || h <= 1.0_f32 {
            return;
        }
        let sense = if click_href.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let pad = if click_href.is_some() { 4.0_f32 } else { 0.0_f32 };
        let (outer_rect, resp) =
            ui.allocate_exact_size(Vec2::new(w + pad * 2.0_f32, h + pad * 2.0_f32), sense);
        let rect = outer_rect.shrink(pad);
        let painter = ui.painter_at(outer_rect);

        if resp.hovered() && click_href.is_some() {
            let hover_bg = if self.theme.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 24)
            } else {
                Color32::from_rgba_unmultiplied(60, 64, 67, 22)
            };
            painter.circle_filled(
                outer_rect.center(),
                outer_rect.width().min(outer_rect.height()) * 0.5_f32,
                hover_bg,
            );
        }

        let icon_col = node
            .attr_or_prop("color")
            .map(|c| parse_sml_color(c, self.theme.text_muted))
            .unwrap_or_else(|| {
                if self.theme.is_dark {
                    self.theme.text_primary
                } else {
                    Color32::from_rgb(95, 99, 104)
                }
            });

        let icon_kind = node
            .raw_prop_clean("icon")
            .unwrap_or_else(|| "vector".into())
            .to_ascii_lowercase();
        let c = rect.center();
        let dim = rect.width().min(rect.height());

        match icon_kind.as_str() {
            "apps" => {
                let step = dim * 0.27_f32;
                let dot_r = (dim * 0.085_f32).clamp(1.4_f32, 2.8_f32);
                for r_idx in -1..=1 {
                    for c_idx in -1..=1 {
                        painter.circle_filled(
                            c + Vec2::new(c_idx as f32 * step, r_idx as f32 * step),
                            dot_r,
                            icon_col,
                        );
                    }
                }
            }
            "search" => {
                let lens_c = c - Vec2::new(dim * 0.08_f32, dim * 0.08_f32);
                let lens_r = (dim * 0.27_f32).max(3.5_f32);
                painter.circle_stroke(lens_c, lens_r, Stroke::new(1.8_f32, icon_col));
                let p1 = lens_c + Vec2::new(lens_r * 0.72_f32, lens_r * 0.72_f32);
                let p2 = c + Vec2::new(dim * 0.34_f32, dim * 0.34_f32);
                painter.line_segment([p1, p2], Stroke::new(1.9_f32, icon_col));
            }
            "menu" => {
                let half_w = dim * 0.34_f32;
                for dy in [-0.24_f32, 0.0_f32, 0.24_f32] {
                    let y = c.y + dy * dim;
                    painter.line_segment(
                        [Pos2::new(c.x - half_w, y), Pos2::new(c.x + half_w, y)],
                        Stroke::new(1.8_f32, icon_col),
                    );
                }
            }
            "close" => {
                let d = dim * 0.28_f32;
                painter.line_segment(
                    [c - Vec2::new(d, d), c + Vec2::new(d, d)],
                    Stroke::new(1.8_f32, icon_col),
                );
                painter.line_segment(
                    [c + Vec2::new(-d, d), c + Vec2::new(d, -d)],
                    Stroke::new(1.8_f32, icon_col),
                );
            }
            "mic" => {
                let cap_rect = Rect::from_center_size(
                    c - Vec2::new(0.0_f32, dim * 0.08_f32),
                    Vec2::new(dim * 0.26_f32, dim * 0.46_f32),
                );
                painter.rect_filled(cap_rect, dim * 0.13_f32, icon_col);
                painter.line_segment(
                    [
                        Pos2::new(c.x, c.y + dim * 0.22_f32),
                        Pos2::new(c.x, c.y + dim * 0.38_f32),
                    ],
                    Stroke::new(1.7_f32, icon_col),
                );
            }
            "camera" => {
                let body = Rect::from_center_size(c, Vec2::new(dim * 0.68_f32, dim * 0.50_f32));
                painter.rect_stroke(body, 3.0_f32, Stroke::new(1.6_f32, icon_col));
                painter.circle_filled(c, (dim * 0.13_f32).max(2.0_f32), icon_col);
            }
            _ => {
                let r = (dim * 0.30_f32).max(4.0_f32);
                let pts = vec![
                    Pos2::new(c.x, c.y - r),
                    Pos2::new(c.x + r, c.y),
                    Pos2::new(c.x, c.y + r),
                    Pos2::new(c.x - r, c.y),
                    Pos2::new(c.x, c.y - r),
                ];
                painter.add(egui::Shape::line(pts, Stroke::new(1.6_f32, icon_col)));
                painter.circle_filled(c, 1.8_f32, icon_col);
            }
        }

        let tip = node
            .title
            .clone()
            .or_else(|| node.raw_prop_clean("alt"))
            .or_else(|| node.raw_prop_clean("aria-label"));
        if let Some(href) = click_href {
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                if !href.is_empty() {
                    self.status_toast = format!("🔗 {}", href);
                }
            }
            if resp.clicked() && !href.is_empty() {
                let target = href.to_string();
                self.navigate_to(&target);
            }
            if let Some(t) = tip {
                resp.on_hover_text(format!("{} → {}", t, href));
            } else if !href.is_empty() {
                resp.on_hover_text(href);
            }
        } else if let Some(t) = tip {
            resp.on_hover_text(t);
        }
    }

    fn ensure_readable_fg(fg: Color32, bg: Color32) -> Color32 {
        if bg.a() < 64 {
            return fg;
        }
        let fg_l =
            0.2126_f32 * (fg.r() as f32) + 0.7152_f32 * (fg.g() as f32) + 0.0722_f32 * (fg.b() as f32);
        let bg_l =
            0.2126_f32 * (bg.r() as f32) + 0.7152_f32 * (bg.g() as f32) + 0.0722_f32 * (bg.b() as f32);
        if (fg_l - bg_l).abs() >= 72.0_f32 {
            fg
        } else if bg_l > 135.0_f32 {
            Color32::from_rgb(32, 33, 36)
        } else {
            Color32::from_rgb(248, 250, 252)
        }
    }

    fn link_children_are_pure_text(node: &SmlNode) -> bool {
        node.children.iter().all(|c| {
            matches!(
                c.kind.as_str(),
                "span" | "strong" | "b" | "em" | "i" | "u" | "small" | "mark" | "code" | "sub" | "sup"
            ) && Self::link_children_are_pure_text(c)
        })
    }

    fn render_link_node(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        default_font: &str,
        base_size: f32,
        time: f64,
    ) {
        let font = self.resolve_node_font(node, default_font);
        let size = node.f32_prop("size").unwrap_or(base_size);
        let raw_href = node
            .clean_prop("href")
            .or_else(|| node.clean_prop("target"))
            .unwrap_or_default();
        let pre_resolved = if !raw_href.is_empty()
            && !raw_href.starts_with('#')
            && self.current_base_url.is_some()
        {
            resolve_url_against_base(&raw_href, self.current_base_url.as_ref())
        } else {
            raw_href.clone()
        };
        let resolved_href = self.normalize_address_target(&pre_resolved);
        let download_attr = node.raw_prop_clean("download");
        let targets_space_doc = is_space_document_url_or_name(&resolved_href)
            || download_attr
                .as_deref()
                .map(is_space_document_url_or_name)
                .unwrap_or(false);
        let is_download_link = !targets_space_doc
            && (download_attr.is_some() || is_likely_download_file_url(&resolved_href));
        let suggested_dl_name = download_attr.filter(|v| !v.is_empty() && v != "true");
        let is_btn_variant = node
            .raw_prop_clean("variant")
            .map(|v| v.eq_ignore_ascii_case("button"))
            .unwrap_or(false);

        let pure_text_children =
            !node.children.is_empty() && Self::link_children_are_pure_text(node);

        // If the `link` wraps `image`, `svg`, or block children (e.g. `<a href="..."><div><img src="..."><span>Title</span></div></a>`), render them!
        let has_rich_children = !node.children.is_empty() && !pure_text_children;
        if has_rich_children {
            for child in &node.children {
                self.render_link_descendant(
                    ctx,
                    ui,
                    node,
                    child,
                    &resolved_href,
                    is_download_link,
                    suggested_dl_name.as_deref(),
                    &font,
                    size,
                    time,
                );
            }
        }

        let txt = if let Some(t) = &node.title {
            t.clone()
        } else if pure_text_children {
            node.plain_text()
        } else {
            node.body_text.join(" ")
        };

        if !txt.trim().is_empty() || !has_rich_children {
            let label = if txt.trim().is_empty() {
                if let Some(aria) = node
                    .raw_prop_clean("alt")
                    .or_else(|| node.raw_prop_clean("aria-label"))
                {
                    aria
                } else if resolved_href.is_empty() {
                    "Link".to_string()
                } else {
                    resolved_href.clone()
                }
            } else {
                txt
            };

            let resp = if is_btn_variant {
                let is_state_active = self.node_matches_active_state(node)
                    || node.bool_prop("active", false)
                    || node.bool_prop("selected", false);
                let btn_fill = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, self.theme.accent))
                    .unwrap_or_else(|| {
                        if self.theme.is_dark {
                            self.theme.accent
                        } else {
                            Color32::from_rgb(26, 115, 232)
                        }
                    });
                let raw_btn_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, Color32::WHITE))
                    .unwrap_or_else(|| {
                        if self.theme.is_dark {
                            Color32::from_rgb(15, 18, 24)
                        } else {
                            Color32::WHITE
                        }
                    });
                let btn_fg = Self::ensure_readable_fg(raw_btn_fg, btn_fill);
                let border_w = if is_state_active {
                    node.f32_prop("border_width").unwrap_or(1.5_f32).max(1.5_f32)
                } else {
                    node.f32_prop("border_width").unwrap_or(0.0_f32)
                };
                let border_col = if is_state_active {
                    self.theme.accent
                } else {
                    node.attr_or_prop("border_color")
                        .map(|c| parse_sml_color(c, self.theme.border))
                        .unwrap_or(self.theme.border)
                };
                let btn_radius = node.f32_prop("radius").unwrap_or(6.0_f32).clamp(0.0_f32, 32.0_f32);
                self.render_rollover_button(
                    ctx,
                    ui,
                    Some(node),
                    label,
                    &font,
                    size,
                    true,
                    btn_fill,
                    btn_fg,
                    border_w,
                    border_col,
                    btn_radius,
                    Vec2::new(84.0_f32, 32.0_f32),
                )
            } else {
                let default_link_col = self.resolve_node_link_color(node);
                let link_col = node
                    .attr_or_prop("link_color")
                    .or_else(|| node.attr_or_prop("color"))
                    .map(|c| parse_sml_color(c, default_link_col))
                    .unwrap_or(default_link_col);
                let hover_col = node
                    .attr_or_prop("hover_color")
                    .map(|c| parse_sml_color(c, link_col))
                    .unwrap_or_else(|| {
                        Color32::from_rgb(
                            link_col.r().saturating_add(32),
                            link_col.g().saturating_add(24),
                            link_col.b().saturating_add(36),
                        )
                    });
                let link_hover_id = ui.next_auto_id().with("txt_link_hover");
                let prev_hov = ctx.data(|d| d.get_temp::<bool>(link_hover_id)).unwrap_or(false);
                let active_col = if prev_hov { hover_col } else { link_col };
                let show_underline = node.bool_prop("underline", true) || prev_hov;
                let mut rt = self.styled_node_text(node, label, &font, size, active_col);
                if show_underline {
                    rt = rt.underline();
                }
                if prev_hov {
                    if let Some(hbg) = node.attr_or_prop("hover_background") {
                        rt = rt.background_color(parse_sml_color(hbg, Color32::TRANSPARENT));
                    }
                }
                let r = ui.add(egui::Label::new(rt).sense(Sense::click()));
                let now_hov = r.hovered();
                if now_hov != prev_hov {
                    ctx.data_mut(|d| d.insert_temp(link_hover_id, now_hov));
                    ctx.request_repaint();
                }
                if now_hov {
                    ui.painter().rect_filled(
                        r.rect.expand2(Vec2::new(3.0_f32, 1.5_f32)),
                        Rounding::same(3.0_f32),
                        Color32::from_rgba_unmultiplied(
                            hover_col.r(),
                            hover_col.g(),
                            hover_col.b(),
                            22,
                        ),
                    );
                }
                r
            };

            let href_menu = resolved_href.clone();
            let dl_name_menu = suggested_dl_name.clone();
            resp.context_menu(|ui| {
                if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() && !href_menu.is_empty() {
                    self.pending_ctx_actions
                        .push(DeferredUiAction::OpenLinkInNewTab(href_menu.clone()));
                    ui.close_menu();
                }
                if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() && !href_menu.is_empty() {
                    self.pending_ctx_actions
                        .push(DeferredUiAction::Navigate(href_menu.clone()));
                    ui.close_menu();
                }
                if !href_menu.is_empty() {
                    if ui.button("⬇ Download Link to Downloads").clicked() {
                        self.pending_ctx_actions
                            .push(DeferredUiAction::DownloadDefault {
                                url: href_menu.clone(),
                                suggested_name: dl_name_menu.clone(),
                            });
                        ui.close_menu();
                    }
                    if ui.button("📂 Download Link As… (Choose Folder)").clicked() {
                        self.pending_ctx_actions
                            .push(DeferredUiAction::DownloadSaveAs {
                                url: href_menu.clone(),
                                suggested_name: dl_name_menu.clone(),
                            });
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                    write_os_clipboard(ctx, &href_menu);
                    self.status_toast = format!("📋 Copied link: {}", href_menu);
                    ui.close_menu();
                }
            });

            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                if !resolved_href.is_empty() {
                    self.status_toast = format!("🔗 {}", resolved_href);
                } else if let Some(set_expr) = node.raw_prop_clean("set") {
                    self.status_toast = format!("⚡ set {}", set_expr);
                } else if let Some(act_expr) = node.raw_prop_clean("action") {
                    self.status_toast = format!("⚡ action {}", act_expr);
                }
            }
            if resp.clicked() {
                if node.raw_prop_clean("set").is_some() || node.raw_prop_clean("action").is_some() {
                    self.trigger_button_action(node);
                } else if !resolved_href.is_empty() {
                    if is_download_link {
                        self.start_download_default(
                            ctx,
                            &resolved_href,
                            suggested_dl_name.as_deref(),
                        );
                    } else {
                        self.navigate_to(&resolved_href);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_link_descendant(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        parent_link: &SmlNode,
        child: &SmlNode,
        resolved_href: &str,
        is_download_link: bool,
        suggested_dl_name: Option<&str>,
        font: &str,
        size: f32,
        time: f64,
    ) {
        let parent_has_mutation = parent_link.raw_prop_clean("set").is_some()
            || parent_link.raw_prop_clean("action").is_some();
        if matches!(child.kind.as_str(), "image" | "img" | "picture") {
            let href_opt = (!resolved_href.is_empty()).then_some(resolved_href);
            self.render_image_widget(ctx, ui, child, href_opt);
        } else if child.kind == "svg" {
            let href_opt = (!resolved_href.is_empty()).then_some(resolved_href);
            self.render_svg_node(ctx, ui, child, href_opt);
        } else if matches!(
            child.kind.as_str(),
            "div" | "figure" | "span" | "section" | "article"
        ) && child
            .children
            .iter()
            .any(|gc| matches!(gc.kind.as_str(), "image" | "img" | "picture" | "svg"))
            && child.attr_or_prop("background").is_none()
        {
            for gc in &child.children {
                self.render_link_descendant(
                    ctx,
                    ui,
                    parent_link,
                    gc,
                    resolved_href,
                    is_download_link,
                    suggested_dl_name,
                    font,
                    size,
                    time,
                );
            }
            for txt in &child.body_text {
                if !txt.trim().is_empty() {
                    let link_col = child
                        .attr_or_prop("color")
                        .map(|c| parse_sml_color(c, self.theme.accent))
                        .unwrap_or(self.theme.accent);
                    let r = ui.add(
                        egui::Label::new(self.styled_node_text(child, txt, font, size, link_col))
                            .sense(Sense::click()),
                    );
                    if r.hovered() && (!resolved_href.is_empty() || parent_has_mutation) {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        if !resolved_href.is_empty() {
                            self.status_toast = format!("🔗 {}", resolved_href);
                        }
                    }
                    if r.clicked() {
                        if parent_has_mutation {
                            self.trigger_button_action(parent_link);
                        } else if !resolved_href.is_empty() {
                            if is_download_link {
                                self.start_download_default(ctx, resolved_href, suggested_dl_name);
                            } else {
                                self.navigate_to(resolved_href);
                            }
                        }
                    }
                }
            }
        } else if Self::is_inline_kind(&child.kind) {
            let scope_resp = ui.scope(|ui| {
                self.render_inline_item(ctx, ui, child, font, size, time);
            });
            let hit = scope_resp.response.interact(Sense::click());
            if hit.hovered() && (!resolved_href.is_empty() || parent_has_mutation) {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if hit.clicked() {
                if parent_has_mutation {
                    self.trigger_button_action(parent_link);
                } else if !resolved_href.is_empty() {
                    if is_download_link {
                        self.start_download_default(ctx, resolved_href, suggested_dl_name);
                    } else {
                        self.navigate_to(resolved_href);
                    }
                }
            }
        } else {
            let scope_resp = ui.scope(|ui| {
                self.render_sml_node(ctx, ui, child, time);
            });
            let hit = scope_resp.response.interact(Sense::click());
            if hit.hovered() && (!resolved_href.is_empty() || parent_has_mutation) {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if hit.clicked() {
                if parent_has_mutation {
                    self.trigger_button_action(parent_link);
                } else if !resolved_href.is_empty() {
                    if is_download_link {
                        self.start_download_default(ctx, resolved_href, suggested_dl_name);
                    } else {
                        self.navigate_to(resolved_href);
                    }
                }
            }
        }
    }

    fn render_inline_item(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        default_font: &str,
        base_size: f32,
        time: f64,
    ) {
        let font = self.resolve_node_font(node, default_font);
        let color = node
            .attr_or_prop("color")
            .map(|c| parse_sml_color(c, self.theme.text_primary))
            .unwrap_or(self.theme.text_primary);
        let size = node.f32_prop("size").unwrap_or(base_size);
        let txt = node.plain_text();

        match node.kind.as_str() {
            "br" | "wbr" => {
                ui.end_row();
            }
            "svg" => {
                self.render_svg_node(ctx, ui, node, None);
            }
            "link" | "a" => {
                self.render_link_node(ctx, ui, node, default_font, base_size, time);
            }
            "strong" | "b" => {
                ui.label(self.styled_node_text(node, txt, &font, size, color).strong());
            }
            "em" | "i" | "cite" | "dfn" | "var" => {
                ui.label(self.styled_node_text(node, txt, &font, size, color).italics());
            }
            "u" | "ins" => {
                ui.label(self.styled_node_text(node, txt, &font, size, color).underline());
            }
            "del" | "s" | "strike" => {
                ui.label(
                    self.styled_node_text(node, txt, &font, size, self.theme.text_muted)
                        .strikethrough(),
                );
            }
            "mark" => {
                ui.label(
                    self.styled_node_text(node, txt, &font, size, Color32::from_rgb(15, 23, 42))
                        .background_color(Color32::from_rgb(250, 204, 21)),
                );
            }
            "small" => {
                ui.label(self.styled_node_text(
                    node,
                    txt,
                    &font,
                    (size * 0.82).max(10.0),
                    self.theme.text_muted,
                ));
            }
            "sub" => {
                ui.label(self.styled_node_text(
                    node,
                    txt,
                    &font,
                    (size * 0.78).max(9.5),
                    self.theme.text_muted,
                ));
            }
            "sup" => {
                ui.label(self.styled_node_text(
                    node,
                    txt,
                    &font,
                    (size * 0.78).max(9.5),
                    self.theme.accent,
                ));
            }
            "code" | "samp" => {
                let mono = self.resolve_node_font(node, &self.theme.font_mono);
                let code_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, self.theme.accent))
                    .unwrap_or(self.theme.accent);
                let code_bg = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, Color32::from_rgba_unmultiplied(255, 255, 255, 18)))
                    .unwrap_or_else(|| {
                        if self.theme.is_dark {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                        } else {
                            Color32::from_rgb(241, 241, 241)
                        }
                    });
                ui.label(
                    self.styled_node_text(node, format!(" {} ", txt), &mono, (size * 0.92).max(11.0), code_fg)
                        .background_color(code_bg),
                );
            }
            "kbd" => {
                let mono = self.resolve_node_font(node, &self.theme.font_mono);
                egui::Frame::none()
                    .fill(Color32::from_rgb(30, 36, 50))
                    .stroke(Stroke::new(1.0_f32, self.theme.border))
                    .rounding(Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(5.0, 1.5))
                    .show(ui, |ui| {
                        ui.label(self.styled_node_text(
                            node,
                            txt,
                            &mono,
                            (size * 0.86).max(10.5),
                            self.theme.text_primary,
                        ));
                    });
            }
            "q" => {
                ui.label(self.styled_node_text(node, format!("“{}”", txt), &font, size, color).italics());
            }
            "abbr" => {
                let resp = ui.label(
                    self.styled_node_text(node, txt, &font, size, self.theme.accent)
                        .underline(),
                );
                if let Some(expansion) = node.raw_prop_clean("title") {
                    resp.on_hover_text(expansion);
                }
            }
            "time" => {
                let resp = ui.label(self.styled_node_text(
                    node,
                    format!("🕒 {}", txt),
                    &font,
                    (size * 0.92).max(11.0),
                    self.theme.text_muted,
                ));
                if let Some(dt) = node.raw_prop_clean("datetime") {
                    resp.on_hover_text(format!("ISO Datetime: {}", dt));
                }
            }
            _ => {
                if node.items.is_empty() {
                    if let Some(t) = &node.title {
                        let mut rt = self.styled_node_text(node, t, &font, size, color);
                        if let Some(bg) = node.attr_or_prop("background") {
                            rt = rt.background_color(parse_sml_color(bg, Color32::TRANSPARENT));
                        }
                        ui.label(rt);
                    }
                } else {
                    for item in &node.items {
                        match item {
                            SmlContentItem::Text(direct_txt) => {
                                if !direct_txt.trim().is_empty() {
                                    let mut rt =
                                        self.styled_node_text(node, direct_txt, &font, size, color);
                                    if let Some(bg) = node.attr_or_prop("background") {
                                        rt = rt.background_color(parse_sml_color(
                                            bg,
                                            Color32::TRANSPARENT,
                                        ));
                                    }
                                    ui.label(rt);
                                }
                            }
                            SmlContentItem::Child(child) => {
                                if Self::is_inline_kind(&child.kind) {
                                    self.render_inline_item(ctx, ui, child, &font, size, time);
                                } else {
                                    self.render_sml_node(ctx, ui, child, time);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_paragraph_like(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        time: f64,
    ) {
        let font = self.resolve_node_font(node, &self.theme.font_body);
        let size = node.f32_prop("size").unwrap_or(self.theme.font_size);
        let color = node
            .attr_or_prop("color")
            .map(|c| parse_sml_color(c, self.theme.text_primary))
            .unwrap_or(self.theme.text_primary);
        let align_raw = node
            .raw_prop_clean("align")
            .unwrap_or_else(|| "left".into())
            .to_ascii_lowercase();
        let align_center = align_raw == "center";
        let align_right = align_raw == "right";
        let wrap_mode = if node.bool_prop("wrap", true) {
            TextWrapMode::Wrap
        } else {
            TextWrapMode::Truncate
        };
        let margin_y = node.f32_prop("margin_y").unwrap_or(0.0_f32).clamp(0.0_f32, 48.0_f32);
        let indent_px = node.f32_prop("indent").unwrap_or(0.0_f32).clamp(0.0_f32, 240.0_f32);
        let show_bullets = node.bool_prop("bullets", false);
        let bullet_style = crate::theme::node_bullet_style(node);
        let fmt_para = |raw: &str| -> String {
            if show_bullets && !raw.trim_start().starts_with('•') {
                format!(
                    "{}  {}",
                    crate::theme::format_bullet_marker(bullet_style.as_deref(), 0),
                    raw
                )
            } else {
                raw.to_string()
            }
        };
        if margin_y > 0.5_f32 {
            ui.add_space(margin_y * 0.5_f32);
        }

        if indent_px > 0.5_f32 {
            ui.horizontal_top(|ui| {
                ui.add_space(indent_px);
                ui.vertical(|ui| {
                    if node.children.is_empty() {
                        let wrap_bool = node.bool_prop("wrap", true);
                        let avail_w = ui.available_width();
                        if let Some(t) = &node.title {
                            let ft = fmt_para(t);
                            let job = self.styled_node_aligned_job(
                                ui, node, &ft, &font, size, color, &align_raw, avail_w, wrap_bool,
                            );
                            self.render_selectable_label(
                                ctx,
                                ui,
                                egui::Label::new(job).wrap_mode(wrap_mode),
                                &ft,
                            );
                        }
                        for paragraph in &node.body_text {
                            let fp = fmt_para(paragraph);
                            let job = self.styled_node_aligned_job(
                                ui, node, &fp, &font, size, color, &align_raw, avail_w, wrap_bool,
                            );
                            self.render_selectable_label(
                                ctx,
                                ui,
                                egui::Label::new(job).wrap_mode(wrap_mode),
                                &fp,
                            );
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0_f32;
                            if show_bullets {
                                ui.label(
                                    self.styled_text("•", &font, size, self.theme.accent)
                                        .strong(),
                                );
                            }
                            if let Some(t) = &node.title {
                                ui.label(self.styled_node_text(node, t, &font, size, color));
                            }
                            for item in &node.items {
                                match item {
                                    SmlContentItem::Text(txt) => {
                                        ui.label(
                                            self.styled_node_text(node, txt, &font, size, color),
                                        );
                                    }
                                    SmlContentItem::Child(child) => {
                                        if Self::is_inline_kind(&child.kind) {
                                            self.render_inline_item(
                                                ctx, ui, child, &font, size, time,
                                            );
                                        } else {
                                            self.render_sml_node(ctx, ui, child, time);
                                        }
                                    }
                                }
                            }
                        });
                    }
                });
            });
            if margin_y > 0.5_f32 {
                ui.add_space(margin_y * 0.5_f32);
            }
            return;
        }

        if node.children.is_empty() {
            let wrap_bool = node.bool_prop("wrap", true);
            let is_justify = matches!(align_raw.as_str(), "justify" | "justified");
            if align_center || align_right || is_justify || align_raw == "centre" {
                let w = ui.available_width();
                let target_align = if align_right {
                    egui::Align::Max
                } else if align_center || align_raw == "centre" {
                    egui::Align::Center
                } else {
                    egui::Align::Min
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(w, 0.0_f32),
                    egui::Layout::top_down(target_align),
                    |ui| {
                        ui.set_max_width(w);
                        if let Some(t) = &node.title {
                            let ft = fmt_para(t);
                            let job = self.styled_node_aligned_job(
                                ui, node, &ft, &font, size, color, &align_raw, w, wrap_bool,
                            );
                            self.render_selectable_label(
                                ctx,
                                ui,
                                egui::Label::new(job).wrap_mode(wrap_mode),
                                &ft,
                            );
                        }
                        for paragraph in &node.body_text {
                            let fp = fmt_para(paragraph);
                            let job = self.styled_node_aligned_job(
                                ui, node, &fp, &font, size, color, &align_raw, w, wrap_bool,
                            );
                            self.render_selectable_label(
                                ctx,
                                ui,
                                egui::Label::new(job).wrap_mode(wrap_mode),
                                &fp,
                            );
                        }
                    },
                );
            } else {
                let avail_w = ui.available_width();
                if let Some(t) = &node.title {
                    let ft = fmt_para(t);
                    let job = self.styled_node_aligned_job(
                        ui, node, &ft, &font, size, color, &align_raw, avail_w, wrap_bool,
                    );
                    self.render_selectable_label(
                        ctx,
                        ui,
                        egui::Label::new(job).wrap_mode(wrap_mode),
                        &ft,
                    );
                }
                for paragraph in &node.body_text {
                    let fp = fmt_para(paragraph);
                    let job = self.styled_node_aligned_job(
                        ui, node, &fp, &font, size, color, &align_raw, avail_w, wrap_bool,
                    );
                    self.render_selectable_label(
                        ctx,
                        ui,
                        egui::Label::new(job).wrap_mode(wrap_mode),
                        &fp,
                    );
                }
            }
        } else if align_center && node.items.len() == 1 {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(w, 0.0_f32),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    if let SmlContentItem::Child(child) = &node.items[0] {
                        if Self::is_inline_kind(&child.kind) {
                            self.render_inline_item(ctx, ui, child, &font, size, time);
                        } else {
                            self.render_sml_node(ctx, ui, child, time);
                        }
                    }
                },
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0_f32;
                if let Some(t) = &node.title {
                    ui.label(self.styled_node_text(node, t, &font, size, color));
                }
                for item in &node.items {
                    match item {
                        SmlContentItem::Text(txt) => {
                            ui.label(self.styled_node_text(node, txt, &font, size, color));
                        }
                        SmlContentItem::Child(child) => {
                            if Self::is_inline_kind(&child.kind) {
                                self.render_inline_item(ctx, ui, child, &font, size, time);
                            } else {
                                self.render_sml_node(ctx, ui, child, time);
                            }
                        }
                    }
                }
            });
        }
        if margin_y > 0.5_f32 {
            ui.add_space(margin_y * 0.5_f32);
        }
    }

    fn render_navbar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, node: &SmlNode, time: f64) {
        let full_w = ui.available_width().max(120.0_f32);
        let use_cosmic_nav = self.theme.is_dark
            && self.chrome_style.cosmic_navbar_glow
            && node.attr_or_prop("background").is_none();
        let bar_fill = node
            .attr_or_prop("background")
            .map(|b| parse_sml_color(b, self.theme.surface))
            .unwrap_or(if use_cosmic_nav {
                Color32::TRANSPARENT
            } else {
                self.theme.surface
            });
        let active_pill_fill = if use_cosmic_nav {
            Color32::from_rgba_unmultiplied(
                self.chrome_style.navbar_active_glow.r(),
                self.chrome_style.navbar_active_glow.g(),
                self.chrome_style.navbar_active_glow.b(),
                36,
            )
        } else if self.theme.is_dark {
            Color32::from_rgba_unmultiplied(212, 175, 55, 45)
        } else {
            Color32::from_rgb(232, 227, 211)
        };
        let inactive_fg = if self.theme.is_dark {
            self.theme.text_muted
        } else {
            Color32::from_rgb(74, 74, 74)
        };
        let active_fg = if use_cosmic_nav {
            Color32::from_rgb(254, 240, 199)
        } else if self.theme.is_dark {
            self.theme.accent
        } else {
            Color32::from_rgb(28, 28, 28)
        };
        let font = self.resolve_node_font(node, &self.theme.font_body);

        let nav_bg_img = node
            .clean_prop("bg_image")
            .or_else(|| node.clean_prop("background_image"))
            .or_else(|| node.clean_prop("wallpaper"))
            .filter(|s| !s.trim().is_empty());
        let nav_bg_mode = node
            .raw_prop_clean("bg_mode")
            .or_else(|| node.raw_prop_clean("bg_repeat"))
            .unwrap_or_else(|| "cover".into());
        let nav_bg_tex = nav_bg_img
            .as_deref()
            .and_then(|s| self.request_or_get_texture_with_mode(ctx, s, node.bool_prop("full_resolution", false)));
        let is_full_bleed = node.bool_prop("full_width", false)
            || node.bool_prop("flush", false)
            || node.bool_prop("edge_to_edge", false)
            || node.f32_prop("margin_x").map(|m| m <= 0.1_f32).unwrap_or(false);
        let nav_radius = node
            .f32_prop("radius")
            .unwrap_or(if is_full_bleed { 0.0_f32 } else { 9.0_f32 })
            .clamp(0.0_f32, 48.0_f32);
        let has_explicit_border = node.attr_or_prop("border_color").is_some();
        let nav_border_col = node
            .attr_or_prop("border_color")
            .map(|c| parse_sml_color(c, self.theme.border))
            .unwrap_or(self.theme.border);
        let has_explicit_border_w = node.f32_prop("border_width").is_some();
        let nav_border_w = node
            .f32_prop("border_width")
            .unwrap_or(if has_explicit_border { 1.5_f32 } else { 1.0_f32 })
            .clamp(0.0_f32, 24.0_f32);
        let nav_stroke = if (use_cosmic_nav && !has_explicit_border && !has_explicit_border_w)
            || nav_border_col.a() == 0
            || nav_border_w <= 0.01_f32
        {
            Stroke::NONE
        } else {
            Stroke::new(nav_border_w, nav_border_col)
        };
        let nav_margin_y = node.f32_prop("margin_y").unwrap_or(0.0_f32).clamp(0.0_f32, 64.0_f32);
        if nav_margin_y > 0.5_f32 {
            ui.add_space(nav_margin_y);
        }

        let nav_bg_idx = ui.painter().add(egui::Shape::Noop);
        let frame_resp = egui::Frame::none()
            .fill(if nav_bg_tex.is_some() || is_full_bleed {
                Color32::TRANSPARENT
            } else {
                bar_fill
            })
            .rounding(Rounding::same(nav_radius))
            .stroke(if is_full_bleed { Stroke::NONE } else { nav_stroke })
            .inner_margin(egui::Margin::symmetric(20.0_f32, 10.0_f32))
            .show(ui, |ui| {
                let nav_inner_w = (full_w - 42.0_f32).max(80.0_f32);
                ui.set_width(nav_inner_w);
                ui.set_max_width(nav_inner_w);
                let nav_links: Vec<&SmlNode> = node
                    .children
                    .iter()
                    .filter(|c| c.kind == "nav_link" || c.kind == "link" || c.kind == "a")
                    .collect();
                let brand_title = node
                    .title
                    .as_deref()
                    .map(|t| t.trim())
                    .filter(|t| !t.is_empty());
                let brand_href = node
                    .clean_prop("href")
                    .or_else(|| node.clean_prop("target"))
                    .unwrap_or_default();

                let nav_align = match node
                    .attr_or_prop("align")
                    .unwrap_or("center")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "left" | "start" => egui::Align::Min,
                    "right" | "end" => egui::Align::Max,
                    _ => egui::Align::Center,
                };

                if !nav_links.is_empty() || brand_title.is_some() {
                    #[derive(Clone, Copy)]
                    enum NavItem<'a> {
                        Brand(&'a str),
                        Link(&'a SmlNode),
                    }

                    let nav_gap = 10.0_f32;
                    let btn_pad_x = ui.spacing().button_padding.x * 2.0_f32 + 6.0_f32;
                    let brand_font = self.resolve_node_font(node, &self.theme.font_heading);
                    let brand_fid =
                        resolve_font_id_with_weight(&brand_font, self.scaled(13.5_f32), true);
                    let link_fid =
                        resolve_font_id_with_weight(&font, self.scaled(13.5_f32), true);

                    let mut items_with_w: Vec<(NavItem<'_>, f32)> =
                        Vec::with_capacity(nav_links.len() + 1);
                    if let Some(brand) = brand_title {
                        let tw = ctx.fonts(|f| {
                            f.layout_no_wrap(brand.to_string(), brand_fid.clone(), Color32::WHITE)
                                .size()
                                .x
                        });
                        items_with_w.push((NavItem::Brand(brand), (tw + btn_pad_x).max(64.0_f32)));
                    }
                    for nl in &nav_links {
                        let lbl = nl.plain_text();
                        let tw = ctx.fonts(|f| {
                            f.layout_no_wrap(lbl, link_fid.clone(), Color32::WHITE)
                                .size()
                                .x
                        });
                        items_with_w.push((NavItem::Link(nl), (tw + btn_pad_x).max(48.0_f32)));
                    }

                    // Pack navbar pills into wrapped lines using exact font widths, then center/align each line!
                    let mut nav_lines: Vec<(Vec<NavItem<'_>>, f32)> = Vec::new();
                    let mut cur_line: Vec<NavItem<'_>> = Vec::new();
                    let mut cur_w = 0.0_f32;
                    let line_wrap_budget = (nav_inner_w - 24.0_f32).max(80.0_f32);
                    for (item, iw) in items_with_w {
                        let next_w = if cur_line.is_empty() {
                            iw
                        } else {
                            cur_w + nav_gap + iw
                        };
                        if !cur_line.is_empty() && next_w > line_wrap_budget {
                            nav_lines.push((cur_line, cur_w));
                            cur_line = vec![item];
                            cur_w = iw;
                        } else {
                            cur_line.push(item);
                            cur_w = next_w;
                        }
                    }
                    if !cur_line.is_empty() {
                        nav_lines.push((cur_line, cur_w));
                    }

                    for (_line_idx, (line_items, est_line_w)) in nav_lines.into_iter().enumerate() {
                        if _line_idx > 0 {
                            ui.add_space(6.0_f32);
                        }
                        let nav_line_w_id = ui.id().with((
                            "nav_line_exact_w",
                            _line_idx,
                            line_items.len(),
                            (self.zoom * 100.0_f32).round() as i32,
                        ));
                        let cached_line_w = ctx.data(|d| d.get_temp::<f32>(nav_line_w_id));
                        let safe_est_w = cached_line_w.unwrap_or(est_line_w).min(nav_inner_w);
                        let left_pad = if safe_est_w < nav_inner_w - 2.0_f32 {
                            match nav_align {
                                egui::Align::Center => {
                                    ((nav_inner_w - safe_est_w) * 0.5_f32).max(0.0_f32)
                                }
                                egui::Align::Max => {
                                    (nav_inner_w - safe_est_w - 4.0_f32).max(0.0_f32)
                                }
                                _ => 0.0_f32,
                            }
                        } else {
                            0.0_f32
                        };
                        let row_layout = egui::Layout::left_to_right(egui::Align::Center);
                        let mut measured_line_w = 0.0_f32;

                        let nav_line_h = (32.0_f32 * self.zoom).max(28.0_f32);
                        ui.allocate_ui_with_layout(
                            Vec2::new(nav_inner_w, nav_line_h),
                            row_layout,
                            |ui| {
                                ui.set_max_width(nav_inner_w);
                                let row_x = ui.cursor().min.x;
                                let h_clip = Rect::from_min_max(
                                    Pos2::new(row_x - 4.0_f32, ui.clip_rect().min.y),
                                    Pos2::new(row_x + nav_inner_w + 4.0_f32, ui.clip_rect().max.y),
                                );
                                ui.set_clip_rect(ui.clip_rect().intersect(h_clip));
                                ui.spacing_mut().item_spacing = Vec2::new(nav_gap, 6.0_f32);
                                if left_pad > 0.5_f32 {
                                    ui.add_space(left_pad);
                                }
                                let line_start_x = ui.cursor().min.x;

                                for nav_item in line_items {
                                    match nav_item {
                                        NavItem::Brand(brand) => {
                                            let default_brand_accent = if use_cosmic_nav {
                                                self.chrome_style.cyan_neon
                                            } else {
                                                self.theme.accent
                                            };
                                            let brand_accent = node
                                                .attr_or_prop("color")
                                                .map(|c| parse_sml_color(c, default_brand_accent))
                                                .unwrap_or(default_brand_accent);
                                            let brand_size = node.f32_prop("size").unwrap_or(13.5_f32);
                                            let brand_resp = self.render_rollover_button(
                                                ctx,
                                                ui,
                                                Some(node),
                                                brand,
                                                &brand_font,
                                                brand_size,
                                                true,
                                                Color32::from_rgba_unmultiplied(
                                                    brand_accent.r(),
                                                    brand_accent.g(),
                                                    brand_accent.b(),
                                                    28,
                                                ),
                                                brand_accent,
                                                if use_cosmic_nav && !has_explicit_border {
                                                    0.0_f32
                                                } else {
                                                    1.0_f32
                                                },
                                                nav_border_col,
                                                7.0_f32,
                                                Vec2::new(64.0_f32, 28.0_f32),
                                            );
                                            if use_cosmic_nav {
                                                paint_neon_halo(
                                                    ui.painter(),
                                                    brand_resp.rect,
                                                    7.0_f32,
                                                    self.chrome_style.cyan_neon,
                                                    self.chrome_style.glow_intensity,
                                                    brand_resp.hovered(),
                                                );
                                            }
                                            if brand_resp.clicked() {
                                                if node.raw_prop_clean("set").is_some()
                                                    || node.raw_prop_clean("action").is_some()
                                                {
                                                    self.trigger_button_action(node);
                                                } else if !brand_href.is_empty() {
                                                    let resolved_brand =
                                                        self.normalize_address_target(&brand_href);
                                                    self.navigate_to(&resolved_brand);
                                                    if resolved_brand.starts_with('#')
                                                        && resolved_brand
                                                            .to_ascii_lowercase()
                                                            .ends_with("=all")
                                                    {
                                                        self.request_anchor_scroll("top");
                                                    }
                                                }
                                            }
                                        }
                                        NavItem::Link(nl) => {
                                            let label = nl.plain_text();
                                            let raw_href = nl
                                                .clean_prop("href")
                                                .or_else(|| nl.clean_prop("target"))
                                                .unwrap_or_default();
                                            let resolved_href =
                                                self.normalize_address_target(&raw_href);
                                            let is_active =
                                                if let Some(set_expr) = nl.raw_prop_clean("set") {
                                                    set_expr.split(';').all(|pair| {
                                                        if let Some((k, v)) = pair.split_once('=') {
                                                            let key = k
                                                                .trim()
                                                                .strip_prefix("@state.")
                                                                .unwrap_or(k.trim());
                                                            let expected =
                                                                v.trim().trim_matches('"');
                                                            self.state.get(key).map(|s| s.as_str())
                                                                == Some(expected)
                                                        } else {
                                                            false
                                                        }
                                                    })
                                                } else if let Some(hash) =
                                                    resolved_href.strip_prefix('#')
                                                {
                                                    let clean_hash = hash.trim();
                                                    if let Some((k, v)) =
                                                        clean_hash.split_once('=')
                                                    {
                                                        let key = k
                                                            .trim()
                                                            .strip_prefix("@state.")
                                                            .unwrap_or(k.trim());
                                                        let expected = v.trim().trim_matches('"');
                                                        self.state.get(key).map(|s| s.as_str())
                                                            == Some(expected)
                                                    } else if !clean_hash.is_empty() {
                                                        let mapped =
                                                            Self::map_anchor_to_state_filter(
                                                                clean_hash,
                                                            );
                                                        let mut state_matched = None;
                                                        for sk in [
                                                            "view_mode",
                                                            "section_filter",
                                                            "cat",
                                                            "tab",
                                                            "active_tab",
                                                            "ref_section",
                                                        ] {
                                                            if let Some(curr) = self.state.get(sk)
                                                            {
                                                                state_matched =
                                                                    Some(curr == &mapped);
                                                                break;
                                                            }
                                                        }
                                                        state_matched.unwrap_or_else(|| {
                                                            nl.bool_prop("active", false)
                                                        })
                                                    } else {
                                                        nl.bool_prop("active", false)
                                                    }
                                                } else {
                                                    nl.bool_prop("active", false)
                                                };

                                            let default_fg = if is_active { active_fg } else { inactive_fg };
                                            let mut fg = nl
                                                .attr_or_prop("link_color")
                                                .or_else(|| nl.attr_or_prop("color"))
                                                .or_else(|| node.attr_or_prop("link_color"))
                                                .or_else(|| node.attr_or_prop("color"))
                                                .map(|c| parse_sml_color(c, default_fg))
                                                .unwrap_or(default_fg);
                                            if is_active {
                                                if let Some(act_fg) = nl
                                                    .attr_or_prop("active_color")
                                                    .or_else(|| nl.attr_or_prop("selected_color"))
                                                {
                                                    fg = parse_sml_color(act_fg, fg);
                                                }
                                            }
                                            let mut pill_fill = nl
                                                .attr_or_prop("background")
                                                .map(|c| parse_sml_color(c, active_pill_fill))
                                                .unwrap_or(if is_active {
                                                    active_pill_fill
                                                } else {
                                                    Color32::TRANSPARENT
                                                });
                                            if is_active {
                                                if let Some(act_bg) = nl
                                                    .attr_or_prop("active_background")
                                                    .or_else(|| nl.attr_or_prop("selected_background"))
                                                {
                                                    pill_fill = parse_sml_color(act_bg, pill_fill);
                                                }
                                            }
                                            let nl_font = self.resolve_node_font(nl, &font);
                                            let nl_size = nl
                                                .f32_prop("size")
                                                .or_else(|| node.f32_prop("size"))
                                                .unwrap_or(13.5_f32);
                                            let nl_border_col = nl
                                                .attr_or_prop("border_color")
                                                .map(|c| parse_sml_color(c, Color32::TRANSPARENT))
                                                .unwrap_or(Color32::TRANSPARENT);
                                            let nl_border_w = if nl_border_col.a() > 0 {
                                                nl.f32_prop("border_width").unwrap_or(1.0_f32)
                                            } else {
                                                0.0_f32
                                            };
                                            let resp = self.render_rollover_button(
                                                ctx,
                                                ui,
                                                Some(nl),
                                                label,
                                                &nl_font,
                                                nl_size,
                                                true,
                                                pill_fill,
                                                fg,
                                                nl_border_w,
                                                nl_border_col,
                                                7.0_f32,
                                                Vec2::new(48.0_f32, 28.0_f32),
                                            );
                                            if use_cosmic_nav && is_active {
                                                paint_neon_halo(
                                                    ui.painter(),
                                                    resp.rect,
                                                    7.0_f32,
                                                    self.chrome_style.navbar_active_glow,
                                                    self.chrome_style.glow_intensity,
                                                    resp.hovered(),
                                                );
                                            }
                                            let href_menu = resolved_href.clone();
                                            resp.context_menu(|ui| {
                                                if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked()
                                                    && !href_menu.is_empty()
                                                {
                                                    self.pending_ctx_actions.push(
                                                        DeferredUiAction::OpenLinkInNewTab(
                                                            href_menu.clone(),
                                                        ),
                                                    );
                                                    ui.close_menu();
                                                }
                                                if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked()
                                                    && !href_menu.is_empty()
                                                {
                                                    self.pending_ctx_actions.push(
                                                        DeferredUiAction::Navigate(
                                                            href_menu.clone(),
                                                        ),
                                                    );
                                                    ui.close_menu();
                                                }
                                                if !href_menu.is_empty()
                                                    && ui
                                                        .button("⬇ Download Link to Downloads")
                                                        .clicked()
                                                {
                                                    self.pending_ctx_actions.push(
                                                        DeferredUiAction::DownloadDefault {
                                                            url: href_menu.clone(),
                                                            suggested_name: None,
                                                        },
                                                    );
                                                    ui.close_menu();
                                                }
                                                if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                                                    write_os_clipboard(ctx, &href_menu);
                                                    ui.close_menu();
                                                }
                                            });
                                            if resp.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                if !resolved_href.is_empty() {
                                                    self.status_toast =
                                                        format!("🔗 {}", resolved_href);
                                                } else if let Some(set_expr) =
                                                    nl.raw_prop_clean("set")
                                                {
                                                    self.status_toast =
                                                        format!("⚡ set {}", set_expr);
                                                } else if let Some(act_expr) =
                                                    nl.raw_prop_clean("action")
                                                {
                                                    self.status_toast =
                                                        format!("⚡ action {}", act_expr);
                                                }
                                            }
                                            if resp.clicked() {
                                                if nl.raw_prop_clean("set").is_some()
                                                    || nl.raw_prop_clean("action").is_some()
                                                {
                                                    self.trigger_button_action(nl);
                                                } else if !resolved_href.is_empty() {
                                                    self.navigate_to(&resolved_href);
                                                }
                                            }
                                        }
                                    }
                                }
                                let line_end_x = ui.min_rect().right();
                                if line_end_x > line_start_x {
                                    measured_line_w = (line_end_x - line_start_x).min(nav_inner_w);
                                }
                            },
                        );
                        if measured_line_w > 1.0_f32 {
                            let prev = cached_line_w.unwrap_or(0.0_f32);
                            if (measured_line_w - prev).abs() > 1.5_f32 {
                                ctx.data_mut(|d| d.insert_temp(nav_line_w_id, measured_line_w));
                                ctx.request_repaint();
                            }
                        }
                    }
                } else {
                    self.render_aligned_inline_group(
                        ctx,
                        ui,
                        &node.children,
                        nav_align,
                        14.0_f32,
                        time,
                    );
                }
            });

        let nav_rect = if is_full_bleed {
            let clip = ui.clip_rect();
            Rect::from_min_max(
                Pos2::new(clip.left(), frame_resp.response.rect.top()),
                Pos2::new(clip.right(), frame_resp.response.rect.bottom()),
            )
        } else {
            frame_resp.response.rect
        };

        if let Some(ref tex) = nav_bg_tex {
            let shapes = crate::theme::build_wallpaper_shapes_clipped(
                nav_rect,
                ui.clip_rect(),
                tex,
                &nav_bg_mode,
                255,
            );
            if !shapes.is_empty() {
                ui.painter().set(nav_bg_idx, egui::Shape::Vec(shapes));
            }
        } else if use_cosmic_nav {
            let nav_tex = if self.chrome_style.apply_bg_image_to_navbar {
                self.chrome_style
                    .header_bg_image_path
                    .clone()
                    .and_then(|p| {
                        let resolved_banner = self.resolve_chrome_banner_src(&p);
                        self.request_or_get_texture_with_mode(ctx, &resolved_banner, false)
                    })
                    .map(|t| (t.id(), t.size_vec2()))
            } else {
                None
            };
            ui.painter().set(
                nav_bg_idx,
                build_cosmic_backdrop_shape_with_texture(
                    nav_rect,
                    nav_radius,
                    &self.chrome_style,
                    nav_tex,
                    false,
                ),
            );
            if has_explicit_border {
                if nav_border_col.a() > 0 && nav_border_w > 0.01_f32 {
                    ui.painter().rect_stroke(
                        nav_rect,
                        Rounding::same(nav_radius),
                        Stroke::new(nav_border_w, nav_border_col),
                    );
                }
            } else {
                paint_dual_cosmic_frame(
                    ui.painter(),
                    nav_rect,
                    nav_radius,
                    self.chrome_style.cyan_neon,
                    self.chrome_style.violet_neon,
                    self.chrome_style.glow_intensity,
                );
            }
        } else if is_full_bleed {
            ui.painter().set(
                nav_bg_idx,
                egui::Shape::rect_filled(nav_rect, Rounding::same(nav_radius), bar_fill),
            );
            if nav_stroke != Stroke::NONE {
                ui.painter().rect_stroke(nav_rect, Rounding::same(nav_radius), nav_stroke);
            }
        }
    }

    fn render_semantic_header_props(
        &self,
        ui: &mut egui::Ui,
        node: &SmlNode,
        text_fg: Color32,
        text_size: f32,
    ) {
        let is_hero = node.kind == "hero";
        let wrap_mode = if node.bool_prop("wrap", true) {
            TextWrapMode::Wrap
        } else {
            TextWrapMode::Truncate
        };
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);

        if let Some(badge_txt) = node.raw_prop_clean("badge") {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(
                    self.theme.accent.r(),
                    self.theme.accent.g(),
                    self.theme.accent.b(),
                    34,
                ))
                .stroke(Stroke::new(1.0_f32, self.theme.accent))
                .rounding(Rounding::same(99.0_f32))
                .inner_margin(egui::Margin::symmetric(10.0_f32, 3.0_f32))
                .show(ui, |ui| {
                    ui.label(
                        self.styled_text(badge_txt, &bf, 11.0_f32, self.theme.accent)
                            .strong(),
                    );
                });
            ui.add_space(6.0_f32);
        }

        if let Some(t) = &node.title {
            if !t.trim().is_empty() {
                let (title_sz, title_col) = if is_hero {
                    ((self.theme.heading_size * 0.95_f32).max(24.0_f32), text_fg)
                } else {
                    (
                        (text_size * 1.05_f32).max(14.0_f32),
                        if node.attr_or_prop("color").is_some() {
                            text_fg
                        } else {
                            self.theme.accent
                        },
                    )
                };
                ui.add(
                    egui::Label::new(
                        self.styled_node_text(node, t, &hf, title_sz, title_col)
                            .strong(),
                    )
                    .wrap_mode(wrap_mode),
                );
                ui.add_space(if is_hero { 6.0_f32 } else { 4.0_f32 });
            }
        }

        if let Some(headline) = node.raw_prop_clean("headline") {
            if !headline.trim().is_empty() {
                let hl_sz = if is_hero && node.title.is_none() {
                    (self.theme.heading_size * 0.95_f32).max(24.0_f32)
                } else if is_hero {
                    (self.theme.subheading_size * 1.05_f32).max(17.5_f32)
                } else {
                    (text_size * 1.18_f32).max(15.5_f32)
                };
                let hl_col = if is_hero && node.title.is_some() {
                    self.theme.accent
                } else {
                    text_fg
                };
                ui.add(
                    egui::Label::new(
                        self.styled_node_text(node, headline, &hf, hl_sz, hl_col)
                            .strong(),
                    )
                    .wrap_mode(wrap_mode),
                );
                ui.add_space(5.0_f32);
            }
        }

        if let Some(sub) = node
            .raw_prop_clean("subtitle")
            .or_else(|| node.raw_prop_clean("status"))
        {
            if !sub.trim().is_empty() {
                let sub_sz = if is_hero {
                    (text_size * 1.05_f32).max(14.5_f32)
                } else {
                    12.5_f32
                };
                ui.add(
                    egui::Label::new(self.styled_text(sub, &bf, sub_sz, self.theme.text_muted))
                        .wrap_mode(wrap_mode),
                );
                ui.add_space(6.0_f32);
            }
        }
    }

    /// Paints a 60 FPS GPU book/magazine page-turn curl animation over `vp` when
    /// `modules/pageturn.scm` is active or a `page_turn_*` link was clicked.
    fn paint_page_turn_overlay(
        &mut self,
        ctx: &egui::Context,
        ui: &egui::Ui,
        vp: Rect,
        time: f64,
    ) {
        let Some((start_opt, duration, is_prev, old_bg, old_surface)) = self.page_turn_anim else {
            return;
        };
        let t0 = match start_opt {
            Some(t) => t,
            None => {
                self.page_turn_anim = Some((Some(time), duration, is_prev, old_bg, old_surface));
                time
            }
        };
        let raw_t = ((time - t0) as f32 / duration.max(0.18_f32)).clamp(0.0_f32, 1.0_f32);
        if raw_t >= 1.0_f32 {
            self.page_turn_anim = None;
            return;
        }
        // Smooth cubic ease-in-out for physical paper inertia
        let eased = if raw_t < 0.5_f32 {
            4.0_f32 * raw_t * raw_t * raw_t
        } else {
            1.0_f32 - (-2.0_f32 * raw_t + 2.0_f32).powi(3) * 0.5_f32
        };
        let arc = (raw_t * std::f32::consts::PI).sin().clamp(0.0_f32, 1.0_f32);
        let painter = ui.painter().with_clip_rect(vp);
        let w = vp.width().max(1.0_f32);
        let curl_w = (w * 0.22_f32 * arc).clamp(6.0_f32, 220.0_f32);
        let shadow_w = (w * 0.14_f32 * arc).clamp(8.0_f32, 140.0_f32);
        let tilt = (w * 0.055_f32 * arc).clamp(0.0_f32, 48.0_f32);

        // Paper back color (slightly lighter/warmer than outgoing surface)
        let paper_back = Color32::from_rgb(
            old_surface.r().saturating_add(18),
            old_surface.g().saturating_add(16),
            old_surface.b().saturating_add(12),
        );
        let paper_hi = Color32::from_rgba_unmultiplied(255, 255, 255, (72.0_f32 * arc) as u8);

        if !is_prev {
            // Forward turn: right edge curls across to the left, revealing the new page on the right
            let fold_top_x = vp.right() - eased * w;
            let fold_bot_x = (fold_top_x - tilt).max(vp.left());

            // 1. Remaining outgoing sheet on the left of the fold
            let out_poly = vec![
                Pos2::new(vp.left(), vp.top()),
                Pos2::new(fold_top_x.max(vp.left()), vp.top()),
                Pos2::new(fold_bot_x, vp.bottom()),
                Pos2::new(vp.left(), vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(out_poly, old_bg, Stroke::NONE));

            // 2. Feathered cast shadow onto the newly revealed page to the right of the fold
            for i in 0..5 {
                let f0 = i as f32 / 5.0_f32;
                let f1 = (i + 1) as f32 / 5.0_f32;
                let alpha = ((1.0_f32 - f0).powi(2) * 105.0_f32 * arc) as u8;
                let sh_poly = vec![
                    Pos2::new(fold_top_x + shadow_w * f0, vp.top()),
                    Pos2::new(fold_top_x + shadow_w * f1, vp.top()),
                    Pos2::new(fold_bot_x + shadow_w * f1, vp.bottom()),
                    Pos2::new(fold_bot_x + shadow_w * f0, vp.bottom()),
                ];
                painter.add(egui::Shape::convex_polygon(
                    sh_poly,
                    Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
                    Stroke::NONE,
                ));
            }

            // 3. Curled back-of-page leaf folding over the spine
            let leaf_top_l = (fold_top_x - curl_w).max(vp.left());
            let leaf_bot_l = (fold_bot_x - curl_w * 1.15_f32).max(vp.left());
            let leaf_poly = vec![
                Pos2::new(leaf_top_l, vp.top()),
                Pos2::new(fold_top_x, vp.top()),
                Pos2::new(fold_bot_x, vp.bottom()),
                Pos2::new(leaf_bot_l, vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(
                leaf_poly,
                paper_back,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, (90.0_f32 * arc) as u8)),
            ));

            // 4. Specular highlight along the curved paper cylinder
            let hi_poly = vec![
                Pos2::new((fold_top_x - curl_w * 0.42_f32).max(vp.left()), vp.top()),
                Pos2::new((fold_top_x - curl_w * 0.14_f32).max(vp.left()), vp.top()),
                Pos2::new((fold_bot_x - curl_w * 0.16_f32).max(vp.left()), vp.bottom()),
                Pos2::new((fold_bot_x - curl_w * 0.48_f32).max(vp.left()), vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(hi_poly, paper_hi, Stroke::NONE));

            // 5. Crisp spine crease line
            painter.line_segment(
                [Pos2::new(fold_top_x, vp.top()), Pos2::new(fold_bot_x, vp.bottom())],
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (110.0_f32 * arc) as u8)),
            );
        } else {
            // Backward turn: left edge curls across to the right, revealing the previous page on the left
            let fold_top_x = vp.left() + eased * w;
            let fold_bot_x = (fold_top_x + tilt).min(vp.right());

            let out_poly = vec![
                Pos2::new(fold_top_x.min(vp.right()), vp.top()),
                Pos2::new(vp.right(), vp.top()),
                Pos2::new(vp.right(), vp.bottom()),
                Pos2::new(fold_bot_x, vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(out_poly, old_bg, Stroke::NONE));

            for i in 0..5 {
                let f0 = i as f32 / 5.0_f32;
                let f1 = (i + 1) as f32 / 5.0_f32;
                let alpha = ((1.0_f32 - f0).powi(2) * 105.0_f32 * arc) as u8;
                let sh_poly = vec![
                    Pos2::new(fold_top_x - shadow_w * f1, vp.top()),
                    Pos2::new(fold_top_x - shadow_w * f0, vp.top()),
                    Pos2::new(fold_bot_x - shadow_w * f0, vp.bottom()),
                    Pos2::new(fold_bot_x - shadow_w * f1, vp.bottom()),
                ];
                painter.add(egui::Shape::convex_polygon(
                    sh_poly,
                    Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
                    Stroke::NONE,
                ));
            }

            let leaf_top_r = (fold_top_x + curl_w).min(vp.right());
            let leaf_bot_r = (fold_bot_x + curl_w * 1.15_f32).min(vp.right());
            let leaf_poly = vec![
                Pos2::new(fold_top_x, vp.top()),
                Pos2::new(leaf_top_r, vp.top()),
                Pos2::new(leaf_bot_r, vp.bottom()),
                Pos2::new(fold_bot_x, vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(
                leaf_poly,
                paper_back,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, (90.0_f32 * arc) as u8)),
            ));

            let hi_poly = vec![
                Pos2::new((fold_top_x + curl_w * 0.14_f32).min(vp.right()), vp.top()),
                Pos2::new((fold_top_x + curl_w * 0.42_f32).min(vp.right()), vp.top()),
                Pos2::new((fold_bot_x + curl_w * 0.48_f32).min(vp.right()), vp.bottom()),
                Pos2::new((fold_bot_x + curl_w * 0.16_f32).min(vp.right()), vp.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(hi_poly, paper_hi, Stroke::NONE));

            painter.line_segment(
                [Pos2::new(fold_top_x, vp.top()), Pos2::new(fold_bot_x, vp.bottom())],
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (110.0_f32 * arc) as u8)),
            );
        }

        ctx.request_repaint();
    }

    fn render_sml_node(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        time: f64,
    ) {
        if matches!(
            node.kind.as_str(),
            "@module" | "module" | "@use" | "use" | "@preset" | "preset" | "@import" | "import"
        ) {
            return;
        }
        if !self.check_visibility(node) {
            return;
        }

        if let Some(motion) = self.scm_registry.resolve_motion(node) {
            // 1. Continuous Infinite Marquee Ticker (`motion: "marquee"`)
            if motion.kind == "marquee" && !node.children.is_empty() {
                let avail_w = ui.available_width().max(120.0_f32);
                let band_h = node.f32_prop("height").unwrap_or(40.0_f32).clamp(24.0, 120.0);
                let (band_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, band_h), Sense::hover());
                let bg = node
                    .attr_or_prop("background")
                    .map(|c| parse_sml_color(c, Color32::TRANSPARENT))
                    .unwrap_or(Color32::TRANSPARENT);
                if bg != Color32::TRANSPARENT {
                    ui.painter().rect_filled(band_rect, Rounding::same(8.0), bg);
                }
                let speed = motion.speed.clamp(12.0_f32, 240.0_f32);
                let est_item_w = 138.0_f32;
                let loop_w = ((node.children.len() as f32) * est_item_w).max(avail_w);
                let offset = ((time as f32) * speed) % loop_w;
                let mut clip_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(band_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                clip_ui.set_clip_rect(ui.clip_rect().intersect(band_rect));
                for pass in 0..2 {
                    let start_x = band_rect.left() - offset + (pass as f32) * loop_w;
                    let pass_rect = Rect::from_min_size(
                        Pos2::new(start_x, band_rect.top()),
                        Vec2::new(loop_w + 60.0_f32, band_h),
                    );
                    let mut row_ui = clip_ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(pass_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    row_ui.set_clip_rect(ui.clip_rect().intersect(band_rect));
                    row_ui.spacing_mut().item_spacing.x = 18.0_f32;
                    for child in &node.children {
                        self.render_sml_node_body(ctx, &mut row_ui, child, time);
                    }
                }
                ctx.request_repaint();
                return;
            }

            // 2. Scroll-Into-View trigger (Framer Motion `whileInView`)
            let reveal_id = ui.next_auto_id().with((
                "scm_motion_t0",
                self.address_bar.as_str(),
                node.kind.as_str(),
                node.title.as_deref().unwrap_or(""),
                node.body_text.first().map(|s| s.as_str()).unwrap_or(""),
            ));
            let in_view = ui.cursor().min.y <= ui.clip_rect().bottom() - 90.0_f32
                && ui.cursor().min.y >= ui.clip_rect().top() - 120.0_f32;
            let t0_opt = ctx.data(|d| d.get_temp::<f64>(reveal_id));
            let t0 = match t0_opt {
                Some(t) => t,
                None if in_view => {
                    ctx.data_mut(|d| d.insert_temp(reveal_id, time));
                    time
                }
                None => time + 999.0,
            };
            let elapsed = ((time - t0) as f32 - motion.delay_secs).max(0.0_f32);
            let raw_t = (elapsed / motion.duration_secs).clamp(0.0_f32, 1.0_f32);
            let eased = crate::scm::apply_easing(&motion.ease, raw_t);

            // 2b. Moment.js Live Clock / Date / Countdown / FromNow (`modules/moment.scm`)
            if matches!(
                motion.kind.as_str(),
                "moment_clock" | "moment_date" | "moment_countdown" | "moment_from_now"
            ) {
                let now_secs = crate::scm::unix_now_secs();
                let live_str = match motion.kind.as_str() {
                    "moment_clock" => crate::scm::format_moment_unix(
                        now_secs,
                        motion.format.as_deref().unwrap_or("HH:mm:ss"),
                    ),
                    "moment_date" => crate::scm::format_moment_unix(
                        now_secs,
                        motion.format.as_deref().unwrap_or("YYYY-MM-DD"),
                    ),
                    "moment_countdown" => crate::scm::format_moment_countdown(
                        motion.target.as_deref().unwrap_or("2027-01-01 00:00:00"),
                        now_secs,
                    ),
                    _ => crate::scm::format_moment_from_now(
                        motion.target.as_deref().unwrap_or("2026-11-20 00:00:00"),
                        now_secs,
                    ),
                };
                let mut anim_node = node.clone();
                if anim_node.title.is_some() {
                    anim_node.title = Some(live_str);
                } else if !anim_node.body_text.is_empty() {
                    anim_node.body_text[0] = live_str;
                } else {
                    anim_node.body_text.push(live_str);
                }
                self.render_sml_node_body(ctx, ui, &anim_node, time);
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }

            // 2c. GSAP Scroll Progress Bar (`use: "gsap_scroll_progress"`)
            if motion.kind == "scroll_progress" {
                let clip = ui.clip_rect();
                let scroll_y = (clip.top() - self.scroll_content_origin_y).max(0.0_f32);
                let est_total = (clip.height() * 2.5_f32).max(1200.0_f32);
                let pct = (scroll_y / est_total).clamp(0.0_f32, 1.0_f32);
                let w = ui.available_width().max(80.0_f32);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 6.0_f32), Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    Rounding::same(3.0_f32),
                    Color32::from_rgba_unmultiplied(148, 163, 184, 50),
                );
                let fill_rect = Rect::from_min_size(
                    rect.min,
                    Vec2::new((rect.width() * pct).max(4.0_f32), rect.height()),
                );
                ui.painter().rect_filled(fill_rect, Rounding::same(3.0_f32), self.theme.accent);
                return;
            }

            // 2d. GSAP Continuous Float / Levitation (`use: "gsap_float"`)
            if motion.kind == "float" {
                let amp = motion.distance_px.clamp(2.0_f32, 24.0_f32);
                let period = motion.speed.max(0.6_f32);
                let wave = (time as f32 * std::f32::consts::TAU / period).sin();
                let top_pad = (wave * 0.5_f32 + 0.5_f32) * amp;
                let bot_pad = amp - top_pad;
                ui.add_space(top_pad);
                self.render_sml_node_body(ctx, ui, node, time);
                ui.add_space(bot_pad);
                ctx.request_repaint();
                return;
            }

            // 2e. GSAP Scroll Parallax (`use: "gsap_parallax"`) — translates the entire box + depth backdrop
            if motion.kind == "parallax" {
                let clip = ui.clip_rect();
                let base_min = ui.cursor().min;
                let w_avail = ui.available_width().max(80.0_f32);
                let rel = ((base_min.y - clip.center().y) / clip.height().max(1.0_f32))
                    .clamp(-1.0_f32, 1.0_f32);
                let shift_y = (rel * motion.distance_px.max(36.0_f32) * 1.15_f32)
                    .clamp(-44.0_f32, 44.0_f32);
                let shifted_rect = Rect::from_min_size(
                    Pos2::new(base_min.x, base_min.y + shift_y),
                    Vec2::new(w_avail, ui.available_height().max(240.0_f32)),
                );
                let mut child_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(shifted_rect)
                        .layout(*ui.layout()),
                );
                self.render_sml_node_body(ctx, &mut child_ui, node, time);
                let used_h = child_ui.min_rect().height().max(60.0_f32);
                let fx_rect = Rect::from_min_size(
                    Pos2::new(base_min.x, base_min.y + shift_y),
                    Vec2::new(w_avail, used_h),
                );
                let p = ui.painter().with_clip_rect(fx_rect.intersect(clip));
                let c = self.theme.accent;
                let orb_y = fx_rect.center().y - rel * fx_rect.height() * 0.55_f32;
                let orb_x = fx_rect.right() - 46.0_f32 + rel * 24.0_f32;
                p.circle_filled(
                    Pos2::new(orb_x, orb_y),
                    38.0_f32,
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 24),
                );
                p.circle_stroke(
                    Pos2::new(orb_x, orb_y),
                    38.0_f32,
                    Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 72)),
                );
                for band in 0..3 {
                    let by = fx_rect.top()
                        + (band as f32 + 0.5_f32) * (fx_rect.height() / 3.0_f32)
                        - rel * 22.0_f32;
                    p.line_segment(
                        [Pos2::new(fx_rect.left() + 8.0, by), Pos2::new(fx_rect.right() - 8.0, by)],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 30)),
                    );
                }
                ui.advance_cursor_after_rect(Rect::from_min_size(
                    base_min,
                    Vec2::new(w_avail, used_h),
                ));
                return;
            }

            // 2f. GSAP Shimmer Sweep (`use: "gsap_shimmer"`)
            if motion.kind == "shimmer" {
                let y0 = ui.cursor().min.y;
                let x0 = ui.cursor().min.x;
                let w_avail = ui.available_width();
                self.render_sml_node_body(ctx, ui, node, time);
                let y1 = ui.cursor().min.y;
                let fx_rect = Rect::from_min_max(
                    Pos2::new(x0, y0),
                    Pos2::new(x0 + w_avail, y1.max(y0 + 24.0_f32)),
                );
                let period = motion.speed.max(0.8_f32);
                let phase = ((time as f32) % period) / period;
                let band_w = (fx_rect.width() * 0.22_f32).clamp(28.0_f32, 140.0_f32);
                let bx = fx_rect.left() - band_w + phase * (fx_rect.width() + band_w * 2.0_f32);
                let sweep = Rect::from_min_max(
                    Pos2::new(bx.max(fx_rect.left()), fx_rect.top()),
                    Pos2::new((bx + band_w).min(fx_rect.right()), fx_rect.bottom()),
                );
                if sweep.width() > 1.0_f32 {
                    ui.painter().rect_filled(
                        sweep,
                        Rounding::same(8.0_f32),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                    );
                }
                ctx.request_repaint();
                return;
            }

            // 2g. jQuery Click-to-Copy (`use: "jq_copy_text"`)
            if motion.kind == "copy_text" {
                let copy_id = ui.next_auto_id().with(("jq_copy_ts", node.title.as_deref().unwrap_or("")));
                let copied_at = ctx.data(|d| d.get_temp::<f64>(copy_id));
                let just_copied = copied_at.map(|ts| (time - ts) < 1.8).unwrap_or(false);
                let payload = motion
                    .target
                    .clone()
                    .or_else(|| {
                        if !node.body_text.is_empty() {
                            Some(node.body_text.join("\n"))
                        } else {
                            node.title.clone()
                        }
                    })
                    .unwrap_or_default();
                self.render_sml_node_body(ctx, ui, node, time);
                let lbl = if just_copied { "✓ Copied to clipboard!" } else { "📋 Copy" };
                if ui.small_button(lbl).clicked() {
                    ctx.copy_text(payload);
                    ctx.data_mut(|d| d.insert_temp(copy_id, time));
                    self.status_toast = "📋 Copied to clipboard".to_string();
                }
                if just_copied {
                    ctx.request_repaint();
                }
                return;
            }

            // 2h. jQuery Smooth Back-to-Top (`use: "jq_back_to_top"`)
            if motion.kind == "back_to_top" {
                let label = node
                    .title
                    .as_deref()
                    .or_else(|| node.body_text.first().map(|s| s.as_str()))
                    .unwrap_or("↑ Back to Top");
                let btn = egui::Button::new(RichText::new(label).strong())
                    .fill(self.theme.accent)
                    .rounding(Rounding::same(20.0_f32));
                if ui.add(btn).clicked() {
                    self.desired_scroll_offset_y = Some(0.0_f32);
                    ctx.request_repaint();
                }
                return;
            }

            // 2i. Book Page-Turn Trigger (`use: "page_turn_next"` / `"page_turn_prev"` / `"page_turn_curl"`)
            if matches!(
                motion.kind.as_str(),
                "page_turn_next" | "page_turn_prev" | "page_turn_curl"
            ) {
                let is_prev = motion.kind == "page_turn_prev";
                let y0 = ui.cursor().min.y;
                let x0 = ui.cursor().min.x;
                let w_avail = ui.available_width();
                self.render_sml_node_body(ctx, ui, node, time);
                let y1 = ui.cursor().min.y;
                let hit_rect = Rect::from_min_max(
                    Pos2::new(x0, y0),
                    Pos2::new(x0 + w_avail, y1.max(y0 + 26.0_f32)),
                );
                if ui.rect_contains_pointer(hit_rect) {
                    if ctx.input(|i| i.pointer.primary_pressed() || i.pointer.primary_released()) {
                        self.pending_page_turn_hint = Some((motion.duration_secs, is_prev));
                    }
                    // Subtle dog-ear corner curl preview on hover
                    let ear = 10.0_f32;
                    let c = self.theme.accent;
                    let corner = if is_prev {
                        vec![
                            Pos2::new(hit_rect.left(), hit_rect.bottom() - ear),
                            Pos2::new(hit_rect.left() + ear, hit_rect.bottom()),
                            Pos2::new(hit_rect.left(), hit_rect.bottom()),
                        ]
                    } else {
                        vec![
                            Pos2::new(hit_rect.right() - ear, hit_rect.bottom()),
                            Pos2::new(hit_rect.right(), hit_rect.bottom() - ear),
                            Pos2::new(hit_rect.right(), hit_rect.bottom()),
                        ]
                    };
                    ui.painter().add(egui::Shape::convex_polygon(
                        corner,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 150),
                        Stroke::NONE,
                    ));
                }
                return;
            }

            // 2j. Vanilla Colorful Interactive HSV/Hex Color Picker (`modules/colorful.scm`)
            if matches!(motion.kind.as_str(), "color_picker" | "color_swatches") {
                let target_key = motion
                    .target
                    .clone()
                    .unwrap_or_else(|| "theme.accent".to_string());
                let title = node
                    .title
                    .as_deref()
                    .unwrap_or(if motion.kind == "color_swatches" {
                        "Theme Swatches"
                    } else {
                        "Vanilla Colorful Picker"
                    });
                let mut cur_col = match target_key.to_ascii_lowercase().as_str() {
                    "theme.accent" | "accent" => self.theme.accent,
                    "theme.background" | "background" | "bg" => self.theme.background,
                    "theme.surface" | "surface" => self.theme.surface,
                    "theme.text" | "theme.text_primary" | "text" => self.theme.text_primary,
                    other => self
                        .state
                        .get(other)
                        .map(|hex| parse_sml_color(hex, self.theme.accent))
                        .unwrap_or(self.theme.accent),
                };

                let mut changed = false;
                let picker_id = ui.next_auto_id().with(("vanilla_colorful", &target_key, title));
                let hsva_id = picker_id.with("hsva");
                let mut hsva = ctx.data(|d| {
                    d.get_temp::<egui::ecolor::Hsva>(hsva_id)
                        .unwrap_or_else(|| egui::ecolor::Hsva::from(cur_col))
                });

                egui::Frame::none()
                    .fill(self.theme.surface)
                    .stroke(Stroke::new(1.0_f32, self.theme.border))
                    .rounding(Rounding::same(12.0_f32))
                    .inner_margin(egui::Margin::same(14.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("🎨 {}", title))
                                    .strong()
                                    .size(13.5_f32)
                                    .color(self.theme.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let hex_str = format!(
                                    "#{:02X}{:02X}{:02X}",
                                    cur_col.r(),
                                    cur_col.g(),
                                    cur_col.b()
                                );
                                let copy_id = picker_id.with("copy_ts");
                                let copied = ctx
                                    .data(|d| d.get_temp::<f64>(copy_id))
                                    .map(|ts| (time - ts) < 1.5)
                                    .unwrap_or(false);
                                if ui
                                    .small_button(if copied { "✓ Copied" } else { "📋 Copy" })
                                    .clicked()
                                {
                                    ctx.copy_text(hex_str.clone());
                                    ctx.data_mut(|d| d.insert_temp(copy_id, time));
                                    self.status_toast = format!("🎨 Copied {}", hex_str);
                                }
                                ui.label(
                                    RichText::new(hex_str)
                                        .monospace()
                                        .strong()
                                        .size(12.5_f32)
                                        .color(cur_col),
                                );
                                let (sw_rect, _) = ui
                                    .allocate_exact_size(Vec2::new(20.0_f32, 20.0_f32), Sense::hover());
                                ui.painter().rect_filled(sw_rect, Rounding::same(5.0_f32), cur_col);
                                ui.painter().rect_stroke(
                                    sw_rect,
                                    Rounding::same(5.0_f32),
                                    Stroke::new(1.2_f32, Color32::WHITE),
                                );
                            });
                        });

                        ui.add_space(8.0_f32);

                        if motion.kind == "color_picker" {
                            // 1. 2D Saturation × Value Gradient Pad (Vanilla Colorful signature)
                            let pad_w = ui.available_width().clamp(160.0_f32, 340.0_f32);
                            let pad_h = 148.0_f32;
                            let (pad_rect, pad_resp) = ui.allocate_exact_size(
                                Vec2::new(pad_w, pad_h),
                                Sense::click_and_drag(),
                            );
                            if pad_resp.clicked() || pad_resp.dragged() {
                                if let Some(pos) = pad_resp.interact_pointer_pos() {
                                    hsva.s = ((pos.x - pad_rect.left()) / pad_rect.width())
                                        .clamp(0.0_f32, 1.0_f32);
                                    hsva.v = (1.0_f32
                                        - (pos.y - pad_rect.top()) / pad_rect.height())
                                        .clamp(0.0_f32, 1.0_f32);
                                    changed = true;
                                }
                            }
                            let mut sv_mesh = egui::epaint::Mesh::default();
                            let cols = 14_usize;
                            let rows = 10_usize;
                            for r in 0..=rows {
                                let v = 1.0_f32 - (r as f32 / rows as f32);
                                let y = pad_rect.top() + (r as f32 / rows as f32) * pad_rect.height();
                                for c in 0..=cols {
                                    let s = c as f32 / cols as f32;
                                    let x = pad_rect.left() + s * pad_rect.width();
                                    let col: Color32 =
                                        egui::ecolor::Hsva::new(hsva.h, s, v, 1.0_f32).into();
                                    sv_mesh.colored_vertex(Pos2::new(x, y), col);
                                }
                            }
                            let stride = (cols + 1) as u32;
                            for r in 0..rows as u32 {
                                for c in 0..cols as u32 {
                                    let i0 = r * stride + c;
                                    let i1 = i0 + 1;
                                    let i2 = i0 + stride;
                                    let i3 = i2 + 1;
                                    sv_mesh.add_triangle(i0, i1, i3);
                                    sv_mesh.add_triangle(i0, i3, i2);
                                }
                            }
                            ui.painter().add(egui::Shape::mesh(sv_mesh));
                            ui.painter().rect_stroke(
                                pad_rect,
                                Rounding::same(6.0_f32),
                                Stroke::new(1.0_f32, self.theme.border),
                            );
                            let hx = pad_rect.left() + hsva.s * pad_rect.width();
                            let hy = pad_rect.top() + (1.0_f32 - hsva.v) * pad_rect.height();
                            let hpos = Pos2::new(hx, hy);
                            let cur_preview: Color32 = hsva.into();
                            ui.painter().circle_filled(hpos, 8.5_f32, cur_preview);
                            ui.painter().circle_stroke(hpos, 9.0_f32, Stroke::new(2.4_f32, Color32::WHITE));
                            ui.painter().circle_stroke(
                                hpos,
                                10.6_f32,
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 140)),
                            );

                            ui.add_space(10.0_f32);

                            // 2. Rainbow Hue Slider Bar
                            let (hue_rect, hue_resp) = ui.allocate_exact_size(
                                Vec2::new(pad_w, 18.0_f32),
                                Sense::click_and_drag(),
                            );
                            if hue_resp.clicked() || hue_resp.dragged() {
                                if let Some(pos) = hue_resp.interact_pointer_pos() {
                                    hsva.h = ((pos.x - hue_rect.left()) / hue_rect.width())
                                        .clamp(0.0_f32, 0.999_f32);
                                    changed = true;
                                }
                            }
                            let mut h_mesh = egui::epaint::Mesh::default();
                            let h_steps = 18_usize;
                            for i in 0..=h_steps {
                                let t = i as f32 / h_steps as f32;
                                let x = hue_rect.left() + t * hue_rect.width();
                                let col: Color32 =
                                    egui::ecolor::Hsva::new(t, 1.0_f32, 1.0_f32, 1.0_f32).into();
                                h_mesh.colored_vertex(Pos2::new(x, hue_rect.top()), col);
                                h_mesh.colored_vertex(Pos2::new(x, hue_rect.bottom()), col);
                            }
                            for i in 0..h_steps as u32 {
                                let k = i * 2;
                                h_mesh.add_triangle(k, k + 2, k + 3);
                                h_mesh.add_triangle(k, k + 3, k + 1);
                            }
                            ui.painter().add(egui::Shape::mesh(h_mesh));
                            ui.painter().rect_stroke(
                                hue_rect,
                                Rounding::same(9.0_f32),
                                Stroke::new(1.0_f32, self.theme.border),
                            );
                            let hue_pos = Pos2::new(
                                hue_rect.left() + hsva.h * hue_rect.width(),
                                hue_rect.center().y,
                            );
                            let pure_hue: Color32 =
                                egui::ecolor::Hsva::new(hsva.h, 1.0_f32, 1.0_f32, 1.0_f32).into();
                            ui.painter().circle_filled(hue_pos, 9.0_f32, pure_hue);
                            ui.painter().circle_stroke(hue_pos, 9.5_f32, Stroke::new(2.4_f32, Color32::WHITE));

                            ui.add_space(10.0_f32);
                        }

                        // 3. Quick Preset Color Swatches
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0_f32;
                            for (name, c) in [
                                ("Cyan", Color32::from_rgb(56, 189, 248)),
                                ("Emerald", Color32::from_rgb(16, 185, 129)),
                                ("Violet", Color32::from_rgb(168, 85, 247)),
                                ("Amber", Color32::from_rgb(245, 158, 11)),
                                ("Rose", Color32::from_rgb(244, 63, 94)),
                                ("Indigo", Color32::from_rgb(99, 102, 241)),
                                ("Obsidian", Color32::from_rgb(9, 13, 24)),
                                ("Snow", Color32::from_rgb(248, 250, 252)),
                            ] {
                                let (r, resp) = ui
                                    .allocate_exact_size(Vec2::new(22.0_f32, 22.0_f32), Sense::click());
                                ui.painter().circle_filled(r.center(), 10.0_f32, c);
                                ui.painter().circle_stroke(
                                    r.center(),
                                    10.0_f32,
                                    Stroke::new(
                                        if resp.hovered() { 2.0_f32 } else { 1.0_f32 },
                                        Color32::WHITE,
                                    ),
                                );
                                if resp.on_hover_text(name).clicked() {
                                    hsva = egui::ecolor::Hsva::from(c);
                                    changed = true;
                                }
                            }
                        });
                    });

                if changed {
                    cur_col = hsva.into();
                    ctx.data_mut(|d| d.insert_temp(hsva_id, hsva));
                    let hex_val = format!("#{:02X}{:02X}{:02X}", cur_col.r(), cur_col.g(), cur_col.b());
                    match target_key.to_ascii_lowercase().as_str() {
                        "theme.accent" | "accent" => {
                            self.theme.accent = cur_col;
                            self.theme.link_color = cur_col;
                            self.theme.border = Color32::from_rgba_unmultiplied(
                                cur_col.r(),
                                cur_col.g(),
                                cur_col.b(),
                                78,
                            );
                        }
                        "theme.background" | "background" | "bg" => {
                            self.theme.background = cur_col;
                        }
                        "theme.surface" | "surface" => {
                            self.theme.surface = cur_col;
                        }
                        "theme.text" | "theme.text_primary" | "text" => {
                            self.theme.text_primary = cur_col;
                        }
                        other => {
                            self.state.insert(other.to_string(), hex_val);
                        }
                    }
                    ctx.request_repaint();
                }
                return;
            }

            // 2k. VST / Hardware Music Plugin Console UI (`modules/studio_ui.scm`)
            if matches!(
                motion.kind.as_str(),
                "studio_nav" | "studio_switch" | "studio_theme_switcher"
            ) {
                let theme_id = self
                    .state
                    .get("studio_theme")
                    .cloned()
                    .or_else(|| node.raw_prop_clean("theme"))
                    .unwrap_or_else(|| "studio_cyan".to_string());
                let pal = crate::scm::studio_hardware_palette(&theme_id);
                let c_top = Color32::from_rgb(pal.chassis_top.0, pal.chassis_top.1, pal.chassis_top.2);
                let c_mid = Color32::from_rgb(pal.chassis_mid.0, pal.chassis_mid.1, pal.chassis_mid.2);
                let c_bot = Color32::from_rgb(pal.chassis_bot.0, pal.chassis_bot.1, pal.chassis_bot.2);
                let well_bg = Color32::from_rgb(pal.well_bg.0, pal.well_bg.1, pal.well_bg.2);
                let b_top = Color32::from_rgb(pal.btn_top.0, pal.btn_top.1, pal.btn_top.2);
                let b_bot = Color32::from_rgb(pal.btn_bot.0, pal.btn_bot.1, pal.btn_bot.2);
                let txt_idle = Color32::from_rgb(pal.text_idle.0, pal.text_idle.1, pal.text_idle.2);
                let txt_act = Color32::from_rgb(pal.text_active.0, pal.text_active.1, pal.text_active.2);
                // Live-sync LED accent with `self.theme.accent` (works with Vanilla Colorful & 7 presets!)
                let led_col = self.theme.accent;

                let paint_vgrad = |p: &egui::Painter, r: Rect, top: Color32, bot: Color32| {
                    let mut m = egui::epaint::Mesh::default();
                    m.colored_vertex(r.left_top(), top);
                    m.colored_vertex(r.right_top(), top);
                    m.colored_vertex(r.right_bottom(), bot);
                    m.colored_vertex(r.left_bottom(), bot);
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    p.add(egui::Shape::mesh(m));
                };

                let paint_led = |p: &egui::Painter, center: Pos2, lit: bool, col: Color32| {
                    if lit {
                        p.circle_filled(
                            center,
                            7.5_f32,
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 58),
                        );
                        p.circle_filled(
                            center,
                            4.5_f32,
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 145),
                        );
                        p.circle_filled(center, 3.4_f32, col);
                        p.circle_filled(
                            center + Vec2::new(-1.0_f32, -1.0_f32),
                            1.1_f32,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                        );
                    } else {
                        p.circle_filled(center, 3.4_f32, Color32::from_rgb(43, 50, 61));
                        p.circle_stroke(
                            center,
                            3.4_f32,
                            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 170)),
                        );
                    }
                };

                let paint_switch_cap = |ui: &mut egui::Ui,
                                        label: &str,
                                        is_active: bool,
                                        min_w: f32,
                                        min_h: f32,
                                        led_override: Option<Color32>|
                 -> egui::Response {
                    let font = egui::FontId::proportional(12.0_f32);
                    let galley = ui.painter().layout_no_wrap(
                        label.to_uppercase(),
                        font.clone(),
                        if is_active { txt_act } else { txt_idle },
                    );
                    let w = (galley.size().x + 38.0_f32).max(min_w);
                    let h = min_h.max(30.0_f32);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                    let pressed = resp.is_pointer_button_down_on() || is_active;
                    let hovered = resp.hovered();
                    let p = ui.painter();
                    let draw_r = if pressed {
                        rect.translate(Vec2::new(0.0_f32, 1.0_f32))
                    } else {
                        rect
                    };
                    if !pressed {
                        p.rect_filled(
                            draw_r.translate(Vec2::new(0.0_f32, 2.0_f32)),
                            Rounding::same(4.0_f32),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                        );
                    }
                    let cap_top = if pressed {
                        Color32::from_rgb(23, 26, 32)
                    } else if hovered {
                        Color32::from_rgb(
                            b_top.r().saturating_add(16),
                            b_top.g().saturating_add(16),
                            b_top.b().saturating_add(16),
                        )
                    } else {
                        b_top
                    };
                    let cap_bot = if pressed {
                        Color32::from_rgb(34, 38, 46)
                    } else {
                        b_bot
                    };
                    paint_vgrad(p, draw_r, cap_top, cap_bot);
                    let sw_led = led_override.unwrap_or(led_col);
                    if pressed {
                        p.rect_filled(
                            draw_r,
                            Rounding::same(4.0_f32),
                            Color32::from_rgba_unmultiplied(sw_led.r(), sw_led.g(), sw_led.b(), 26),
                        );
                    } else {
                        // Top 1px specular rim highlight
                        p.line_segment(
                            [
                                Pos2::new(draw_r.left() + 2.0_f32, draw_r.top() + 1.0_f32),
                                Pos2::new(draw_r.right() - 2.0_f32, draw_r.top() + 1.0_f32),
                            ],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
                        );
                    }
                    p.rect_stroke(
                        draw_r,
                        Rounding::same(4.0_f32),
                        Stroke::new(
                            1.0_f32,
                            if pressed {
                                Color32::from_rgba_unmultiplied(sw_led.r(), sw_led.g(), sw_led.b(), 165)
                            } else {
                                Color32::from_rgb(9, 10, 12)
                            },
                        ),
                    );
                    let led_pos = Pos2::new(draw_r.left() + 12.0_f32, draw_r.center().y);
                    paint_led(p, led_pos, pressed || hovered, sw_led);
                    let lbl_col = if pressed || hovered { txt_act } else { txt_idle };
                    let g2 = p.layout_no_wrap(label.to_uppercase(), font, lbl_col);
                    p.galley(
                        Pos2::new(draw_r.left() + 24.0_f32, draw_r.center().y - g2.size().y * 0.5_f32),
                        g2,
                        lbl_col,
                    );
                    if hovered {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    resp
                };

                if motion.kind == "studio_theme_switcher" {
                    let title = node.title.as_deref().unwrap_or("Hardware Console Themes");
                    let avail_w = ui.available_width().max(200.0_f32);
                    let y0 = ui.cursor().min.y;
                    let x0 = ui.cursor().min.x;
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(14.0_f32, 10.0_f32))
                        .show(ui, |ui| {
                            ui.set_min_width((avail_w - 28.0_f32).max(160.0_f32));
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("🎛 {}", title.to_uppercase()))
                                        .strong()
                                        .size(12.0_f32)
                                        .color(txt_act),
                                );
                                ui.label(
                                    RichText::new(format!("• Active: {}", pal.label))
                                        .size(11.5_f32)
                                        .color(led_col),
                                );
                            });
                            ui.add_space(6.0_f32);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0_f32, 6.0_f32);
                                for preset in crate::scm::STUDIO_HARDWARE_THEMES {
                                    let p_acc = Color32::from_rgb(
                                        preset.accent.0,
                                        preset.accent.1,
                                        preset.accent.2,
                                    );
                                    let is_cur = preset.id == pal.id;
                                    if paint_switch_cap(ui, preset.label, is_cur, 0.0, 30.0, Some(p_acc))
                                        .clicked()
                                    {
                                        self.state
                                            .insert("studio_theme".to_string(), preset.id.to_string());
                                        self.theme.accent = p_acc;
                                        self.theme.link_color = p_acc;
                                        self.theme.border = Color32::from_rgba_unmultiplied(
                                            p_acc.r(),
                                            p_acc.g(),
                                            p_acc.b(),
                                            82,
                                        );
                                        self.status_toast =
                                            format!("🎛 Switched Hardware Theme → {}", preset.label);
                                        ctx.request_repaint();
                                    }
                                }
                            });
                        });
                    let y1 = ui.cursor().min.y;
                    let rack_rect = Rect::from_min_max(
                        Pos2::new(x0, y0),
                        Pos2::new(x0 + avail_w, y1.max(y0 + 48.0_f32)),
                    );
                    ui.painter().rect_stroke(
                        rack_rect,
                        Rounding::same(8.0_f32),
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(led_col.r(), led_col.g(), led_col.b(), 110)),
                    );
                    return;
                }

                if motion.kind == "studio_switch" {
                    let lbl = node
                        .title
                        .as_deref()
                        .or_else(|| node.body_text.first().map(|s| s.as_str()))
                        .unwrap_or("SWITCH");
                    let sw_id = ui.next_auto_id().with(("studio_sw_latch", lbl));
                    let latched = ctx.data(|d| d.get_temp::<bool>(sw_id)).unwrap_or(false);
                    let is_act = self.node_matches_active_state(node) || latched;
                    let min_w = node.f32_prop("width").unwrap_or(0.0_f32);
                    let min_h = node.f32_prop("height").unwrap_or(32.0_f32);
                    let sw_resp = paint_switch_cap(ui, lbl, is_act, min_w, min_h, None);
                    if let Some(btn_href) = node
                        .raw_prop_clean("href")
                        .or_else(|| node.raw_prop_clean("target"))
                        .filter(|s| !s.trim().is_empty())
                    {
                        sw_resp.context_menu(|ui| {
                            if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() {
                                self.pending_ctx_actions
                                    .push(DeferredUiAction::OpenLinkInNewTab(btn_href.clone()));
                                ui.close_menu();
                            }
                            if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() {
                                self.pending_ctx_actions
                                    .push(DeferredUiAction::Navigate(btn_href.clone()));
                                ui.close_menu();
                            }
                            if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                                write_os_clipboard(ctx, &btn_href);
                                ui.close_menu();
                            }
                        });
                    }
                    if sw_resp.clicked() {
                        let has_handler = node.raw_prop_clean("action").is_some()
                            || node.raw_prop_clean("set").is_some()
                            || node.raw_prop_clean("href").is_some();
                        if has_handler {
                            self.trigger_button_action(node);
                        } else {
                            ctx.data_mut(|d| d.insert_temp(sw_id, !latched));
                        }
                    }
                    return;
                }

                // `studio_nav`: Full brushed-metal VST faceplate navbar with Power LED & recessed switch bank
                let brand = node.title.as_deref().unwrap_or("STUDIO CONSOLE");
                let avail_w = ui.available_width().max(260.0_f32);
                let top_y = ui.cursor().min.y;
                let left_x = ui.cursor().min.x;
                let nav_bg_idx = ui.painter().add(egui::Shape::Noop);
                let mut clicked_href: Option<String> = None;

                let nav_id = ui.next_auto_id().with(("studio_nav_w", brand));
                let cached_row_w = ctx.data(|d| d.get_temp::<f32>(nav_id));
                let mut measured_row_w = 0.0_f32;

                let nav_align = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| "center".to_string())
                    .to_ascii_lowercase();

                let nav_resp = egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(18.0_f32, 11.0_f32))
                    .show(ui, |ui| {
                        let inner_w = (avail_w - 36.0_f32).max(200.0_f32);
                        ui.set_min_width(inner_w);
                        let row_resp = ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0_f32, 6.0_f32);
                            if let Some(rw) = cached_row_w {
                                let pad = match nav_align.as_str() {
                                    "left" | "start" => 0.0_f32,
                                    "right" | "end" => (inner_w - rw - 4.0_f32).max(0.0_f32),
                                    _ => ((inner_w - rw) * 0.5_f32).max(0.0_f32),
                                };
                                if pad > 1.0_f32 {
                                    ui.add_space(pad);
                                }
                            }
                            let content_start_x = ui.cursor().min.x;
                            // Brand + Power LED
                            let (led_r, _) =
                                ui.allocate_exact_size(Vec2::new(14.0_f32, 26.0_f32), Sense::hover());
                            paint_led(ui.painter(), led_r.center(), true, led_col);
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(brand.to_uppercase())
                                            .strong()
                                            .size(13.5_f32)
                                            .color(txt_act),
                                    )
                                    .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                if node.raw_prop_clean("set").is_some()
                                    || node.raw_prop_clean("action").is_some()
                                {
                                    self.trigger_button_action(node);
                                } else if let Some(h) =
                                    node.clean_prop("href").or_else(|| node.clean_prop("target"))
                                {
                                    if !h.trim().is_empty() {
                                        clicked_href = Some(self.normalize_address_target(&h));
                                    }
                                }
                            }
                            ui.add_space(10.0_f32);

                            // Recessed dark switch housing well
                            let well_resp = egui::Frame::none()
                                .fill(well_bg)
                                .rounding(Rounding::same(6.0_f32))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                                ))
                                .inner_margin(egui::Margin::same(5.0_f32))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0_f32, 6.0_f32);
                                        for child in &node.children {
                                            let lbl = child
                                                .title
                                                .as_deref()
                                                .or_else(|| child.body_text.first().map(|s| s.as_str()))
                                                .unwrap_or("LINK");
                                            let raw_href = child
                                                .clean_prop("href")
                                                .or_else(|| child.clean_prop("target"))
                                                .unwrap_or_default();
                                            let resolved_href = if raw_href.trim().is_empty() {
                                                String::new()
                                            } else {
                                                self.normalize_address_target(&raw_href)
                                            };
                                            let is_cur = (!resolved_href.is_empty() && {
                                                let h_leaf = resolved_href
                                                    .rsplit('/')
                                                    .next()
                                                    .unwrap_or(&resolved_href);
                                                !h_leaf.is_empty()
                                                    && !h_leaf.starts_with('#')
                                                    && self
                                                        .address_bar
                                                        .to_ascii_lowercase()
                                                        .ends_with(&h_leaf.to_ascii_lowercase())
                                            }) || self.node_matches_active_state(child);
                                            let nav_sw_resp =
                                                paint_switch_cap(ui, lbl, is_cur, 0.0, 29.0, None);
                                            if !resolved_href.is_empty() {
                                                let h_menu = resolved_href.clone();
                                                nav_sw_resp.context_menu(|ui| {
                                                    if ui
                                                        .button(format!(
                                                            "➕ {}",
                                                            i18n::tr("Open Link in New Tab")
                                                        ))
                                                        .clicked()
                                                    {
                                                        self.pending_ctx_actions.push(
                                                            DeferredUiAction::OpenLinkInNewTab(
                                                                h_menu.clone(),
                                                            ),
                                                        );
                                                        ui.close_menu();
                                                    }
                                                    if ui
                                                        .button(format!(
                                                            "🔗 {}",
                                                            i18n::tr("Open Link")
                                                        ))
                                                        .clicked()
                                                    {
                                                        self.pending_ctx_actions.push(
                                                            DeferredUiAction::Navigate(
                                                                h_menu.clone(),
                                                            ),
                                                        );
                                                        ui.close_menu();
                                                    }
                                                    if ui
                                                        .button(format!(
                                                            "📋 {}",
                                                            i18n::tr("Copy Link Address")
                                                        ))
                                                        .clicked()
                                                    {
                                                        write_os_clipboard(ctx, &h_menu);
                                                        ui.close_menu();
                                                    }
                                                });
                                            }
                                            if nav_sw_resp.hovered() && !resolved_href.is_empty() {
                                                self.status_toast = format!("🔗 {}", resolved_href);
                                            }
                                            if nav_sw_resp.clicked() {
                                                if child.raw_prop_clean("set").is_some()
                                                    || child.raw_prop_clean("action").is_some()
                                                {
                                                    self.trigger_button_action(child);
                                                } else if !resolved_href.is_empty() {
                                                    clicked_href = Some(resolved_href);
                                                } else {
                                                    self.trigger_button_action(child);
                                                }
                                            }
                                        }
                                    });
                                });
                            measured_row_w =
                                (well_resp.response.rect.right() - content_start_x).max(0.0_f32);
                        });
                        let _ = row_resp;
                    });
                if measured_row_w > 40.0_f32
                    && cached_row_w
                        .map(|prev| (prev - measured_row_w).abs() > 2.0_f32)
                        .unwrap_or(true)
                {
                    ctx.data_mut(|d| d.insert_temp(nav_id, measured_row_w));
                    ctx.request_repaint();
                }

                let is_full_screen_nav = node.bool_prop("full_screen", true);
                let clip_r = ui.clip_rect();
                let nav_rect = if is_full_screen_nav {
                    Rect::from_min_max(
                        Pos2::new(clip_r.left(), top_y),
                        Pos2::new(clip_r.right(), nav_resp.response.rect.bottom()),
                    )
                } else {
                    Rect::from_min_max(
                        Pos2::new(left_x, top_y),
                        Pos2::new(left_x + avail_w, nav_resp.response.rect.bottom()),
                    )
                };
                // Paint multi-stop brushed metallic faceplate BEHIND the controls
                let mut plate_shapes: Vec<egui::Shape> = Vec::new();
                let mid_y = nav_rect.center().y;
                let top_half = Rect::from_min_max(nav_rect.min, Pos2::new(nav_rect.right(), mid_y));
                let bot_half = Rect::from_min_max(Pos2::new(nav_rect.left(), mid_y), nav_rect.max);
                for (r, a, b) in [(top_half, c_top, c_mid), (bot_half, c_mid, c_bot)] {
                    let mut m = egui::epaint::Mesh::default();
                    m.colored_vertex(r.left_top(), a);
                    m.colored_vertex(r.right_top(), a);
                    m.colored_vertex(r.right_bottom(), b);
                    m.colored_vertex(r.left_bottom(), b);
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    plate_shapes.push(egui::Shape::mesh(m));
                }
                // Brushed-metal micro-sheen lines
                let mut sx = nav_rect.left() + 2.0_f32;
                let sheen = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 6));
                while sx < nav_rect.right() {
                    plate_shapes.push(egui::Shape::line_segment(
                        [Pos2::new(sx, nav_rect.top()), Pos2::new(sx, nav_rect.bottom())],
                        sheen,
                    ));
                    sx += 4.0_f32;
                }
                // Top overhead rim light + deep bottom chassis shadow
                plate_shapes.push(egui::Shape::line_segment(
                    [nav_rect.left_top(), nav_rect.right_top()],
                    Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
                ));
                plate_shapes.push(egui::Shape::line_segment(
                    [nav_rect.left_bottom(), nav_rect.right_bottom()],
                    Stroke::new(2.0_f32, Color32::from_rgb(8, 9, 11)),
                ));
                ui.painter().set(nav_bg_idx, egui::Shape::Vec(plate_shapes));

                if let Some(h) = clicked_href {
                    self.navigate_to(&h);
                }
                return;
            }

            // 2l. Embedded Native Rust Space Universe N-Body Simulator (`modules/universe.scm`)
            if motion.kind == "space_universe" {
                let avail_w = ui.available_width().max(480.0_f32);
                let sim_h = node
                    .f32_prop("height")
                    .unwrap_or(720.0_f32)
                    .clamp(380.0_f32, 1200.0_f32);
                let applet = self
                    .universe_applet
                    .get_or_insert_with(space_universe::UniverseApplet::new);
                egui::Frame::none()
                    .fill(Color32::from_rgb(4, 6, 14))
                    .stroke(Stroke::new(1.5_f32, self.theme.border))
                    .rounding(Rounding::same(12.0_f32))
                    .inner_margin(egui::Margin::same(4.0_f32))
                    .show(ui, |ui| {
                        let inner_w = (avail_w - 10.0_f32).max(420.0_f32);
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(inner_w, sim_h),
                            Sense::hover(),
                        );
                        let mut sim_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        sim_ui.set_clip_rect(ui.clip_rect().intersect(rect));
                        applet.ui(&mut sim_ui);
                    });
                return;
            }

            // 3. Animated KPI Count-Up (`motion: "count_up"`)
            if motion.kind == "count_up" {
                let mut anim_node = node.clone();
                if let Some(ref t) = node.title {
                    anim_node.title = Some(crate::scm::format_count_up_text(t, eased));
                }
                for line in &mut anim_node.body_text {
                    *line = crate::scm::format_count_up_text(line, eased);
                }
                if in_view && raw_t < 1.0_f32 {
                    ctx.request_repaint();
                }
                self.render_sml_node_body(ctx, ui, &anim_node, time);
                return;
            }

            // 4. Typewriter Text Reveal (`motion: "typewriter"`)
            if motion.kind == "typewriter" {
                let mut anim_node = node.clone();
                let mut any_running = false;
                if let Some(ref t) = node.title {
                    let (sliced, done) =
                        crate::scm::format_typewriter_text(t, elapsed, motion.speed);
                    anim_node.title = Some(sliced);
                    if !done {
                        any_running = true;
                    }
                }
                for line in &mut anim_node.body_text {
                    let (sliced, done) =
                        crate::scm::format_typewriter_text(line, elapsed, motion.speed);
                    *line = sliced;
                    if !done {
                        any_running = true;
                    }
                }
                if in_view && any_running {
                    ctx.request_repaint();
                }
                self.render_sml_node_body(ctx, ui, &anim_node, time);
                return;
            }

            // 5. Framer Motion Scroll-Reveal (`fade_up`, `fade_in`, `slide_left`, `slide_right`)
            if matches!(
                motion.kind.as_str(),
                "fade_up" | "fade_in" | "slide_left" | "slide_right"
            ) {
                let prev_op = ui.opacity();
                let cur_op = if in_view || t0_opt.is_some() {
                    (0.08_f32 + 0.92_f32 * eased).clamp(0.08_f32, 1.0_f32)
                } else {
                    0.08_f32
                };
                ui.set_opacity(prev_op * cur_op);
                let slide_dist = if matches!(motion.kind.as_str(), "slide_left" | "slide_right") {
                    motion.distance_px.max(64.0_f32)
                } else {
                    motion.distance_px
                };
                let rem_offset = (1.0_f32 - eased) * slide_dist;
                if motion.kind == "fade_up" && rem_offset > 0.5_f32 {
                    ui.add_space(rem_offset);
                }
                if matches!(motion.kind.as_str(), "slide_left" | "slide_right")
                    && rem_offset.abs() > 0.5_f32
                {
                    let dx = if motion.kind == "slide_right" {
                        rem_offset
                    } else {
                        -rem_offset
                    };
                    let base_min = ui.cursor().min;
                    let avail_w = ui.available_width().max(60.0_f32);
                    let shifted_rect = Rect::from_min_size(
                        Pos2::new(base_min.x + dx, base_min.y),
                        Vec2::new(avail_w, ui.available_height().max(200.0_f32)),
                    );
                    let mut child_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(shifted_rect)
                            .layout(*ui.layout()),
                    );
                    self.render_sml_node_body(ctx, &mut child_ui, node, time);
                    let used_h = (child_ui.min_rect().height()).max(20.0_f32);
                    ui.advance_cursor_after_rect(Rect::from_min_size(
                        base_min,
                        Vec2::new(avail_w, used_h),
                    ));
                } else {
                    self.render_sml_node_body(ctx, ui, node, time);
                }
                ui.set_opacity(prev_op);
                if (in_view || t0_opt.is_some()) && raw_t < 1.0_f32 {
                    ctx.request_repaint();
                }
                return;
            }

            // 6. Neon Pulse Glow / Physical Hover Lift (`pulse_glow`, `hover_lift`)
            if matches!(motion.kind.as_str(), "pulse_glow" | "hover_lift") {
                if motion.kind == "hover_lift" {
                    let lift_id = ui.next_auto_id().with((
                        "scm_hover_lift",
                        node.title.as_deref().unwrap_or(""),
                        node.body_text.first().map(|s| s.as_str()).unwrap_or(""),
                    ));
                    let prev_h = ctx.data(|d| d.get_temp::<f32>(lift_id)).unwrap_or(84.0_f32);
                    let base_min = ui.cursor().min;
                    let w_avail = ui.available_width().max(60.0_f32);
                    let hit_rect = Rect::from_min_size(base_min, Vec2::new(w_avail, prev_h));
                    let hovered = ui.rect_contains_pointer(hit_rect);
                    let lift_t = ctx.animate_bool_with_time(lift_id.with("t"), hovered, 0.16_f32);
                    let lift_px = motion.distance_px.clamp(5.0_f32, 16.0_f32).max(8.0_f32) * lift_t;

                    // Soft elevated drop shadow underneath the rising card
                    if lift_t > 0.02_f32 {
                        let sh_rect = Rect::from_min_size(
                            Pos2::new(base_min.x + 2.0_f32, base_min.y + 6.0_f32 * lift_t),
                            Vec2::new(w_avail, prev_h),
                        );
                        ui.painter().rect_filled(
                            sh_rect.expand(2.0_f32 * lift_t),
                            Rounding::same(12.0_f32),
                            Color32::from_rgba_unmultiplied(0, 0, 0, (95.0_f32 * lift_t) as u8),
                        );
                    }

                    let lifted_rect = Rect::from_min_size(
                        Pos2::new(base_min.x, base_min.y - lift_px),
                        Vec2::new(w_avail, ui.available_height().max(240.0_f32)),
                    );
                    let mut child_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(lifted_rect)
                            .layout(*ui.layout()),
                    );
                    self.render_sml_node_body(ctx, &mut child_ui, node, time);
                    let used_h = child_ui.min_rect().height().max(28.0_f32);
                    ctx.data_mut(|d| d.insert_temp(lift_id, used_h));

                    if lift_t > 0.02_f32 {
                        let c = self.theme.accent;
                        let glow_rect = Rect::from_min_size(
                            Pos2::new(base_min.x, base_min.y - lift_px),
                            Vec2::new(w_avail, used_h),
                        );
                        ui.painter().rect_stroke(
                            glow_rect.expand(1.2_f32),
                            Rounding::same(12.0_f32),
                            Stroke::new(
                                2.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    c.r(),
                                    c.g(),
                                    c.b(),
                                    (185.0_f32 * lift_t) as u8,
                                ),
                            ),
                        );
                    }
                    ui.advance_cursor_after_rect(Rect::from_min_size(
                        base_min,
                        Vec2::new(w_avail, used_h),
                    ));
                    return;
                }

                let y0 = ui.cursor().min.y;
                let x0 = ui.cursor().min.x;
                let w_avail = ui.available_width();
                self.render_sml_node_body(ctx, ui, node, time);
                let y1 = ui.cursor().min.y;
                let fx_rect = Rect::from_min_max(
                    Pos2::new(x0, y0),
                    Pos2::new(x0 + w_avail, y1.max(y0 + 24.0_f32)),
                );
                let wave = ((time as f32 * std::f32::consts::TAU / motion.speed.max(0.5))
                    .sin()
                    * 0.5_f32
                    + 0.5_f32)
                    .clamp(0.15_f32, 1.0_f32);
                let a = (wave * 110.0_f32) as u8;
                let c = self.theme.accent;
                ui.painter().rect_stroke(
                    fx_rect.expand(1.5_f32),
                    Rounding::same(12.0_f32),
                    Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)),
                );
                ctx.request_repaint();
                return;
            }
        }

        self.render_sml_node_body(ctx, ui, node, time);
    }

    fn render_sml_node_body(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        time: f64,
    ) {
        let is_filter_hdr = matches!(
            node.kind.as_str(),
            "hero" | "panel" | "card" | "section" | "header"
        ) && Self::node_contains_state_filter_controls(node);

        if is_filter_hdr {
            self.inside_filter_header_depth += 1;
        } else if self.inside_filter_header_depth == 0 && !self.anchor_scrolled_this_frame {
            if let Some(anchor) = self.pending_anchor_scroll.clone() {
                if Self::node_matches_anchor(node, &anchor) {
                    let cursor_y = ui.cursor().min.y;
                    let clip = ui.clip_rect();
                    if cursor_y < clip.top() || cursor_y + 420.0_f32 > clip.bottom() {
                        let doc_y = (cursor_y - self.scroll_content_origin_y).max(0.0_f32);
                        self.desired_scroll_offset_y = Some((doc_y - 12.0_f32).max(0.0_f32));
                    }
                    self.anchor_scrolled_this_frame = true;
                    ctx.request_repaint();
                }
            }
        }

        let prev_fx = self.active_text_effects;
        let node_fx = crate::theme::resolve_text_effects(node, self.theme.accent);
        self.active_text_effects = (node_fx.0.or(prev_fx.0), node_fx.1.or(prev_fx.1));

        self.render_sml_node_inner(ctx, ui, node, time);

        self.active_text_effects = prev_fx;

        if is_filter_hdr {
            self.inside_filter_header_depth = self.inside_filter_header_depth.saturating_sub(1);
        }
    }

    fn render_sml_node_inner(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        time: f64,
    ) {
        let outer_w = ui.available_width();
        let inner_w = (outer_w - Self::CARD_H_OVERHEAD).max(50.0_f32);

        match node.kind.as_str() {
            "space" => self.render_span_aware_blocks(ctx, ui, &node.children, 16.0_f32, false, time),
            "grid" => self.render_grid(ctx, ui, node, time),

            // --- CENTERED WEBSITE STAGE (`web_stage`) ---
            "web_stage" => {
                let max_w = node.f32_prop("max_width").unwrap_or(1060.0_f32) * self.zoom;
                let stage_w = outer_w.min(max_w).max(200.0_f32);
                let side_margin = ((outer_w - stage_w) * 0.5_f32).max(0.0_f32);
                let stage_fill = if let Some(bg) = node.attr_or_prop("background") {
                    parse_sml_color(bg, Color32::TRANSPARENT)
                } else {
                    Color32::TRANSPARENT
                };
                let stage_stroke_w = if stage_fill == Color32::TRANSPARENT
                    || stage_fill == self.theme.background
                {
                    0.0_f32
                } else {
                    1.0_f32
                };
                let stage_stroke = if stage_stroke_w > 0.0_f32 {
                    Stroke::new(stage_stroke_w, self.theme.border)
                } else {
                    Stroke::NONE
                };
                let stage_inner_w = (stage_w - stage_stroke_w * 2.0_f32).max(160.0_f32);

                ui.horizontal_top(|ui| {
                    if side_margin > 0.5_f32 {
                        ui.add_space(side_margin);
                    }
                    egui::Frame::none()
                        .fill(stage_fill)
                        .stroke(stage_stroke)
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(stage_inner_w, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(stage_inner_w);
                                    ui.set_max_width(stage_inner_w);
                                    ui.spacing_mut().item_spacing.y = 0.0_f32;

                                    let mut in_body_flow = false;
                                    let mut body_batch: Vec<SmlNode> = Vec::new();
                                    for child in &node.children {
                                        let is_flush_bleed = matches!(
                                            child.kind.as_str(),
                                            "header"
                                                | "banner"
                                                | "navbar"
                                                | "image"
                                                | "img"
                                                | "picture"
                                                | "container"
                                        ) && !in_body_flow
                                            && child.span() >= 12;

                                        if is_flush_bleed {
                                            self.render_sml_node(ctx, ui, child, time);
                                            if child.kind == "navbar" {
                                                in_body_flow = true;
                                            }
                                        } else {
                                            in_body_flow = true;
                                            body_batch.push(child.clone());
                                        }
                                    }
                                    if !body_batch.is_empty() {
                                        egui::Frame::none()
                                            .inner_margin(egui::Margin::symmetric(
                                                28.0_f32, 12.0_f32,
                                            ))
                                            .show(ui, |ui| {
                                                let body_w =
                                                    (stage_inner_w - 56.0_f32).max(120.0_f32);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(body_w, 0.0_f32),
                                                    egui::Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.set_width(body_w);
                                                        ui.set_max_width(body_w);
                                                        ui.spacing_mut().item_spacing.y = 10.0_f32;
                                                        self.render_span_aware_blocks(
                                                            ctx,
                                                            ui,
                                                            &body_batch,
                                                            16.0_f32,
                                                            true,
                                                            time,
                                                        );
                                                    },
                                                );
                                            });
                                    }
                                    ui.add_space(20.0_f32);
                                },
                            );
                        });
                });
            }

            "navbar" => {
                self.render_navbar(ctx, ui, node, time);
            }
            "nav_link" => {
                let bf = self.theme.font_body.clone();
                self.render_link_node(ctx, ui, node, &bf, self.theme.font_size, time);
            }

            // --- HEADINGS (h1 .. h6) ---
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading" => {
                let level = match node.kind.as_str() {
                    "h1" => 1,
                    "h2" => 2,
                    "h3" => 3,
                    "h4" => 4,
                    "h5" => 5,
                    "h6" => 6,
                    _ => node.f32_prop("level").unwrap_or(2.0_f32) as usize,
                };
                let hs = self.theme.heading_size;
                let ss = self.theme.subheading_size;
                let default_size = match level {
                    1 => hs,
                    2 => (hs * 0.85_f32).max(ss),
                    3 => ss,
                    4 => (ss * 0.92_f32).max(14.5_f32),
                    5 => self.theme.font_size,
                    _ => 12.0_f32,
                };
                let size = node.f32_prop("size").unwrap_or(default_size);
                let font = self.resolve_node_font(node, &self.theme.font_heading);
                let default_col = if level == 6 {
                    self.theme.accent
                } else {
                    self.theme.text_primary
                };
                let color = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, default_col))
                    .unwrap_or(default_col);
                let align_raw = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| match ui.layout().horizontal_align() {
                        egui::Align::Center => "center".into(),
                        egui::Align::Max => "right".into(),
                        _ => "left".into(),
                    })
                    .to_ascii_lowercase();
                let wrap_mode = if node.bool_prop("wrap", true) {
                    TextWrapMode::Wrap
                } else {
                    TextWrapMode::Truncate
                };
                let text = node.plain_text();
                let margin_y = node.f32_prop("margin_y").unwrap_or(0.0_f32).clamp(0.0_f32, 48.0_f32);
                if margin_y > 0.5_f32 {
                    ui.add_space(margin_y * 0.4_f32);
                }
                if !text.is_empty() {
                    let display_txt = if level == 6 {
                        text.to_uppercase()
                    } else {
                        text
                    };
                    let wrap_bool = node.bool_prop("wrap", true);
                    let w = ui.available_width();
                    if let Some(hs_shadow) = self.scm_registry.resolve_heading_shadow(node) {
                        let font_id = resolve_font_id(&font, self.scaled(size));
                        let wrap_w = if wrap_bool { w.max(60.0_f32) } else { f32::INFINITY };
                        let fg_galley =
                            ui.painter()
                                .layout(display_txt.clone(), font_id.clone(), color, wrap_w);
                        let sz = fg_galley.size();
                        let alloc_w = w.max(sz.x);
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(alloc_w, sz.y + 4.0_f32),
                            Sense::hover(),
                        );
                        let draw_x = if align_raw == "center" || align_raw == "centre" {
                            rect.left() + ((rect.width() - sz.x) * 0.5_f32).max(0.0_f32)
                        } else if align_raw == "right" {
                            (rect.right() - sz.x).max(rect.left())
                        } else {
                            rect.left()
                        };
                        let base_pos = Pos2::new(draw_x, rect.top() + 2.0_f32);
                        let shadow_col = match hs_shadow.color.as_deref() {
                            Some(c) if c.eq_ignore_ascii_case("accent") => self.theme.accent,
                            Some(c) => parse_sml_color(
                                c,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                            ),
                            None => Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                        };

                        let painter = ui.painter();
                        match hs_shadow.mode.as_str() {
                            "mouse" => {
                                let center = Pos2::new(
                                    base_pos.x + sz.x * 0.5_f32,
                                    base_pos.y + sz.y * 0.5_f32,
                                );
                                let (dx, dy) = if let Some(ptr) =
                                    ctx.input(|i| i.pointer.hover_pos())
                                {
                                    (
                                        ((center.x - ptr.x) / 25.0_f32).clamp(-18.0_f32, 18.0_f32),
                                        ((center.y - ptr.y) / 25.0_f32).clamp(-14.0_f32, 14.0_f32),
                                    )
                                } else {
                                    (3.0_f32, 5.0_f32)
                                };
                                let b = (hs_shadow.blur * 0.35_f32).clamp(1.0_f32, 5.0_f32);
                                let base_a = shadow_col.a().max(95);
                                for (ox, oy, a_mul) in [
                                    (dx, dy, 0.72_f32),
                                    (dx - b, dy, 0.28_f32),
                                    (dx + b, dy, 0.28_f32),
                                    (dx, dy - b, 0.28_f32),
                                    (dx, dy + b, 0.28_f32),
                                ] {
                                    let sc = Color32::from_rgba_unmultiplied(
                                        shadow_col.r(),
                                        shadow_col.g(),
                                        shadow_col.b(),
                                        (base_a as f32 * a_mul) as u8,
                                    );
                                    let g = painter.layout(
                                        display_txt.clone(),
                                        font_id.clone(),
                                        sc,
                                        wrap_w,
                                    );
                                    painter.galley(base_pos + Vec2::new(ox, oy), g, sc);
                                }
                                if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                    ctx.request_repaint();
                                }
                            }
                            "layered_3d" => {
                                // Ground drop shadow behind the 3D extrusion
                                let ground = Color32::from_rgba_unmultiplied(0, 0, 0, 115);
                                let g_drop = painter.layout(
                                    display_txt.clone(),
                                    font_id.clone(),
                                    ground,
                                    wrap_w,
                                );
                                let l_max = hs_shadow.layers as f32;
                                painter.galley(
                                    base_pos
                                        + Vec2::new(
                                            hs_shadow.offset_x * (l_max + 2.5_f32),
                                            hs_shadow.offset_y * (l_max + 3.5_f32),
                                        ),
                                    g_drop,
                                    ground,
                                );
                                // Stacked 3D extrusion slices back-to-front
                                for layer in (1..=hs_shadow.layers).rev() {
                                    let frac = 1.0_f32 - (layer as f32 / (l_max + 2.0_f32));
                                    let shade = 0.28_f32 + 0.42_f32 * frac;
                                    let sc = Color32::from_rgba_unmultiplied(
                                        (shadow_col.r() as f32 * shade) as u8,
                                        (shadow_col.g() as f32 * shade) as u8,
                                        (shadow_col.b() as f32 * shade) as u8,
                                        235,
                                    );
                                    let g = painter.layout(
                                        display_txt.clone(),
                                        font_id.clone(),
                                        sc,
                                        wrap_w,
                                    );
                                    painter.galley(
                                        base_pos
                                            + Vec2::new(
                                                hs_shadow.offset_x * layer as f32,
                                                hs_shadow.offset_y * layer as f32,
                                            ),
                                        g,
                                        sc,
                                    );
                                }
                            }
                            "neon" => {
                                let r1 = (hs_shadow.blur * 0.22_f32).clamp(1.2_f32, 3.5_f32);
                                let r2 = (hs_shadow.blur * 0.50_f32).clamp(2.5_f32, 7.0_f32);
                                for (rad, alpha) in [(r2, 42_u8), (r1, 92_u8)] {
                                    let sc = Color32::from_rgba_unmultiplied(
                                        shadow_col.r(),
                                        shadow_col.g(),
                                        shadow_col.b(),
                                        alpha,
                                    );
                                    for (ox, oy) in [
                                        (-rad, 0.0_f32),
                                        (rad, 0.0_f32),
                                        (0.0_f32, -rad),
                                        (0.0_f32, rad),
                                        (-rad * 0.7_f32, -rad * 0.7_f32),
                                        (rad * 0.7_f32, rad * 0.7_f32),
                                    ] {
                                        let g = painter.layout(
                                            display_txt.clone(),
                                            font_id.clone(),
                                            sc,
                                            wrap_w,
                                        );
                                        painter.galley(base_pos + Vec2::new(ox, oy), g, sc);
                                    }
                                }
                            }
                            _ => {
                                // Classic static drop shadow (offset_x, offset_y, blur, color)
                                let b = (hs_shadow.blur * 0.30_f32).clamp(0.0_f32, 4.5_f32);
                                let base_a = shadow_col.a().max(95);
                                let taps: [(f32, f32, f32); 5] = if b > 0.4_f32 {
                                    [
                                        (hs_shadow.offset_x, hs_shadow.offset_y, 0.78_f32),
                                        (hs_shadow.offset_x - b, hs_shadow.offset_y, 0.28_f32),
                                        (hs_shadow.offset_x + b, hs_shadow.offset_y, 0.28_f32),
                                        (hs_shadow.offset_x, hs_shadow.offset_y - b, 0.28_f32),
                                        (hs_shadow.offset_x, hs_shadow.offset_y + b, 0.28_f32),
                                    ]
                                } else {
                                    [(hs_shadow.offset_x, hs_shadow.offset_y, 1.0_f32); 5]
                                };
                                let count = if b > 0.4_f32 { 5 } else { 1 };
                                for &(ox, oy, mul) in &taps[..count] {
                                    let sc = Color32::from_rgba_unmultiplied(
                                        shadow_col.r(),
                                        shadow_col.g(),
                                        shadow_col.b(),
                                        (base_a as f32 * mul) as u8,
                                    );
                                    let g = painter.layout(
                                        display_txt.clone(),
                                        font_id.clone(),
                                        sc,
                                        wrap_w,
                                    );
                                    painter.galley(base_pos + Vec2::new(ox, oy), g, sc);
                                }
                            }
                        }
                        painter.galley(base_pos, fg_galley, color);
                        if margin_y > 0.5_f32 {
                            ui.add_space(margin_y * 0.6_f32);
                        }
                        return;
                    }
                    let h_bg = node
                        .attr_or_prop("background")
                        .map(|c| parse_sml_color(c, Color32::TRANSPARENT))
                        .unwrap_or(Color32::TRANSPARENT);
                    let h_border_col = node
                        .attr_or_prop("border_color")
                        .map(|c| parse_sml_color(c, Color32::TRANSPARENT))
                        .unwrap_or(Color32::TRANSPARENT);
                    let h_border_w = if h_border_col.a() > 0 {
                        node.f32_prop("border_width").unwrap_or(1.5_f32).clamp(0.0_f32, 24.0_f32)
                    } else {
                        0.0_f32
                    };
                    let has_h_box = h_bg.a() > 0 || h_border_w > 0.01_f32;
                    let h_pad = if has_h_box {
                        node.f32_prop("padding").unwrap_or(14.0_f32).clamp(2.0_f32, 48.0_f32)
                    } else {
                        0.0_f32
                    };
                    let h_rad = node.f32_prop("radius").unwrap_or(4.0_f32).clamp(0.0_f32, 48.0_f32);
                    let h_inner_w = (w - h_pad * 2.0_f32 - h_border_w * 2.0_f32).max(40.0_f32);
                    let h_frame = if has_h_box {
                        egui::Frame::none()
                            .fill(h_bg)
                            .stroke(if h_border_w > 0.01_f32 {
                                Stroke::new(h_border_w, h_border_col)
                            } else {
                                Stroke::NONE
                            })
                            .rounding(Rounding::same(h_rad))
                            .inner_margin(egui::Margin::same(h_pad))
                    } else {
                        egui::Frame::none()
                    };
                    let h_resp = h_frame
                        .show(ui, |ui| {
                            if has_h_box {
                                ui.set_width(h_inner_w);
                            }
                            if align_raw == "center"
                                || align_raw == "centre"
                                || align_raw == "right"
                                || align_raw == "justify"
                                || align_raw == "justified"
                            {
                                let h_align = if align_raw == "right" {
                                    egui::Align::Max
                                } else if align_raw == "center" || align_raw == "centre" {
                                    egui::Align::Center
                                } else {
                                    egui::Align::Min
                                };
                                ui.allocate_ui_with_layout(
                                    Vec2::new(h_inner_w, 0.0_f32),
                                    egui::Layout::top_down(h_align),
                                    |ui| {
                                        ui.set_max_width(h_inner_w);
                                        let job = self.styled_node_aligned_job(
                                            ui,
                                            node,
                                            &display_txt,
                                            &font,
                                            size,
                                            color,
                                            &align_raw,
                                            h_inner_w,
                                            wrap_bool,
                                        );
                                        self.render_selectable_label(
                                            ctx,
                                            ui,
                                            egui::Label::new(job).wrap_mode(wrap_mode),
                                            &display_txt,
                                        )
                                    },
                                )
                                .inner
                            } else {
                                let job = self.styled_node_aligned_job(
                                    ui,
                                    node,
                                    &display_txt,
                                    &font,
                                    size,
                                    color,
                                    &align_raw,
                                    h_inner_w,
                                    wrap_bool,
                                );
                                self.render_selectable_label(
                                    ctx,
                                    ui,
                                    egui::Label::new(job).wrap_mode(wrap_mode),
                                    &display_txt,
                                )
                            }
                        })
                        .inner;
                    if let Some(raw_href) = node
                        .clean_prop("href")
                        .filter(|h| !h.trim().is_empty())
                    {
                        let pre_resolved = if !raw_href.starts_with('#')
                            && self.current_base_url.is_some()
                        {
                            resolve_url_against_base(&raw_href, self.current_base_url.as_ref())
                        } else {
                            raw_href
                        };
                        let resolved_href = self.normalize_address_target(&pre_resolved);
                        let hit = ui.interact(
                            h_resp.rect,
                            h_resp.id.with("heading_node_href_hit"),
                            Sense::click(),
                        );
                        if hit.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            self.status_toast = format!("🔗 {}", resolved_href);
                        }
                        if hit.clicked() && !resolved_href.is_empty() {
                            self.navigate_to(&resolved_href);
                        }
                    }
                }
                for child in &node.children {
                    if matches!(child.kind.as_str(), "image" | "img" | "picture" | "link" | "a") {
                        self.render_sml_node(ctx, ui, child, time);
                    }
                }
                ui.add_space((4.0_f32 + margin_y * 0.35_f32).min(24.0_f32));
            }

            // --- SEPARATORS & BREAKS ---
            "divider" | "hr" => {
                crate::theme::paint_styled_horizontal_line(ui, node, self.theme.border);
            }
            "spacer" | "br" | "wbr" => {
                let h = node
                    .f32_prop("size")
                    .or_else(|| node.f32_prop("height"))
                    .unwrap_or(8.0_f32)
                    * self.zoom;
                ui.add_space(h);
            }

            // --- CLEAN WEB / CONTENT CARD (`card`) ---
            "card" => {
                let pos_mode = node
                    .raw_prop_clean("position")
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let lock_middle = matches!(
                    pos_mode.as_str(),
                    "center" | "middle" | "hold_middle" | "locked" | "fixed-center"
                ) || node.bool_prop("lock_middle", false);
                let is_pct_prop = |k: &str| {
                    node.attr_or_prop(k)
                        .map(|v| v.trim().trim_matches('"').trim_matches('\'').ends_with('%'))
                        .unwrap_or(false)
                };
                let explicit_w = node.resolve_dim_px("width", outer_w).map(|w| {
                    if is_pct_prop("width") { w } else { w * self.zoom }
                });
                let card_max_w = explicit_w
                    .or_else(|| {
                        node.resolve_dim_px("max_width", outer_w).map(|mw| {
                            if is_pct_prop("max_width") { mw } else { mw * self.zoom }
                        })
                    })
                    .unwrap_or_else(|| {
                        if node.attr_or_prop("offset_x").is_some()
                            && !lock_middle
                            && node.span() < 12
                        {
                            ((node.span() as f32 / 12.0_f32) * outer_w).clamp(120.0_f32, outer_w)
                        } else if lock_middle && outer_w > 820.0_f32 {
                            (760.0_f32 * self.zoom).min(outer_w)
                        } else {
                            outer_w
                        }
                    });
                let card_outer_w = outer_w.min(card_max_w).max(120.0_f32);
                let box_center = lock_middle
                    || node
                        .raw_prop_clean("box_align")
                        .map(|b| b.eq_ignore_ascii_case("center"))
                        .unwrap_or(false);
                let offset_x = node.resolve_dim_px("offset_x", outer_w).unwrap_or(0.0_f32);
                let offset_y = node.f32_prop("offset_y").unwrap_or(0.0_f32);
                let side_pad = if box_center {
                    (((outer_w - card_outer_w) * 0.5_f32) + offset_x)
                        .clamp(0.0_f32, (outer_w - card_outer_w).max(0.0_f32))
                } else {
                    offset_x.max(0.0_f32).min((outer_w - card_outer_w).max(0.0_f32))
                };
                if offset_y > 0.5_f32 {
                    ui.add_space(offset_y);
                }
                let base_card_bg = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, self.theme.surface))
                    .unwrap_or(self.theme.surface);
                let card_bg = if let Some(grad_to) = node.attr_or_prop("gradient_to") {
                    let g = parse_sml_color(grad_to, base_card_bg);
                    Color32::from_rgba_unmultiplied(
                        ((base_card_bg.r() as u16 + g.r() as u16) / 2) as u8,
                        ((base_card_bg.g() as u16 + g.g() as u16) / 2) as u8,
                        ((base_card_bg.b() as u16 + g.b() as u16) / 2) as u8,
                        base_card_bg.a().max(g.a()),
                    )
                } else {
                    base_card_bg
                };
                let text_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, self.theme.text_primary))
                    .unwrap_or(self.theme.text_primary);
                let pad_val = node.f32_prop("padding").unwrap_or(16.0_f32).clamp(4.0_f32, 64.0_f32);
                let pad_x = pad_val;
                let indent_px = node.f32_prop("indent").unwrap_or(0.0_f32).clamp(0.0_f32, 160.0_f32);
                let show_bullets = node.bool_prop("bullets", false);
                let radius = node.f32_prop("radius").unwrap_or(10.0_f32).clamp(0.0_f32, 48.0_f32);
                let border_w = node.f32_prop("border_width").unwrap_or(1.0_f32).clamp(0.0_f32, 24.0_f32);
                let border_col = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, self.theme.border))
                    .unwrap_or(self.theme.border);
                let border_left_w = node
                    .f32_prop("border_left_width")
                    .unwrap_or(0.0_f32)
                    .clamp(0.0_f32, 18.0_f32);
                let border_left_col = node
                    .attr_or_prop("border_left_color")
                    .map(|c| parse_sml_color(c, self.theme.accent))
                    .unwrap_or(self.theme.accent);
                let margin_y = node.f32_prop("margin_y").unwrap_or(6.0_f32).clamp(0.0_f32, 48.0_f32);

                let default_align = if self.theme.is_dark
                    || node.attr_or_prop("border_left_width").is_some()
                    || node.attr_or_prop("padding").is_some()
                {
                    "left"
                } else {
                    "center"
                };
                let align_str = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| default_align.into())
                    .to_ascii_lowercase();
                let card_align = match align_str.as_str() {
                    "center" => egui::Align::Center,
                    "right" => egui::Align::Max,
                    _ => egui::Align::Min,
                };
                let wrap_mode = if node.bool_prop("wrap", true) {
                    TextWrapMode::Wrap
                } else {
                    TextWrapMode::Truncate
                };
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);

                if margin_y > 6.5_f32 {
                    ui.add_space((margin_y - 6.0_f32) * 0.5_f32);
                }

                ui.horizontal_top(|ui| {
                    if side_pad > 0.5_f32 {
                        ui.add_space(side_pad);
                    }
                    let card_bg_img = node
                        .clean_prop("bg_image")
                        .or_else(|| node.clean_prop("background_image"))
                        .or_else(|| node.clean_prop("wallpaper"))
                        .filter(|s| !s.trim().is_empty());
                    let card_bg_mode = node
                        .raw_prop_clean("bg_mode")
                        .or_else(|| node.raw_prop_clean("bg_repeat"))
                        .unwrap_or_else(|| "cover".into());
                    let card_bg_tex = card_bg_img.as_deref().and_then(|s| {
                        self.request_or_get_texture_with_mode(
                            ctx,
                            s,
                            node.bool_prop("full_resolution", false),
                        )
                    });
                    let card_bg_shape_idx = if card_bg_tex.is_some() {
                        Some(ui.painter().add(egui::Shape::Noop))
                    } else {
                        None
                    };
                    let card_stroke = if border_col.a() == 0 || border_w <= 0.01_f32 {
                        Stroke::NONE
                    } else {
                        Stroke::new(border_w, border_col)
                    };
                    let mut frame = egui::Frame::none()
                        .fill(if card_bg_tex.is_some() {
                            Color32::TRANSPARENT
                        } else {
                            card_bg
                        })
                        .stroke(card_stroke)
                        .rounding(Rounding::same(radius))
                        .inner_margin(egui::Margin {
                            left: pad_x + border_left_w + indent_px,
                            right: pad_x,
                            top: pad_val,
                            bottom: pad_val,
                        });
                    if let Some(sh) = crate::theme::node_box_shadow(node, self.theme.accent) {
                        frame = frame.shadow(sh);
                    } else if matches!(pos_mode.as_str(), "sticky" | "fixed") {
                        frame = frame.shadow(egui::epaint::Shadow {
                            offset: Vec2::new(0.0, 2.0),
                            blur: 8.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(28),
                        });
                    }
                    let frame_resp = frame.show(ui, |ui| {
                        let c_inner_w = (card_outer_w
                            - (pad_x * 2.0_f32 + border_w * 2.0_f32 + border_left_w + indent_px))
                            .max(48.0_f32);
                        ui.set_max_width(c_inner_w);
                        let layout = egui::Layout::top_down(card_align);
                        ui.allocate_ui_with_layout(Vec2::new(c_inner_w, 0.0_f32), layout, |ui| {
                            ui.set_width(c_inner_w);
                            ui.set_max_width(c_inner_w);
                            ui.spacing_mut().item_spacing.y = 8.0_f32;
                            let hf = self.resolve_node_font(node, &self.theme.font_heading);
                            let bf = self.resolve_node_font(node, &self.theme.font_body);
                            let body_sz = node.f32_prop("size").unwrap_or(self.theme.font_size);

                            if let Some(badge_txt) = node.raw_prop_clean("badge") {
                                egui::Frame::none()
                                    .fill(Color32::from_rgba_unmultiplied(
                                        self.theme.accent.r(),
                                        self.theme.accent.g(),
                                        self.theme.accent.b(),
                                        34,
                                    ))
                                    .stroke(Stroke::new(1.0_f32, self.theme.accent))
                                    .rounding(Rounding::same(99.0_f32))
                                    .inner_margin(egui::Margin::symmetric(9.0_f32, 2.5_f32))
                                    .show(ui, |ui| {
                                        ui.label(
                                            self.styled_text(
                                                badge_txt,
                                                &bf,
                                                11.0_f32,
                                                self.theme.accent,
                                            )
                                            .strong(),
                                        );
                                    });
                            }

                            if let Some(title) = &node.title {
                                let title_sz = node
                                    .f32_prop("heading_size")
                                    .unwrap_or_else(|| {
                                        node.f32_prop("size")
                                            .map(|s| (s * 1.18_f32).max(13.0_f32))
                                            .unwrap_or(self.theme.subheading_size)
                                    });
                                let title_job = self.styled_node_aligned_job(
                                    ui,
                                    node,
                                    title,
                                    &hf,
                                    title_sz,
                                    text_fg,
                                    &align_str,
                                    ui.available_width(),
                                    node.bool_prop("wrap", true),
                                );
                                self.render_selectable_label(
                                    ctx,
                                    ui,
                                    egui::Label::new(title_job).wrap_mode(wrap_mode),
                                    title,
                                );
                            }
                            if let Some(card_author) = node.raw_prop_clean("author") {
                                let auth_lbl = format!("By {}", card_author);
                                self.render_selectable_label(
                                    ctx,
                                    ui,
                                    egui::Label::new(self.styled_text(
                                        &auth_lbl,
                                        &bf,
                                        12.0_f32,
                                        self.theme.text_muted,
                                    ))
                                    .wrap_mode(wrap_mode),
                                    &auth_lbl,
                                );
                            }
                            if let Some(headline) = node.raw_prop_clean("headline") {
                                if !headline.trim().is_empty() {
                                    let hl_sz = (body_sz * 1.18_f32).max(15.0_f32);
                                    let hl_job = self.styled_node_aligned_job(
                                        ui,
                                        node,
                                        &headline,
                                        &hf,
                                        hl_sz,
                                        text_fg,
                                        &align_str,
                                        ui.available_width(),
                                        node.bool_prop("wrap", true),
                                    );
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(hl_job).wrap_mode(wrap_mode),
                                        &headline,
                                    );
                                }
                            }
                            if let Some(status) = node
                                .raw_prop_clean("subtitle")
                                .or_else(|| node.raw_prop_clean("status"))
                            {
                                if !status.trim().is_empty() {
                                    let st_job = self.styled_node_aligned_job(
                                        ui,
                                        node,
                                        &status,
                                        &bf,
                                        12.0_f32,
                                        self.theme.text_muted,
                                        &align_str,
                                        ui.available_width(),
                                        node.bool_prop("wrap", true),
                                    );
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(st_job).wrap_mode(wrap_mode),
                                        &status,
                                    );
                                }
                            }
                            let card_wrap_bool = node.bool_prop("wrap", true);
                            let card_avail_w = ui.available_width();
                            let card_bullet_style = crate::theme::node_bullet_style(node);
                            let card_text_cols = node
                                .f32_prop("text_columns")
                                .map(|v| (v.round() as usize).clamp(1, 3))
                                .unwrap_or(1);
                            let card_col_gap = node
                                .f32_prop("column_gap")
                                .unwrap_or(18.0_f32)
                                .clamp(4.0_f32, 48.0_f32)
                                * self.zoom;
                            if card_text_cols >= 2 && !node.body_text.is_empty() {
                                let cols_data = crate::theme::split_body_into_columns(
                                    &node.body_text,
                                    card_text_cols,
                                );
                                let num_c = cols_data.len().max(1);
                                let col_w = ((card_avail_w
                                    - card_col_gap * (num_c.saturating_sub(1) as f32))
                                    / num_c as f32)
                                    .max(60.0_f32);
                                ui.horizontal_top(|ui| {
                                    let mut global_idx = 0usize;
                                    for (c_i, col_paras) in cols_data.iter().enumerate() {
                                        if c_i > 0 {
                                            ui.add_space(card_col_gap);
                                        }
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_w, 0.0_f32),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_width(col_w);
                                                ui.set_max_width(col_w);
                                                for txt in col_paras {
                                                    let disp = if show_bullets
                                                        && !txt.trim_start().starts_with('•')
                                                    {
                                                        format!(
                                                            "{}  {}",
                                                            crate::theme::format_bullet_marker(
                                                                card_bullet_style.as_deref(),
                                                                global_idx
                                                            ),
                                                            txt
                                                        )
                                                    } else {
                                                        txt.clone()
                                                    };
                                                    global_idx += 1;
                                                    let job = self.styled_node_aligned_job(
                                                        ui,
                                                        node,
                                                        &disp,
                                                        &bf,
                                                        body_sz,
                                                        text_fg,
                                                        &align_str,
                                                        col_w,
                                                        card_wrap_bool,
                                                    );
                                                    self.render_selectable_label(
                                                        ctx,
                                                        ui,
                                                        egui::Label::new(job).wrap_mode(wrap_mode),
                                                        &disp,
                                                    );
                                                }
                                            },
                                        );
                                    }
                                });
                            } else {
                            for (p_idx, txt) in node.body_text.iter().enumerate() {
                                let disp = if show_bullets && !txt.trim_start().starts_with('•') {
                                    format!(
                                        "{}  {}",
                                        crate::theme::format_bullet_marker(
                                            card_bullet_style.as_deref(),
                                            p_idx
                                        ),
                                        txt
                                    )
                                } else {
                                    txt.clone()
                                };
                                let job = self.styled_node_aligned_job(
                                    ui,
                                    node,
                                    &disp,
                                    &bf,
                                    body_sz,
                                    text_fg,
                                    &align_str,
                                    card_avail_w,
                                    card_wrap_bool,
                                );
                                self.render_selectable_label(
                                    ctx,
                                    ui,
                                    egui::Label::new(job).wrap_mode(wrap_mode),
                                    &disp,
                                );
                            }
                            }
                            let aligned_card_children: Vec<SmlNode> = node
                                .children
                                .iter()
                                .map(|c| {
                                    let mut cl = c.clone();
                                    if cl.attr_or_prop("align").is_none() && align_str != "left" {
                                        cl.set_attr_clean("align", &align_str);
                                    }
                                    if cl.attr_or_prop("wrap").is_none() && !card_wrap_bool {
                                        cl.set_attr_clean("wrap", "false");
                                    }
                                    for k in ["weight", "bold", "italic", "underline", "link_color"] {
                                        if cl.attr_or_prop(k).is_none() {
                                            if let Some(v) = node.raw_prop_clean(k) {
                                                cl.set_attr_clean(k, v);
                                            }
                                        }
                                    }
                                    cl
                                })
                                .collect();
                            self.render_span_aware_blocks(
                                ctx,
                                ui,
                                &aligned_card_children,
                                12.0_f32,
                                false,
                                time,
                            );
                            if min_h > 20.0_f32 {
                                let target_inner_h =
                                    (min_h - pad_val * 2.0_f32).max(20.0_f32);
                                let natural_inner_h = ui.min_rect().height();
                                if target_inner_h > natural_inner_h {
                                    let filler = target_inner_h - natural_inner_h;
                                    ui.allocate_rect(
                                        Rect::from_min_size(
                                            ui.min_rect().min,
                                            Vec2::new(1.0_f32, target_inner_h),
                                        ),
                                        Sense::hover(),
                                    );
                                    self.current_col_snap_filler += filler;
                                }
                            }
                        });
                    });

                    if let (Some(idx), Some(ref tex)) = (card_bg_shape_idx, &card_bg_tex) {
                        let shapes = crate::theme::build_wallpaper_shapes_clipped(
                            frame_resp.response.rect,
                            ui.clip_rect(),
                            tex,
                            &card_bg_mode,
                            255,
                        );
                        if !shapes.is_empty() {
                            ui.painter().set(idx, egui::Shape::Vec(shapes));
                        }
                    }
                    if border_left_w > 0.5_f32 {
                        let r = frame_resp.response.rect;
                        let bar = Rect::from_min_max(
                            r.min,
                            Pos2::new((r.min.x + border_left_w).min(r.max.x), r.max.y),
                        );
                        ui.painter().rect_filled(bar, Rounding::ZERO, border_left_col);
                    }
                });
                if let Some(explicit_my) = node.f32_prop("margin_y") {
                    if explicit_my > 0.5_f32 {
                        ui.add_space(explicit_my.clamp(0.0_f32, 48.0_f32) * 0.5_f32);
                    }
                }
            }

            // --- FILE DOWNLOAD WIDGET (`download`) ---
            "download" => {
                let src = node
                    .clean_prop("src")
                    .or_else(|| node.clean_prop("href"))
                    .unwrap_or_default();
                let fname = node.raw_prop_clean("filename");
                let size_meta = node.raw_prop_clean("size");
                let label = node
                    .title
                    .clone()
                    .unwrap_or_else(|| infer_filename_from_url(&src));
                let bf = self.theme.font_body.clone();
                let mf = self.theme.font_mono.clone();
                let btn_bg = Color32::from_rgba_unmultiplied(
                    self.theme.accent.r(),
                    self.theme.accent.g(),
                    self.theme.accent.b(),
                    34,
                );
                let dl_inner_w = (outer_w - 26.0_f32).max(52.0_f32);
                self.subtle_section_frame().show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(dl_inner_w, 0.0_f32),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(dl_inner_w);
                            ui.set_max_width(dl_inner_w);
                            ui.add(
                                egui::Label::new(
                                    self.styled_text(
                                        format!("📦 {}", label),
                                        &bf,
                                        13.2_f32,
                                        self.theme.text_primary,
                                    )
                                    .strong(),
                                )
                                .wrap_mode(TextWrapMode::Wrap),
                            );
                            if fname.is_some() || size_meta.is_some() {
                                let meta_line = match (&fname, &size_meta) {
                                    (Some(f), Some(s)) => format!("{}  •  {}", f, s),
                                    (Some(f), None) => f.clone(),
                                    (None, Some(s)) => s.clone(),
                                    (None, None) => String::new(),
                                };
                                ui.add(
                                    egui::Label::new(self.styled_text(
                                        meta_line,
                                        &mf,
                                        11.0_f32,
                                        self.theme.text_muted,
                                    ))
                                    .wrap_mode(TextWrapMode::Wrap),
                                );
                            }
                            ui.add_space(6.0_f32);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0_f32, 6.0_f32);
                                if self
                                    .render_rollover_button(
                                        ctx,
                                        ui,
                                        Some(node),
                                        "⬇ Save to Downloads",
                                        &bf,
                                        12.2_f32,
                                        true,
                                        btn_bg,
                                        self.theme.text_primary,
                                        1.0_f32,
                                        self.theme.border,
                                        6.0_f32,
                                        Vec2::new(0.0_f32, 28.0_f32),
                                    )
                                    .clicked()
                                    && !src.is_empty()
                                {
                                    self.start_download_default(ctx, &src, fname.as_deref());
                                }
                                if self
                                    .render_rollover_button(
                                        ctx,
                                        ui,
                                        None,
                                        "📂 Choose Folder…",
                                        &bf,
                                        12.2_f32,
                                        false,
                                        self.theme.surface,
                                        self.theme.text_primary,
                                        1.0_f32,
                                        self.theme.border,
                                        6.0_f32,
                                        Vec2::new(0.0_f32, 28.0_f32),
                                    )
                                    .clicked()
                                    && !src.is_empty()
                                {
                                    self.start_download_save_as(ctx, &src, fname.as_deref());
                                }
                            });
                        },
                    );
                });
            }

            // --- PANEL & SEMANTIC SECTIONS ---
            "panel" => {
                let pos_mode = node
                    .raw_prop_clean("position")
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let lock_middle = matches!(
                    pos_mode.as_str(),
                    "center" | "middle" | "hold_middle" | "locked" | "fixed-center"
                ) || node.bool_prop("lock_middle", false)
                    || node
                        .raw_prop_clean("box_align")
                        .map(|b| b.eq_ignore_ascii_case("center"))
                        .unwrap_or(false);
                let offset_x = node.resolve_dim_px("offset_x", outer_w).unwrap_or(0.0_f32);
                let offset_y = node.f32_prop("offset_y").unwrap_or(0.0_f32);
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                let pad_val = node.f32_prop("padding").unwrap_or(16.0_f32).clamp(4.0_f32, 64.0_f32);
                let indent_px = node.f32_prop("indent").unwrap_or(0.0_f32).clamp(0.0_f32, 160.0_f32);
                let show_bullets = node.bool_prop("bullets", false);
                let panel_bg = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, self.theme.surface))
                    .unwrap_or(self.theme.surface);
                let panel_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, self.theme.text_primary))
                    .unwrap_or(self.theme.text_primary);
                let border_w = node.f32_prop("border_width").unwrap_or(1.0_f32).clamp(0.0_f32, 24.0_f32);
                let border_col = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, self.theme.border))
                    .unwrap_or(self.theme.border);
                let radius = node.f32_prop("radius").unwrap_or(12.0_f32).clamp(0.0_f32, 48.0_f32);
                let body_sz = node.f32_prop("size").unwrap_or(13.5_f32);

                let is_pct_prop = |k: &str| {
                    node.attr_or_prop(k)
                        .map(|v| v.trim().trim_matches('"').trim_matches('\'').ends_with('%'))
                        .unwrap_or(false)
                };
                let resolved_w = node.resolve_dim_px("width", outer_w).map(|w| {
                    if is_pct_prop("width") { w } else { w * self.zoom }
                });
                let resolved_mw = node.resolve_dim_px("max_width", outer_w).map(|mw| {
                    if is_pct_prop("max_width") { mw } else { mw * self.zoom }
                });
                let span_ratio_w = if node.attr_or_prop("offset_x").is_some()
                    && !lock_middle
                    && node.span() < 12
                {
                    Some(((node.span() as f32 / 12.0_f32) * outer_w).clamp(120.0_f32, outer_w))
                } else {
                    None
                };
                let target_panel_outer_w = if let Some(ew) = resolved_w {
                    ew.clamp(120.0_f32, outer_w)
                } else if let Some(mw) = resolved_mw {
                    outer_w.min(mw).max(120.0_f32)
                } else if let Some(sw) = span_ratio_w {
                    sw
                } else if lock_middle {
                    outer_w.min(720.0_f32 * self.zoom).max(120.0_f32)
                } else {
                    (outer_w - offset_x.max(0.0_f32)).max(120.0_f32)
                };
                let has_explicit_w =
                    resolved_w.is_some() || resolved_mw.is_some() || span_ratio_w.is_some();
                let left_pad = if lock_middle {
                    (((outer_w - target_panel_outer_w) * 0.5_f32) + offset_x)
                        .clamp(0.0_f32, (outer_w - target_panel_outer_w).max(0.0_f32))
                } else if has_explicit_w {
                    offset_x.clamp(0.0_f32, (outer_w - target_panel_outer_w).max(0.0_f32))
                } else {
                    offset_x
                        .max(0.0_f32)
                        .min((outer_w - 140.0_f32.min(outer_w)).max(0.0_f32))
                };
                let target_panel_outer_w =
                    target_panel_outer_w.min((outer_w - left_pad).max(60.0_f32));

                let wrap_mode = if node.bool_prop("wrap", true) {
                    TextWrapMode::Wrap
                } else {
                    TextWrapMode::Truncate
                };
                let align_mode = match node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| "left".into())
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "center" => egui::Align::Center,
                    "right" => egui::Align::Max,
                    _ => egui::Align::Min,
                };

                if offset_y > 0.5_f32 {
                    ui.add_space(offset_y);
                }

                ui.horizontal_top(|ui| {
                    if left_pad > 0.5_f32 {
                        ui.add_space(left_pad);
                    }
                    let panel_inner_w = (target_panel_outer_w
                        - pad_val * 2.0_f32
                        - border_w * 2.0_f32
                        - indent_px
                        - 2.0_f32)
                        .max(40.0_f32);
                    let panel_bg_img = node
                        .clean_prop("bg_image")
                        .or_else(|| node.clean_prop("background_image"))
                        .or_else(|| node.clean_prop("wallpaper"))
                        .filter(|s| !s.trim().is_empty());
                    let panel_bg_mode = node
                        .raw_prop_clean("bg_mode")
                        .or_else(|| node.raw_prop_clean("bg_repeat"))
                        .unwrap_or_else(|| "cover".into());
                    let panel_bg_tex = panel_bg_img.as_deref().and_then(|s| {
                        self.request_or_get_texture_with_mode(
                            ctx,
                            s,
                            node.bool_prop("full_resolution", false),
                        )
                    });
                    let panel_bg_shape_idx = if panel_bg_tex.is_some() {
                        Some(ui.painter().add(egui::Shape::Noop))
                    } else {
                        None
                    };
                    let panel_stroke = if border_col.a() == 0 || border_w <= 0.01_f32 {
                        Stroke::NONE
                    } else {
                        Stroke::new(border_w, border_col)
                    };
                    let mut p_frame = egui::Frame::none()
                        .fill(if panel_bg_tex.is_some() {
                            Color32::TRANSPARENT
                        } else {
                            panel_bg
                        })
                        .stroke(panel_stroke)
                        .rounding(Rounding::same(radius))
                        .inner_margin(egui::Margin {
                            left: pad_val + indent_px,
                            right: pad_val,
                            top: pad_val,
                            bottom: pad_val,
                        });
                    if let Some(sh) = crate::theme::node_box_shadow(node, self.theme.accent) {
                        p_frame = p_frame.shadow(sh);
                    } else if matches!(pos_mode.as_str(), "sticky" | "fixed") {
                        p_frame = p_frame.shadow(egui::epaint::Shadow {
                            offset: Vec2::new(0.0, 3.0),
                            blur: 10.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(38),
                        });
                    }
                    let p_resp = p_frame.show(ui, |ui| {
                        ui.set_max_width(panel_inner_w);
                        ui.allocate_ui_with_layout(
                            Vec2::new(panel_inner_w, 0.0_f32),
                            egui::Layout::top_down(align_mode),
                            |ui| {
                                ui.set_width(panel_inner_w);
                                ui.set_max_width(panel_inner_w);

                                let heading_font =
                                    self.resolve_node_font(node, &self.theme.font_heading);
                                let body_font = self.resolve_node_font(node, &self.theme.font_body);

                                if let Some(badge_txt) = node.raw_prop_clean("badge") {
                                    egui::Frame::none()
                                        .fill(Color32::from_rgba_unmultiplied(
                                            self.theme.accent.r(),
                                            self.theme.accent.g(),
                                            self.theme.accent.b(),
                                            34,
                                        ))
                                        .stroke(Stroke::new(1.0_f32, self.theme.accent))
                                        .rounding(Rounding::same(99.0_f32))
                                        .inner_margin(egui::Margin::symmetric(9.0_f32, 2.5_f32))
                                        .show(ui, |ui| {
                                            ui.label(
                                                self.styled_text(
                                                    badge_txt,
                                                    &body_font,
                                                    11.0_f32,
                                                    self.theme.accent,
                                                )
                                                .strong(),
                                            );
                                        });
                                    ui.add_space(6.0_f32);
                                }

                                if let Some(title) = &node.title {
                                    let disp_title = title.clone();
                                    let p_align = node
                                        .raw_prop_clean("align")
                                        .unwrap_or_else(|| "left".into())
                                        .to_ascii_lowercase();
                                    let title_job = self.styled_node_aligned_job(
                                        ui,
                                        node,
                                        &disp_title,
                                        &heading_font,
                                        if node.kind == "card" && node.raw_prop_clean("badge").is_some() {
                                            (body_sz * 1.16_f32).max(15.5_f32)
                                        } else {
                                            (body_sz * 0.85_f32).max(11.0_f32)
                                        },
                                        if node.attr_or_prop("color").is_some()
                                            || (node.kind == "card" && node.raw_prop_clean("badge").is_some())
                                        {
                                            panel_fg
                                        } else {
                                            self.theme.accent
                                        },
                                        &p_align,
                                        panel_inner_w,
                                        node.bool_prop("wrap", true),
                                    );
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(title_job).wrap_mode(wrap_mode),
                                        &disp_title,
                                    );
                                    ui.add_space(6.0_f32);
                                }

                                if let Some(card_author) = node.raw_prop_clean("author") {
                                    let auth_lbl = format!("By {}", card_author);
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(self.styled_text(
                                            &auth_lbl,
                                            &body_font,
                                            12.0_f32,
                                            self.theme.text_muted,
                                        ))
                                        .wrap_mode(wrap_mode),
                                        &auth_lbl,
                                    );
                                    ui.add_space(4.0_f32);
                                }

                                let has_leading_h1 = node
                                    .children
                                    .first()
                                    .map(|c| c.kind == "h1")
                                    .unwrap_or(false);
                                if has_leading_h1 {
                                    self.render_sml_node(ctx, ui, &node.children[0], time);
                                    ui.add_space(4.0_f32);
                                }

                                if let Some(avatar_src) = node.clean_prop("avatar") {
                                    let avatar_tex = self.request_or_get_texture(ctx, &avatar_src);
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(64.0_f32),
                                            Sense::hover(),
                                        );
                                        if let Some(tex) = avatar_tex {
                                            ui.painter().image(
                                                tex.id(),
                                                rect,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                        } else {
                                            ui.painter().circle_filled(
                                                rect.center(),
                                                28.0_f32,
                                                Color32::from_rgb(35, 42, 58),
                                            );
                                        }
                                        ui.add_space(8.0_f32);
                                        ui.vertical(|ui| {
                                            if let Some(headline) = node.raw_prop_clean("headline")
                                            {
                                                self.render_selectable_label(
                                                    ctx,
                                                    ui,
                                                    egui::Label::new(
                                                        self.styled_node_text(
                                                            node,
                                                            &headline,
                                                            &heading_font,
                                                            (body_sz * 1.18_f32).max(15.0_f32),
                                                            panel_fg,
                                                        )
                                                        .strong(),
                                                    )
                                                    .wrap_mode(wrap_mode),
                                                    &headline,
                                                );
                                            }
                                            if let Some(status) = node.raw_prop_clean("status") {
                                                self.render_selectable_label(
                                                    ctx,
                                                    ui,
                                                    egui::Label::new(self.styled_text(
                                                        &status,
                                                        &body_font,
                                                        12.0_f32,
                                                        self.theme.text_muted,
                                                    ))
                                                    .wrap_mode(wrap_mode),
                                                    &status,
                                                );
                                            }
                                        });
                                    });
                                    ui.add_space(10.0_f32);
                                } else {
                                    if let Some(headline) = node.raw_prop_clean("headline") {
                                        self.render_selectable_label(
                                            ctx,
                                            ui,
                                            egui::Label::new(
                                                self.styled_node_text(
                                                    node,
                                                    &headline,
                                                    &heading_font,
                                                    (body_sz * 1.18_f32).max(15.0_f32),
                                                    panel_fg,
                                                )
                                                .strong(),
                                            )
                                            .wrap_mode(wrap_mode),
                                            &headline,
                                        );
                                        ui.add_space(4.0_f32);
                                    }
                                    if let Some(status) = node.raw_prop_clean("status") {
                                        self.render_selectable_label(
                                            ctx,
                                            ui,
                                            egui::Label::new(self.styled_text(
                                                &status,
                                                &body_font,
                                                12.0_f32,
                                                self.theme.text_muted,
                                            ))
                                            .wrap_mode(wrap_mode),
                                            &status,
                                        );
                                        ui.add_space(6.0_f32);
                                    }
                                }

                                let panel_align_str = node
                                    .raw_prop_clean("align")
                                    .unwrap_or_else(|| "left".into())
                                    .to_ascii_lowercase();
                                let panel_wrap_bool = node.bool_prop("wrap", true);
                                let panel_bullet_style = crate::theme::node_bullet_style(node);
                                let panel_text_cols = node
                                    .f32_prop("text_columns")
                                    .map(|v| (v.round() as usize).clamp(1, 3))
                                    .unwrap_or(1);
                                let panel_col_gap = node
                                    .f32_prop("column_gap")
                                    .unwrap_or(18.0_f32)
                                    .clamp(4.0_f32, 48.0_f32)
                                    * self.zoom;
                                if panel_text_cols >= 2 && !node.body_text.is_empty() {
                                    let cols_data = crate::theme::split_body_into_columns(
                                        &node.body_text,
                                        panel_text_cols,
                                    );
                                    let num_c = cols_data.len().max(1);
                                    let col_w = ((panel_inner_w
                                        - panel_col_gap * (num_c.saturating_sub(1) as f32))
                                        / num_c as f32)
                                        .max(60.0_f32);
                                    ui.horizontal_top(|ui| {
                                        let mut global_idx = 0usize;
                                        for (c_i, col_paras) in cols_data.iter().enumerate() {
                                            if c_i > 0 {
                                                ui.add_space(panel_col_gap);
                                            }
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(col_w, 0.0_f32),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    ui.set_width(col_w);
                                                    ui.set_max_width(col_w);
                                                    for paragraph in col_paras {
                                                        let disp = if show_bullets
                                                            && !paragraph
                                                                .trim_start()
                                                                .starts_with('•')
                                                        {
                                                            format!(
                                                                "{}  {}",
                                                                crate::theme::format_bullet_marker(
                                                                    panel_bullet_style.as_deref(),
                                                                    global_idx
                                                                ),
                                                                paragraph
                                                            )
                                                        } else {
                                                            paragraph.clone()
                                                        };
                                                        global_idx += 1;
                                                        let job = self.styled_node_aligned_job(
                                                            ui,
                                                            node,
                                                            &disp,
                                                            &body_font,
                                                            body_sz,
                                                            panel_fg,
                                                            &panel_align_str,
                                                            col_w,
                                                            panel_wrap_bool,
                                                        );
                                                        self.render_selectable_label(
                                                            ctx,
                                                            ui,
                                                            egui::Label::new(job)
                                                                .wrap_mode(wrap_mode),
                                                            &disp,
                                                        );
                                                    }
                                                },
                                            );
                                        }
                                    });
                                } else {
                                for (p_idx, paragraph) in node.body_text.iter().enumerate() {
                                    let disp =
                                        if show_bullets && !paragraph.trim_start().starts_with('•')
                                        {
                                            format!(
                                                "{}  {}",
                                                crate::theme::format_bullet_marker(
                                                    panel_bullet_style.as_deref(),
                                                    p_idx
                                                ),
                                                paragraph
                                            )
                                        } else {
                                            paragraph.clone()
                                        };
                                    let job = self.styled_node_aligned_job(
                                        ui,
                                        node,
                                        &disp,
                                        &body_font,
                                        body_sz,
                                        panel_fg,
                                        &panel_align_str,
                                        panel_inner_w,
                                        panel_wrap_bool,
                                    );
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(job).wrap_mode(wrap_mode),
                                        &disp,
                                    );
                                }
                                }

                                let rem_children = if has_leading_h1 {
                                    &node.children[1..]
                                } else {
                                    &node.children[..]
                                };
                                if !rem_children.is_empty() {
                                    ui.add_space(6.0_f32);
                                    let aligned_panel_children: Vec<SmlNode> = rem_children
                                        .iter()
                                        .map(|c| {
                                            let mut cl = c.clone();
                                            if cl.attr_or_prop("align").is_none()
                                                && panel_align_str != "left"
                                            {
                                                cl.set_attr_clean("align", &panel_align_str);
                                            }
                                            if cl.attr_or_prop("wrap").is_none() && !panel_wrap_bool
                                            {
                                                cl.set_attr_clean("wrap", "false");
                                            }
                                            for k in ["weight", "bold", "italic", "underline", "link_color"] {
                                                if cl.attr_or_prop(k).is_none() {
                                                    if let Some(v) = node.raw_prop_clean(k) {
                                                        cl.set_attr_clean(k, v);
                                                    }
                                                }
                                            }
                                            cl
                                        })
                                        .collect();
                                    self.render_flow_children(
                                        ctx,
                                        ui,
                                        &aligned_panel_children,
                                        align_mode,
                                        false,
                                        time,
                                    );
                                }

                                if let Some(tags_raw) = node.raw_prop_clean("tags") {
                                    let tag_items: Vec<&str> = tags_raw
                                        .split([',', ';'])
                                        .map(|s| s.trim())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if !tag_items.is_empty() {
                                        ui.add_space(6.0_f32);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(5.0_f32, 4.0_f32);
                                            for tg in tag_items {
                                                egui::Frame::none()
                                                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 12))
                                                    .stroke(Stroke::new(1.0_f32, self.theme.border))
                                                    .rounding(Rounding::same(4.0_f32))
                                                    .inner_margin(egui::Margin::symmetric(6.0_f32, 2.0_f32))
                                                    .show(ui, |ui| {
                                                        ui.label(self.styled_text(
                                                            format!("#{}", tg),
                                                            &self.theme.font_mono,
                                                            10.5_f32,
                                                            self.theme.text_muted,
                                                        ));
                                                    });
                                            }
                                        });
                                    }
                                }

                                if let Some(card_href) = node.clean_prop("href") {
                                    if !card_href.is_empty() {
                                        ui.add_space(8.0_f32);
                                        let btn_fg = if self.theme.is_dark {
                                            Color32::from_rgb(15, 23, 42)
                                        } else {
                                            Color32::WHITE
                                        };
                                        let open_resp = self.render_rollover_button(
                                            ctx,
                                            ui,
                                            Some(node),
                                            "🌐 Visit .space →",
                                            &body_font,
                                            12.5_f32,
                                            true,
                                            self.theme.accent,
                                            btn_fg,
                                            0.0_f32,
                                            Color32::TRANSPARENT,
                                            6.0_f32,
                                            Vec2::new(124.0_f32, 28.0_f32),
                                        );
                                        if open_resp.clicked() {
                                            self.navigate_to(&card_href);
                                        }
                                        let card_href_menu = card_href.clone();
                                        open_resp.context_menu(|ui| {
                                            if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() {
                                                self.pending_ctx_actions.push(
                                                    DeferredUiAction::OpenLinkInNewTab(
                                                        card_href_menu.clone(),
                                                    ),
                                                );
                                                ui.close_menu();
                                            }
                                            if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() {
                                                self.pending_ctx_actions.push(
                                                    DeferredUiAction::Navigate(
                                                        card_href_menu.clone(),
                                                    ),
                                                );
                                                ui.close_menu();
                                            }
                                            if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                                                write_os_clipboard(ctx, &card_href_menu);
                                                ui.close_menu();
                                            }
                                        });
                                        open_resp.on_hover_text(&card_href);
                                    }
                                }
                                if min_h > 20.0_f32 {
                                    let target_inner_h =
                                        (min_h - pad_val * 2.0_f32).max(20.0_f32);
                                    let natural_inner_h = ui.min_rect().height();
                                    if target_inner_h > natural_inner_h {
                                        let filler = target_inner_h - natural_inner_h;
                                        ui.allocate_rect(
                                            Rect::from_min_size(
                                                ui.min_rect().min,
                                                Vec2::new(1.0_f32, target_inner_h),
                                            ),
                                            Sense::hover(),
                                        );
                                        self.current_col_snap_filler += filler;
                                    }
                                }
                            },
                        );
                    });
                    if let (Some(idx), Some(ref tex)) = (panel_bg_shape_idx, &panel_bg_tex) {
                        let shapes = crate::theme::build_wallpaper_shapes_clipped(
                            p_resp.response.rect,
                            ui.clip_rect(),
                            tex,
                            &panel_bg_mode,
                            255,
                        );
                        if !shapes.is_empty() {
                            ui.painter().set(idx, egui::Shape::Vec(shapes));
                        }
                    }
                });
            }

            "hero" | "header" | "main" | "section" | "article" | "aside" | "footer" | "hgroup"
            | "search" | "div" | "box" | "container" => {
                let is_hero = node.kind == "hero";
                let is_flush_wrapper = matches!(node.kind.as_str(), "header" | "container");
                let has_css_box = node.attr_or_prop("background").is_some()
                    || node.f32_prop("border_width").is_some()
                    || node.f32_prop("border_left_width").is_some()
                    || node.raw_prop_clean("shadow").is_some()
                    || node.raw_prop_clean("bg_image").is_some();
                let framed = is_hero || has_css_box;
                let align_raw = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| match ui.layout().horizontal_align() {
                        egui::Align::Center => "center".into(),
                        egui::Align::Max => "right".into(),
                        _ => "left".into(),
                    })
                    .to_ascii_lowercase();
                let target_align = match align_raw.as_str() {
                    "center" => egui::Align::Center,
                    "right" => egui::Align::Max,
                    _ => egui::Align::Min,
                };
                let text_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, self.theme.text_primary))
                    .unwrap_or(self.theme.text_primary);
                let text_size = node.f32_prop("size").unwrap_or(self.theme.font_size);
                let margin_y = node.f32_prop("margin_y").unwrap_or(0.0_f32).clamp(0.0_f32, 48.0_f32);
                let pos_mode = node
                    .raw_prop_clean("position")
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let lock_middle = matches!(
                    pos_mode.as_str(),
                    "center" | "middle" | "hold_middle" | "locked" | "fixed-center"
                ) || node.bool_prop("lock_middle", false);
                let offset_x = node.resolve_dim_px("offset_x", outer_w).unwrap_or(0.0_f32);
                let offset_y = node.f32_prop("offset_y").unwrap_or(0.0_f32);
                let max_w_opt = node
                    .resolve_dim_px("width", outer_w)
                    .or_else(|| node.resolve_dim_px("max_width", outer_w))
                    .or_else(|| if lock_middle { Some(760.0_f32) } else { None });
                let box_center = lock_middle
                    || node
                        .raw_prop_clean("box_align")
                        .map(|b| b.eq_ignore_ascii_case("center"))
                        .unwrap_or(false);
                let eff_outer_w = if let Some(mw) = max_w_opt {
                    outer_w.min(mw).max(60.0_f32)
                } else {
                    outer_w
                };
                let box_side_pad = if box_center && eff_outer_w < outer_w {
                    (((outer_w - eff_outer_w) * 0.5_f32) + offset_x)
                        .clamp(0.0_f32, (outer_w - eff_outer_w).max(0.0_f32))
                } else if offset_x > 0.5_f32 {
                    offset_x.min((outer_w - 60.0_f32).max(0.0_f32))
                } else {
                    0.0_f32
                };

                if offset_y > 0.5_f32 {
                    ui.add_space(offset_y);
                }
                if margin_y > 0.5_f32 {
                    ui.add_space(margin_y * 0.5_f32);
                }

                if is_flush_wrapper && node.attr_or_prop("background").is_some() {
                    let bg_col = parse_sml_color(
                        node.attr_or_prop("background").unwrap_or(""),
                        self.theme.surface,
                    );
                    let pad = node.f32_prop("padding").unwrap_or(0.0_f32).clamp(0.0_f32, 48.0_f32);
                    egui::Frame::none()
                        .fill(bg_col)
                        .inner_margin(egui::Margin::same(pad))
                        .show(ui, |ui| {
                            let inner_flush_w = (outer_w - pad * 2.0_f32).max(60.0_f32);
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_flush_w, 0.0_f32),
                                egui::Layout::top_down(target_align),
                                |ui| {
                                    ui.set_width(inner_flush_w);
                                    ui.set_max_width(inner_flush_w);
                                    self.render_semantic_header_props(ui, node, text_fg, text_size);
                                    for txt in &node.body_text {
                                        if !txt.trim().is_empty() {
                                            let bf =
                                                self.resolve_node_font(node, &self.theme.font_body);
                                            ui.label(self.styled_node_text(
                                                node, txt, &bf, text_size, text_fg,
                                            ));
                                        }
                                    }
                                    self.render_flow_children(
                                        ctx,
                                        ui,
                                        &node.children,
                                        target_align,
                                        false,
                                        time,
                                    );
                                },
                            );
                        });
                } else if framed {
                    let default_pad = if is_hero { 22.0_f32 } else { 10.0_f32 };
                    let pad = node
                        .f32_prop("padding")
                        .unwrap_or(default_pad)
                        .clamp(4.0_f32, 64.0_f32);
                    let pad_x = if node.f32_prop("padding").is_some() {
                        pad
                    } else if is_hero {
                        24.0_f32
                    } else {
                        12.0_f32
                    };
                    let default_radius = if is_hero { 14.0_f32 } else { 8.0_f32 };
                    let radius = node
                        .f32_prop("radius")
                        .unwrap_or(default_radius)
                        .clamp(0.0_f32, 48.0_f32);
                    let border_w = node.f32_prop("border_width").unwrap_or(1.0_f32).clamp(0.0_f32, 24.0_f32);
                    let border_col = node
                        .attr_or_prop("border_color")
                        .map(|c| parse_sml_color(c, self.theme.border))
                        .unwrap_or(self.theme.border);
                    let border_left_w = node
                        .f32_prop("border_left_width")
                        .unwrap_or(0.0_f32)
                        .clamp(0.0_f32, 18.0_f32);
                    let border_left_col = node
                        .attr_or_prop("border_left_color")
                        .map(|c| parse_sml_color(c, self.theme.accent))
                        .unwrap_or(self.theme.accent);
                    let base_fill = if let Some(bg) = node.attr_or_prop("background") {
                        parse_sml_color(bg, self.theme.surface)
                    } else if is_hero {
                        self.theme.surface
                    } else if self.theme.is_dark {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 7)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 6)
                    };
                    let fill_col = if let Some(grad_to) = node.attr_or_prop("gradient_to") {
                        let g = parse_sml_color(grad_to, base_fill);
                        Color32::from_rgba_unmultiplied(
                            ((base_fill.r() as u16 + g.r() as u16) / 2) as u8,
                            ((base_fill.g() as u16 + g.g() as u16) / 2) as u8,
                            ((base_fill.b() as u16 + g.b() as u16) / 2) as u8,
                            base_fill.a().max(g.a()),
                        )
                    } else {
                        base_fill
                    };

                    let mut frame = egui::Frame::none()
                        .fill(fill_col)
                        .stroke(Stroke::new(border_w, border_col))
                        .rounding(Rounding::same(radius))
                        .inner_margin(egui::Margin {
                            left: pad_x + border_left_w,
                            right: pad_x,
                            top: pad,
                            bottom: pad,
                        });
                    if node.raw_prop_clean("shadow").is_some() || is_hero {
                        frame = frame.shadow(egui::epaint::Shadow {
                            offset: Vec2::new(0.0, 2.0),
                            blur: 8.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(24),
                        });
                    }

                    let eff_boxed_w = eff_outer_w.min((outer_w - box_side_pad).max(60.0_f32));
                    let sec_w = (eff_boxed_w
                        - (pad_x * 2.0_f32 + border_w * 2.0_f32 + border_left_w))
                        .max(48.0_f32);
                    let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                    ui.horizontal_top(|ui| {
                        if box_side_pad > 0.5_f32 {
                            ui.add_space(box_side_pad);
                        }
                        let frame_resp = frame.show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(sec_w, 0.0_f32),
                                egui::Layout::top_down(target_align),
                                |ui| {
                                    ui.set_width(sec_w);
                                    ui.set_max_width(sec_w);
                                    self.render_semantic_header_props(ui, node, text_fg, text_size);
                                    for txt in &node.body_text {
                                        if !txt.trim().is_empty() {
                                            let bf =
                                                self.resolve_node_font(node, &self.theme.font_body);
                                            ui.label(self.styled_node_text(
                                                node, txt, &bf, text_size, text_fg,
                                            ));
                                        }
                                    }
                                    self.render_flow_children(
                                        ctx,
                                        ui,
                                        &node.children,
                                        target_align,
                                        true,
                                        time,
                                    );
                                    if min_h > 20.0_f32 {
                                        let target_inner_h =
                                            (min_h - pad * 2.0_f32).max(20.0_f32);
                                        let natural_inner_h = ui.min_rect().height();
                                        if target_inner_h > natural_inner_h {
                                            let filler = target_inner_h - natural_inner_h;
                                            ui.allocate_rect(
                                                Rect::from_min_size(
                                                    ui.min_rect().min,
                                                    Vec2::new(1.0_f32, target_inner_h),
                                                ),
                                                Sense::hover(),
                                            );
                                            self.current_col_snap_filler += filler;
                                        }
                                    }
                                },
                            );
                        });
                    if border_left_w > 0.5_f32 {
                            let r = frame_resp.response.rect;
                            let bar = Rect::from_min_max(
                                r.min,
                                Pos2::new((r.min.x + border_left_w).min(r.max.x), r.max.y),
                            );
                            ui.painter().rect_filled(bar, Rounding::ZERO, border_left_col);
                        }
                    });
                } else if box_side_pad > 0.5_f32 {
                    ui.horizontal_top(|ui| {
                        ui.add_space(box_side_pad);
                        ui.allocate_ui_with_layout(
                            Vec2::new(eff_outer_w, 0.0_f32),
                            egui::Layout::top_down(target_align),
                            |ui| {
                                ui.set_width(eff_outer_w);
                                ui.set_max_width(eff_outer_w);
                                self.render_semantic_header_props(ui, node, text_fg, text_size);
                                for txt in &node.body_text {
                                    if !txt.trim().is_empty() {
                                        let bf =
                                            self.resolve_node_font(node, &self.theme.font_body);
                                        ui.label(self.styled_node_text(
                                            node, txt, &bf, text_size, text_fg,
                                        ));
                                    }
                                }
                                self.render_flow_children(
                                    ctx,
                                    ui,
                                    &node.children,
                                    target_align,
                                    !is_flush_wrapper,
                                    time,
                                );
                            },
                        );
                    });
                } else {
                    ui.allocate_ui_with_layout(
                        Vec2::new(eff_outer_w, 0.0_f32),
                        egui::Layout::top_down(target_align),
                        |ui| {
                            ui.set_width(eff_outer_w);
                            ui.set_max_width(eff_outer_w);
                            self.render_semantic_header_props(ui, node, text_fg, text_size);
                            for txt in &node.body_text {
                                if !txt.trim().is_empty() {
                                    let bf = self.resolve_node_font(node, &self.theme.font_body);
                                    ui.label(self.styled_node_text(
                                        node, txt, &bf, text_size, text_fg,
                                    ));
                                }
                            }
                            self.render_flow_children(
                                ctx,
                                ui,
                                &node.children,
                                target_align,
                                !is_flush_wrapper,
                                time,
                            );
                        },
                    );
                }

                if margin_y > 0.5_f32 {
                    ui.add_space(margin_y * 0.5_f32);
                }
            }

            "address" => {
                let font = self.resolve_node_font(node, &self.theme.font_body);
                ui.label(
                    self.styled_text(node.plain_text(), &font, 12.5, self.theme.text_muted)
                        .italics(),
                );
            }

            // --- PARAGRAPHS & INLINE SPANS ---
            "p" | "text" => {
                self.render_paragraph_like(ctx, ui, node, time);
            }
            "link" | "a" => {
                let bf = self.theme.font_body.clone();
                self.render_link_node(ctx, ui, node, &bf, 13.5, time);
            }
            kind if Self::is_inline_kind(kind) => {
                let bf = self.theme.font_body.clone();
                self.render_inline_item(ctx, ui, node, &bf, 13.5, time);
            }
            "ruby" => {
                let base_txt: String = node.body_text.join(" ");
                let rt_txt: String = node
                    .children
                    .iter()
                    .filter(|c| c.kind == "rt")
                    .map(|c| c.plain_text())
                    .collect::<Vec<_>>()
                    .join(" ");
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                ui.vertical(|ui| {
                    if !rt_txt.is_empty() {
                        ui.label(self.styled_text(rt_txt, &bf, 10.0, self.theme.accent));
                    }
                    ui.label(self.styled_text(base_txt, &bf, 16.0, self.theme.text_primary));
                });
            }

            // --- QUOTATIONS & CODE BLOCKS ---
            "blockquote" | "quote" => {
                let font = self.resolve_node_font(node, "georgia");
                let bq_fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, self.theme.text_primary))
                    .unwrap_or(self.theme.text_primary);
                let bq_bg = node
                    .attr_or_prop("background")
                    .map(|c| parse_sml_color(c, Color32::from_rgba_unmultiplied(255, 255, 255, 8)))
                    .unwrap_or(Color32::from_rgba_unmultiplied(255, 255, 255, 8));
                let bq_border = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, self.theme.border))
                    .unwrap_or(self.theme.border);
                let bq_size = node.f32_prop("size").unwrap_or(14.0_f32);
                let bq_align = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| "left".into())
                    .to_ascii_lowercase();
                let bq_inner_w = (ui.available_width() - 30.0_f32).max(52.0_f32);
                let bq_text_w = (bq_inner_w - 18.0_f32).max(40.0_f32);
                egui::Frame::none()
                    .fill(bq_bg)
                    .stroke(Stroke::new(1.0_f32, bq_border))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_max_width(bq_inner_w);
                        ui.horizontal_top(|ui| {
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(3.0, 32.0), Sense::hover());
                            ui.painter().rect_filled(bar_rect, 2.0, self.theme.accent);
                            ui.add_space(6.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(bq_text_w, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(bq_text_w);
                                    ui.set_max_width(bq_text_w);
                                    if let Some(title) = &node.title {
                                        if !title.trim().is_empty() {
                                            let title_job = self.styled_node_aligned_job(
                                                ui,
                                                node,
                                                title,
                                                &font,
                                                (bq_size * 0.95_f32).max(12.5_f32),
                                                if node.attr_or_prop("color").is_some() {
                                                    bq_fg
                                                } else {
                                                    self.theme.accent
                                                },
                                                &bq_align,
                                                bq_text_w,
                                                node.bool_prop("wrap", true),
                                            );
                                            self.render_selectable_label(
                                                ctx,
                                                ui,
                                                egui::Label::new(title_job).wrap_mode(TextWrapMode::Wrap),
                                                title,
                                            );
                                            ui.add_space(3.0);
                                        }
                                    }
                                    let quote_body = if !node.body_text.is_empty() {
                                        node.body_text.join("\n")
                                    } else {
                                        node.plain_text()
                                    };
                                    let q_txt = format!("“{}”", quote_body);
                                    let q_job = self.styled_node_aligned_job(
                                        ui,
                                        node,
                                        &q_txt,
                                        &font,
                                        bq_size,
                                        bq_fg,
                                        &bq_align,
                                        bq_text_w,
                                        node.bool_prop("wrap", true),
                                    );
                                    self.render_selectable_label(
                                        ctx,
                                        ui,
                                        egui::Label::new(q_job).wrap_mode(TextWrapMode::Wrap),
                                        &q_txt,
                                    );
                                    if let Some(cite) = node.raw_prop_clean("cite") {
                                        ui.add_space(2.0);
                                        ui.add(
                                            egui::Label::new(self.styled_text(
                                                format!("— {}", cite),
                                                &self.theme.font_body,
                                                11.5,
                                                self.theme.text_muted,
                                            ))
                                            .wrap_mode(TextWrapMode::Wrap),
                                        );
                                    }
                                },
                            );
                        });
                    });
            }

            "pre" => {
                let mono = self.resolve_node_font(node, &self.theme.font_mono);
                let code_str = node.plain_text();
                let pre_inner_w = (ui.available_width() - 26.0_f32).max(56.0_f32);
                let wrap_code = node.bool_prop("wrap", false);
                egui::Frame::none()
                    .fill(Color32::from_rgb(11, 14, 21))
                    .stroke(Stroke::new(1.0_f32, self.theme.border))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(pre_inner_w, 0.0_f32),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(pre_inner_w);
                                ui.set_max_width(pre_inner_w);
                                ui.horizontal(|ui| {
                                    ui.label(self.styled_text(
                                        format!("CODE ({})", mono),
                                        &mono,
                                        10.5,
                                        self.theme.text_muted,
                                    ));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("📋 Copy").clicked() {
                                                write_os_clipboard(ctx, &code_str);
                                                self.status_toast =
                                                    "📋 Copied code block to clipboard".into();
                                            }
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                if wrap_code {
                                    ui.add(
                                        egui::Label::new(self.styled_text(
                                            code_str,
                                            &mono,
                                            12.5,
                                            self.theme.text_primary,
                                        ))
                                        .wrap_mode(TextWrapMode::Wrap),
                                    );
                                } else {
                                    egui::ScrollArea::horizontal()
                                        .id_salt(ui.next_auto_id())
                                        .max_width(pre_inner_w)
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(self.styled_text(
                                                    code_str,
                                                    &mono,
                                                    12.5,
                                                    self.theme.text_primary,
                                                ))
                                                .wrap_mode(TextWrapMode::Extend),
                                            );
                                        });
                                }
                            },
                        );
                    });
            }

            // --- NAVIGATION & ROWS ---
            "row" | "nav" => {
                let gap = node.f32_prop("gap").unwrap_or(12.0_f32);
                let row_bg_opt = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, self.theme.surface));

                let render_row_body = |this: &mut Self, ui: &mut egui::Ui| {
                    let vis_items: Vec<&SmlNode> = node
                        .children
                        .iter()
                        .filter(|n| !Self::is_hidden_input_node(n) && this.check_visibility(n))
                        .collect();
                    let spacer_count = vis_items.iter().filter(|n| n.kind == "spacer").count();
                    let justify = node
                        .raw_prop_clean("justify")
                        .unwrap_or_default()
                        .to_ascii_lowercase();

                    if spacer_count > 0 {
                        let avail = ui.available_width().max(80.0_f32);
                        let non_spacer_count = vis_items.len().saturating_sub(spacer_count);
                        let est_non_spacer_w: f32 = vis_items
                            .iter()
                            .filter(|n| n.kind != "spacer")
                            .map(|n| Self::estimate_inline_item_width(n))
                            .sum::<f32>()
                            + (non_spacer_count.saturating_sub(1) as f32) * gap;
                        let row_id = ui.next_auto_id().with("row_spacer_measure");
                        let measured_w = ctx
                            .data(|d| d.get_temp::<f32>(row_id))
                            .unwrap_or(est_non_spacer_w);
                        let needed_min = measured_w + (spacer_count as f32 * (2.0_f32 * gap + 8.0_f32));
                        if avail >= needed_min {
                            let spacer_each = ((avail - measured_w - (spacer_count as f32 * 2.0_f32 * gap))
                                / (spacer_count as f32))
                                .max(8.0_f32);
                            ui.allocate_ui_with_layout(
                                Vec2::new(avail, 0.0_f32),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_max_width(avail);
                                    ui.spacing_mut().item_spacing = Vec2::new(gap, 6.0_f32);
                                    let mut acc_w = 0.0_f32;
                                    let mut n_drawn = 0usize;
                                    for item in &vis_items {
                                        if item.kind == "spacer" {
                                            ui.add_space(spacer_each);
                                        } else {
                                            let x0 = ui.cursor().min.x;
                                            this.render_sml_node(ctx, ui, item, time);
                                            let x1 = ui.cursor().min.x;
                                            acc_w += (x1 - x0 - gap).max(0.0_f32);
                                            n_drawn += 1;
                                        }
                                    }
                                    if n_drawn > 0 {
                                        let total_items_w =
                                            acc_w + (n_drawn.saturating_sub(1) as f32) * gap;
                                        if total_items_w > 1.0_f32 && total_items_w <= avail * 1.5_f32 {
                                            ctx.data_mut(|d| d.insert_temp(row_id, total_items_w));
                                            if (total_items_w - measured_w).abs() > 3.0_f32 {
                                                ctx.request_repaint();
                                            }
                                        }
                                    }
                                },
                            );
                        } else {
                            this.render_aligned_inline_group(
                                ctx,
                                ui,
                                &node.children,
                                egui::Align::Min,
                                gap,
                                time,
                            );
                        }
                    } else if matches!(justify.as_str(), "between" | "space-between")
                        && vis_items.len() >= 2
                    {
                        let avail = ui.available_width().max(80.0_f32);
                        let est_sum: f32 = vis_items
                            .iter()
                            .map(|n| Self::estimate_inline_item_width(n))
                            .sum();
                        let n_vis = vis_items.len();
                        let dyn_gap = if n_vis > 1 && avail > est_sum + gap {
                            ((avail - est_sum) / (n_vis.saturating_sub(1) as f32))
                                .clamp(gap, 240.0_f32)
                        } else {
                            gap
                        };
                        this.render_aligned_inline_group(
                            ctx,
                            ui,
                            &node.children,
                            egui::Align::Min,
                            dyn_gap,
                            time,
                        );
                    } else {
                        let align_raw = node
                            .raw_prop_clean("align")
                            .unwrap_or_else(|| "left".into())
                            .to_ascii_lowercase();
                        let row_align = match align_raw.as_str() {
                            "center" => egui::Align::Center,
                            "right" => egui::Align::Max,
                            _ => egui::Align::Min,
                        };
                        this.render_aligned_inline_group(
                            ctx,
                            ui,
                            &node.children,
                            row_align,
                            gap,
                            time,
                        );
                    }
                };

                if let Some(bg_col) = row_bg_opt {
                    egui::Frame::none()
                        .fill(bg_col)
                        .rounding(Rounding::same(4.0_f32))
                        .inner_margin(egui::Margin::symmetric(12.0_f32, 6.0_f32))
                        .show(ui, |ui| {
                            let inner_w = ui.available_width().max(60.0_f32);
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            render_row_body(self, ui);
                        });
                } else {
                    render_row_body(self, ui);
                }
            }

            // --- LISTS (ul, ol, li, dl, dt, dd) ---
            "ul" | "list" | "menu" => {
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                let hide_bullets = node
                    .raw_prop_clean("list_style")
                    .map(|s| s.eq_ignore_ascii_case("none"))
                    .unwrap_or(false);
                let list_avail_w = ui.available_width().max(52.0_f32);
                let item_text_w = (list_avail_w - 22.0_f32).max(40.0_f32);
                ui.vertical(|ui| {
                    ui.set_max_width(list_avail_w);
                    for item in &node.children {
                        if hide_bullets {
                            self.render_paragraph_like(ctx, ui, item, time);
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    self.styled_text("•", &bf, 14.0, self.theme.accent).strong(),
                                );
                                ui.allocate_ui_with_layout(
                                    Vec2::new(item_text_w, 0.0_f32),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(item_text_w);
                                        ui.set_max_width(item_text_w);
                                        self.render_paragraph_like(ctx, ui, item, time);
                                    },
                                );
                            });
                        }
                        ui.add_space(3.0);
                    }
                });
            }
            "ol" => {
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                let start = node.f32_prop("start").unwrap_or(1.0) as i32;
                let reversed = node.bool_prop("reversed", false);
                let count = node.children.len() as i32;
                let list_avail_w = ui.available_width().max(52.0_f32);
                let item_text_w = (list_avail_w - 28.0_f32).max(40.0_f32);
                ui.vertical(|ui| {
                    ui.set_max_width(list_avail_w);
                    for (idx, item) in node.children.iter().enumerate() {
                        let num = if reversed {
                            start + (count - 1 - idx as i32)
                        } else {
                            start + idx as i32
                        };
                        ui.horizontal_top(|ui| {
                            ui.label(
                                self.styled_text(format!("{}.", num), &bf, 13.5, self.theme.accent)
                                    .strong(),
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(item_text_w, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(item_text_w);
                                    ui.set_max_width(item_text_w);
                                    self.render_paragraph_like(ctx, ui, item, time);
                                },
                            );
                        });
                        ui.add_space(3.0);
                    }
                });
            }
            "li" => {
                self.render_paragraph_like(ctx, ui, node, time);
            }
            "dl" => {
                let hf = self.resolve_node_font(node, &self.theme.font_heading);
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                let dl_avail_w = ui.available_width().max(52.0_f32);
                let dd_text_w = (dl_avail_w - 22.0_f32).max(40.0_f32);
                ui.vertical(|ui| {
                    ui.set_max_width(dl_avail_w);
                    for child in &node.children {
                        if child.kind == "dt" {
                            ui.add(
                                egui::Label::new(
                                    self.styled_text(
                                        child.plain_text(),
                                        &hf,
                                        13.5,
                                        self.theme.accent,
                                    )
                                    .strong(),
                                )
                                .wrap_mode(TextWrapMode::Wrap),
                            );
                        } else if child.kind == "dd" {
                            ui.horizontal_top(|ui| {
                                ui.add_space(14.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(dd_text_w, 0.0_f32),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(dd_text_w);
                                        ui.set_max_width(dd_text_w);
                                        ui.add(
                                            egui::Label::new(self.styled_text(
                                                child.plain_text(),
                                                &bf,
                                                13.0,
                                                self.theme.text_primary,
                                            ))
                                            .wrap_mode(TextWrapMode::Wrap),
                                        );
                                    },
                                );
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
            }

            // --- TABLES ---
            "table" => {
                self.render_table(ctx, ui, node, time);
            }

            // --- FORMS & INTERACTIVE CONTROLS ---
            "form" => {
                let action_str = node.raw_prop_clean("action").unwrap_or_default();
                let mut form_fields = Vec::new();
                self.collect_form_fields(node, &mut form_fields);
                let prev_form = self.active_form_spec.replace((action_str, form_fields));

                let align_raw = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| match ui.layout().horizontal_align() {
                        egui::Align::Center => "center".into(),
                        egui::Align::Max => "right".into(),
                        _ => "left".into(),
                    })
                    .to_ascii_lowercase();
                let form_align = match align_raw.as_str() {
                    "center" => egui::Align::Center,
                    "right" => egui::Align::Max,
                    _ => egui::Align::Min,
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(outer_w, 0.0_f32),
                    egui::Layout::top_down(form_align),
                    |ui| {
                        ui.set_width(outer_w);
                        ui.set_max_width(outer_w);
                        self.render_flow_children(ctx, ui, &node.children, form_align, true, time);
                    },
                );

                self.active_form_spec = prev_form;
            }
            "fieldset" => {
                let fs_inner_w = (outer_w - 28.0_f32).max(48.0_f32);
                self.subtle_section_frame().show(ui, |ui| {
                    ui.set_max_width(fs_inner_w);
                    ui.vertical(|ui| {
                        ui.set_width(fs_inner_w);
                        ui.set_max_width(fs_inner_w);
                        for child in &node.children {
                            if child.kind == "legend" {
                                let hf = self.resolve_node_font(child, &self.theme.font_heading);
                                ui.add(
                                    egui::Label::new(
                                        self.styled_text(
                                            child.plain_text().to_uppercase(),
                                            &hf,
                                            11.5,
                                            self.theme.accent,
                                        )
                                        .strong(),
                                    )
                                    .wrap_mode(TextWrapMode::Wrap),
                                );
                                ui.add_space(6.0);
                            } else {
                                self.render_sml_node(ctx, ui, child, time);
                                ui.add_space(5.0);
                            }
                        }
                    });
                });
            }
            "label" | "legend" => {
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                ui.add(
                    egui::Label::new(
                        self.styled_text(node.plain_text(), &bf, 12.5, self.theme.text_muted)
                            .strong(),
                    )
                    .wrap_mode(TextWrapMode::Wrap),
                );
            }
            "input" => {
                self.render_input_control(ctx, ui, node);
            }
            "textarea" => {
                let key = node
                    .raw_prop_clean("name")
                    .or_else(|| node.raw_prop_clean("id"))
                    .unwrap_or_else(|| "textarea_default".into());
                let default_txt = node.plain_text();
                let ta_w = (ui.available_width() - 20.0_f32).clamp(60.0_f32, 520.0_f32);
                let can_back = self.history_pos > 0;
                let can_fwd = self.history_pos + 1 < self.history.len();
                let entry = self.state.entry(key).or_insert(default_txt);
                let resp = ui.add(
                    egui::TextEdit::multiline(entry)
                        .desired_rows(3)
                        .desired_width(ta_w),
                );
                Self::attach_text_context_menu(
                    ctx,
                    &resp,
                    entry,
                    false,
                    can_back,
                    can_fwd,
                    &mut self.pending_page_ctx_action,
                );
            }
            "select" => {
                let key = node
                    .raw_prop_clean("name")
                    .or_else(|| node.raw_prop_clean("id"))
                    .unwrap_or_else(|| "select_default".into());
                let mut options: Vec<(String, String)> = Vec::new();
                for child in &node.children {
                    if child.kind == "option" {
                        let label = child.plain_text();
                        let val = child
                            .raw_prop_clean("value")
                            .unwrap_or_else(|| label.clone());
                        options.push((val, label));
                    } else if child.kind == "optgroup" {
                        for opt in &child.children {
                            if opt.kind == "option" {
                                let label = opt.plain_text();
                                let val = opt
                                    .raw_prop_clean("value")
                                    .unwrap_or_else(|| label.clone());
                                options.push((val, label));
                            }
                        }
                    }
                }
                let first_val = options.first().map(|(v, _)| v.clone()).unwrap_or_default();
                let current_val = self.state.entry(key.clone()).or_insert(first_val).clone();
                let current_label = options
                    .iter()
                    .find(|(v, _)| *v == current_val)
                    .map(|(_, l)| l.as_str())
                    .unwrap_or(&current_val);

                let mut selected = current_val.clone();
                let combo_w = (ui.available_width() - 28.0_f32).clamp(64.0_f32, 380.0_f32);
                egui::ComboBox::from_id_salt(format!("sml_select_{}", key))
                    .width(combo_w)
                    .truncate()
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for (val, label) in &options {
                            ui.selectable_value(&mut selected, val.clone(), label);
                        }
                    });
                if selected != current_val {
                    self.state.insert(key, selected);
                }
            }
            "datalist" => {
                let target_key = node.raw_prop_clean("id").unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    for opt in &node.children {
                        let val = opt
                            .raw_prop_clean("value")
                            .unwrap_or_else(|| opt.plain_text());
                        if ui.small_button(&val).clicked() && !target_key.is_empty() {
                            self.state.insert(target_key.clone(), val);
                        }
                    }
                });
            }
            "output" => {
                let key = node
                    .raw_prop_clean("name")
                    .or_else(|| node.raw_prop_clean("for"))
                    .unwrap_or_default();
                let val = self
                    .state
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| node.plain_text());
                let label = node.raw_prop_clean("label").unwrap_or(key);
                let out_avail = ui.available_width().max(60.0_f32);
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(out_avail);
                    ui.label(self.styled_text(
                        format!("{}:", label),
                        &self.theme.font_body,
                        12.5,
                        self.theme.text_muted,
                    ));
                    ui.add(
                        egui::Label::new(
                            self.styled_text(val, &self.theme.font_mono, 13.0, self.theme.accent)
                                .strong(),
                        )
                        .wrap_mode(TextWrapMode::Wrap),
                    );
                });
            }

            "button" => {
                let title = node.title.clone().unwrap_or_else(|| {
                    let p = node.plain_text();
                    if p.is_empty() {
                        "Button".into()
                    } else {
                        p
                    }
                });
                let font = self.resolve_node_font(node, &self.theme.font_body);
                let is_state_active = self.node_matches_active_state(node)
                    || node.bool_prop("active", false)
                    || node.bool_prop("selected", false);
                let (default_fill, default_stroke_col, default_fg) = if is_state_active {
                    (
                        Color32::from_rgba_unmultiplied(
                            self.theme.accent.r(),
                            self.theme.accent.g(),
                            self.theme.accent.b(),
                            46,
                        ),
                        self.theme.accent,
                        self.theme.accent,
                    )
                } else if self.theme.is_dark {
                    (
                        Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                        self.theme.border,
                        self.theme.text_primary,
                    )
                } else {
                    (
                        Color32::from_rgb(248, 249, 250),
                        Color32::from_rgb(218, 220, 224),
                        Color32::from_rgb(60, 64, 67),
                    )
                };
                let is_state_active = self.node_matches_active_state(node)
                    || node.bool_prop("active", false)
                    || node.bool_prop("selected", false);
                let mut btn_fill = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, default_fill))
                    .unwrap_or(default_fill);
                if is_state_active {
                    if let Some(act_bg) = node
                        .attr_or_prop("active_background")
                        .or_else(|| node.attr_or_prop("selected_background"))
                    {
                        btn_fill = parse_sml_color(act_bg, btn_fill);
                    }
                }
                let mut btn_fg = if let Some(c) = node.attr_or_prop("color") {
                    parse_sml_color(c, default_fg)
                } else {
                    Self::ensure_readable_fg(default_fg, btn_fill)
                };
                if is_state_active {
                    if let Some(act_fg) = node
                        .attr_or_prop("active_color")
                        .or_else(|| node.attr_or_prop("selected_color"))
                    {
                        btn_fg = parse_sml_color(act_fg, btn_fg);
                    }
                }
                let border_w = node.f32_prop("border_width").unwrap_or_else(|| {
                    if is_state_active {
                        1.5_f32
                    } else if node.attr_or_prop("background").is_some()
                        && node.attr_or_prop("border_color").is_none()
                    {
                        0.0_f32
                    } else {
                        1.0_f32
                    }
                });
                let border_col = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, default_stroke_col))
                    .unwrap_or(default_stroke_col);
                let radius = node.f32_prop("radius").unwrap_or(6.0_f32).clamp(0.0_f32, 32.0_f32);
                let btn_size = node.f32_prop("size").unwrap_or(13.0_f32);
                let max_btn_w = ui.available_width().max(32.0_f32);
                let btn_w = node
                    .f32_prop("width")
                    .or_else(|| node.f32_prop("max_width"))
                    .unwrap_or(0.0_f32)
                    .clamp(0.0_f32, max_btn_w);
                let btn_h = node
                    .f32_prop("height")
                    .or_else(|| node.f32_prop("min_height"))
                    .unwrap_or(32.0_f32)
                    .clamp(16.0_f32, 200.0_f32);
                let resp = self.render_rollover_button(
                    ctx,
                    ui,
                    Some(node),
                    &title,
                    &font,
                    btn_size,
                    is_state_active,
                    btn_fill,
                    btn_fg,
                    border_w,
                    border_col,
                    radius,
                    Vec2::new(btn_w, btn_h),
                );

                if let Some(btn_href) = node
                    .raw_prop_clean("href")
                    .or_else(|| node.raw_prop_clean("target"))
                    .filter(|s| !s.trim().is_empty())
                {
                    resp.context_menu(|ui| {
                        if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() {
                            self.pending_ctx_actions
                                .push(DeferredUiAction::OpenLinkInNewTab(btn_href.clone()));
                            ui.close_menu();
                        }
                        if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() {
                            self.pending_ctx_actions
                                .push(DeferredUiAction::Navigate(btn_href.clone()));
                            ui.close_menu();
                        }
                        if ui.button(format!("📋 {}", i18n::tr("Copy Link Address"))).clicked() {
                            write_os_clipboard(ctx, &btn_href);
                            ui.close_menu();
                        }
                    });
                }

                if resp.clicked() {
                    let has_explicit_handler = node.raw_prop_clean("action").is_some()
                        || node.raw_prop_clean("set").is_some()
                        || node.raw_prop_clean("href").is_some()
                        || node.raw_prop_clean("target").is_some();
                    let btn_type = node
                        .raw_prop_clean("type")
                        .unwrap_or_else(|| "submit".into())
                        .to_ascii_lowercase();
                    if !has_explicit_handler && btn_type == "submit" && self.active_form_spec.is_some()
                    {
                        let submit_kv = node.raw_prop_clean("name").map(|n| (n, title.clone()));
                        let _ = self.submit_active_form(submit_kv);
                    } else {
                        self.trigger_button_action(node);
                    }
                }
            }

            // --- EMAIL BUTTON / CONTACT COMPOSER (`email` | `mailto`) ---
            "email" | "mailto" => {
                let to_addr = node
                    .raw_prop_clean("to")
                    .or_else(|| node.clean_prop("href"))
                    .unwrap_or_else(|| "studio@example.com".into())
                    .trim_start_matches("mailto:")
                    .to_string();
                let default_subj = node
                    .raw_prop_clean("subject")
                    .unwrap_or_else(|| "Hello from SpaceBrowser".into());
                let default_body = node.raw_prop_clean("body").unwrap_or_else(|| {
                    let p = node.plain_text();
                    if p.is_empty() {
                        String::new()
                    } else {
                        p
                    }
                });
                let variant = node
                    .raw_prop_clean("variant")
                    .unwrap_or_else(|| "button".into())
                    .to_ascii_lowercase();
                let font = self.resolve_node_font(node, &self.theme.font_body);
                let sz = node.f32_prop("size").unwrap_or(13.5_f32);

                if variant == "form" || variant == "composer" {
                    let state_prefix = format!(
                        "email_{}",
                        node.raw_prop_clean("id").unwrap_or_else(|| to_addr.clone())
                    );
                    let subj_key = format!("{}_subj", state_prefix);
                    let msg_key = format!("{}_msg", state_prefix);
                    self.state
                        .entry(subj_key.clone())
                        .or_insert_with(|| default_subj.clone());
                    self.state
                        .entry(msg_key.clone())
                        .or_insert_with(|| default_body.clone());

                    let card_title = node
                        .title
                        .clone()
                        .unwrap_or_else(|| format!("✉ Email {}", to_addr));
                    self.card_frame().show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                self.styled_node_text(
                                    node,
                                    &card_title,
                                    &self.theme.font_heading,
                                    (sz * 1.12_f32).max(15.0_f32),
                                    self.theme.accent,
                                )
                                .strong(),
                            );
                            ui.label(self.styled_text(
                                format!("To: {}", to_addr),
                                &font,
                                12.0_f32,
                                self.theme.text_muted,
                            ));
                            ui.add_space(6.0_f32);
                            ui.horizontal(|ui| {
                                ui.label(self.styled_text(
                                    "Subject:",
                                    &font,
                                    12.5_f32,
                                    self.theme.text_primary,
                                ));
                                if let Some(s_val) = self.state.get_mut(&subj_key) {
                                    ui.add(
                                        egui::TextEdit::singleline(s_val)
                                            .desired_width((ui.available_width() - 12.0).max(120.0)),
                                    );
                                }
                            });
                            ui.add_space(4.0_f32);
                            if let Some(m_val) = self.state.get_mut(&msg_key) {
                                ui.add(
                                    egui::TextEdit::multiline(m_val)
                                        .hint_text("Write your message…")
                                        .desired_rows(3)
                                        .desired_width(ui.available_width()),
                                );
                            }
                            ui.add_space(6.0_f32);
                            let send_fill = node
                                .attr_or_prop("background")
                                .map(|b| parse_sml_color(b, self.theme.accent))
                                .unwrap_or(self.theme.accent);
                            let send_fg = node
                                .attr_or_prop("color")
                                .map(|c| parse_sml_color(c, Color32::from_rgb(15, 18, 24)))
                                .unwrap_or_else(|| {
                                    if self.theme.is_dark {
                                        Color32::from_rgb(15, 18, 24)
                                    } else {
                                        Color32::WHITE
                                    }
                                });
                            if self
                                .render_rollover_button(
                                    ctx,
                                    ui,
                                    Some(node),
                                    "✉ Send Email",
                                    &font,
                                    sz,
                                    true,
                                    send_fill,
                                    send_fg,
                                    0.0_f32,
                                    Color32::TRANSPARENT,
                                    6.0_f32,
                                    Vec2::new(120.0_f32, 32.0_f32),
                                )
                                .clicked()
                            {
                                let cur_subj = self.state.get(&subj_key).cloned().unwrap_or_default();
                                let cur_msg = self.state.get(&msg_key).cloned().unwrap_or_default();
                                let mut mail_url = format!("mailto:{}?", to_addr);
                                let enc_s = cur_subj.replace(' ', "%20");
                                let enc_b = cur_msg.replace('\n', "%0A").replace(' ', "%20");
                                mail_url.push_str(&format!("subject={}&body={}", enc_s, enc_b));
                                self.navigate_to(&mail_url);
                            }
                        });
                    });
                } else {
                    let btn_label = node
                        .title
                        .clone()
                        .unwrap_or_else(|| format!("✉ Email {}", to_addr));
                    let btn_fill = node
                        .attr_or_prop("background")
                        .map(|b| parse_sml_color(b, self.theme.accent))
                        .unwrap_or(self.theme.accent);
                    let btn_fg = node
                        .attr_or_prop("color")
                        .map(|c| parse_sml_color(c, Color32::from_rgb(15, 18, 24)))
                        .unwrap_or_else(|| {
                            if self.theme.is_dark {
                                Color32::from_rgb(15, 18, 24)
                            } else {
                                Color32::WHITE
                            }
                        });
                    let radius = node.f32_prop("radius").unwrap_or(6.0_f32).clamp(0.0_f32, 32.0_f32);
                    let resp = self.render_rollover_button(
                        ctx,
                        ui,
                        Some(node),
                        btn_label,
                        &font,
                        sz,
                        true,
                        btn_fill,
                        btn_fg,
                        0.0_f32,
                        Color32::TRANSPARENT,
                        radius,
                        Vec2::new(110.0_f32, 32.0_f32),
                    );
                    if resp.clicked() {
                        let enc_s = default_subj.replace(' ', "%20");
                        let mail_url = if default_subj.is_empty() {
                            format!("mailto:{}", to_addr)
                        } else {
                            format!("mailto:{}?subject={}", to_addr, enc_s)
                        };
                        self.navigate_to(&mail_url);
                    }
                    resp.on_hover_text(format!("mailto:{}", to_addr));
                }
            }

            // --- LIVE SQL DATABASE TABLE (`sql_table` | `datatable` | `sql`) ---
            "sql_table" | "datatable" | "sql" => {
                let driver_str = node
                    .raw_prop_clean("driver")
                    .unwrap_or_else(|| "sqlite".into());
                let db_target = node
                    .raw_prop_clean("database")
                    .or_else(|| node.raw_prop_clean("db"))
                    .or_else(|| node.clean_prop("src"))
                    .unwrap_or_else(|| {
                        std::env::temp_dir()
                            .join("space_studio_demo.sqlite")
                            .display()
                            .to_string()
                    });
                let sql_query = node
                    .raw_prop_clean("query")
                    .unwrap_or_else(|| {
                        let p = node.plain_text();
                        if p.trim().is_empty() {
                            "SELECT id, name, category, price, stock FROM studio_catalog ORDER BY id LIMIT 25;"
                                .into()
                        } else {
                            p
                        }
                    });
                let title_lbl = node
                    .title
                    .clone()
                    .unwrap_or_else(|| "🗄 SQL Database Table".into());
                let cache_key = format!("{}|{}|{}", driver_str, db_target, sql_query);

                if !self.sql_table_cache.contains_key(&cache_key) {
                    let drv = SqlDriver::from_str(&driver_str);
                    if drv == SqlDriver::Sqlite && db_target.contains("space_studio_demo.sqlite") {
                        let p = PathBuf::from(&db_target);
                        if !p.exists() {
                            let _ = create_or_seed_demo_sqlite(&p);
                        }
                    }
                    let cfg = SqlConnectionConfig {
                        driver: drv,
                        connection_target: db_target.clone(),
                        auth_token_or_user: node.raw_prop_clean("user").unwrap_or_default(),
                        password: String::new(),
                    };
                    let res = execute_sql_query(&cfg, &sql_query, Some(&self.current_base_dir));
                    self.sql_table_cache.insert(cache_key.clone(), res);
                }

                let cached = self.sql_table_cache.get(&cache_key).cloned();
                let bf = self.theme.font_body.clone();
                let mut should_refresh = false;
                let mut open_in_studio = false;
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        let btn_reserve = 178.0_f32;
                        let single_line_needed =
                            (title_lbl.chars().count() as f32 * 8.2_f32 + btn_reserve).max(460.0_f32);
                        if inner_w >= single_line_needed {
                            let title_col_w = (inner_w - btn_reserve).max(120.0_f32);
                            ui.horizontal_top(|ui| {
                                ui.set_width(inner_w);
                                ui.set_max_width(inner_w);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(title_col_w, 0.0_f32),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(title_col_w);
                                        ui.set_max_width(title_col_w);
                                        ui.add(
                                            egui::Label::new(
                                                self.styled_node_text(
                                                    node,
                                                    &title_lbl,
                                                    &self.theme.font_heading,
                                                    15.0_f32,
                                                    self.theme.accent,
                                                )
                                                .strong(),
                                            )
                                            .wrap_mode(TextWrapMode::Wrap),
                                        );
                                    },
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                    if self
                                        .render_rollover_button(
                                            ctx,
                                            ui,
                                            None,
                                            "🗄 Edit SQL",
                                            &bf,
                                            11.5_f32,
                                            false,
                                            self.theme.surface,
                                            self.theme.text_primary,
                                            1.0_f32,
                                            self.theme.border,
                                            5.0_f32,
                                            Vec2::new(0.0_f32, 24.0_f32),
                                        )
                                        .clicked()
                                    {
                                        open_in_studio = true;
                                    }
                                    if self
                                        .render_rollover_button(
                                            ctx,
                                            ui,
                                            None,
                                            "⟳ Refresh",
                                            &bf,
                                            11.5_f32,
                                            false,
                                            self.theme.surface,
                                            self.theme.text_primary,
                                            1.0_f32,
                                            self.theme.border,
                                            5.0_f32,
                                            Vec2::new(0.0_f32, 24.0_f32),
                                        )
                                        .clicked()
                                    {
                                        should_refresh = true;
                                    }
                                });
                            });
                        } else {
                            ui.add(
                                egui::Label::new(
                                    self.styled_node_text(
                                        node,
                                        &title_lbl,
                                        &self.theme.font_heading,
                                        15.0_f32,
                                        self.theme.accent,
                                    )
                                    .strong(),
                                )
                                .wrap_mode(TextWrapMode::Wrap),
                            );
                            ui.add_space(4.0_f32);
                            ui.horizontal_wrapped(|ui| {
                                if self
                                    .render_rollover_button(
                                        ctx,
                                        ui,
                                        None,
                                        "⟳ Refresh",
                                        &bf,
                                        11.5_f32,
                                        false,
                                        self.theme.surface,
                                        self.theme.text_primary,
                                        1.0_f32,
                                        self.theme.border,
                                        5.0_f32,
                                        Vec2::new(0.0_f32, 24.0_f32),
                                    )
                                    .clicked()
                                {
                                    should_refresh = true;
                                }
                                if self
                                    .render_rollover_button(
                                        ctx,
                                        ui,
                                        None,
                                        "🗄 Edit SQL",
                                        &bf,
                                        11.5_f32,
                                        false,
                                        self.theme.surface,
                                        self.theme.text_primary,
                                        1.0_f32,
                                        self.theme.border,
                                        5.0_f32,
                                        Vec2::new(0.0_f32, 24.0_f32),
                                    )
                                    .clicked()
                                {
                                    open_in_studio = true;
                                }
                            });
                        }
                        ui.add_space(6.0_f32);
                        match cached {
                            Some(Ok(res)) => {
                                egui::ScrollArea::horizontal()
                                    .id_salt(format!("sql_tbl_scroll_{}", cache_key))
                                    .max_width(inner_w)
                                    .show(ui, |ui| {
                                        ui.set_width(inner_w);
                                        ui.set_max_width(inner_w);
                                        render_sql_result_grid(ui, &res, self.theme.is_dark);
                                    });
                            }
                            Some(Err(err)) => {
                                ui.colored_label(
                                    Color32::from_rgb(248, 113, 113),
                                    format!("SQL Error: {}", err),
                                );
                            }
                            None => {}
                        }
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
                if should_refresh {
                    self.sql_table_cache.remove(&cache_key);
                }
                if open_in_studio {
                    self.sql_studio.config.driver = SqlDriver::from_str(&driver_str);
                    self.sql_studio.config.connection_target = db_target;
                    self.sql_studio.query_input = sql_query;
                    self.sql_studio.table_title = title_lbl;
                    self.sql_studio.open = true;
                }
            }

            // --- CSS BADGE / PILL (`badge` | `tag`) ---
            "badge" | "tag" => {
                let txt = node.title.clone().unwrap_or_else(|| node.plain_text());
                let bg = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, self.theme.accent))
                    .unwrap_or(self.theme.accent);
                let fg = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, Color32::from_rgb(15, 18, 24)))
                    .unwrap_or(Color32::from_rgb(15, 18, 24));
                let radius = node.f32_prop("radius").unwrap_or(999.0_f32).min(32.0_f32);
                let font = self.resolve_node_font(node, &self.theme.font_body);
                let sz = node.f32_prop("size").unwrap_or(11.5_f32);
                egui::Frame::none()
                    .fill(bg)
                    .rounding(Rounding::same(radius))
                    .inner_margin(egui::Margin::symmetric(8.0_f32, 3.0_f32))
                    .show(ui, |ui| {
                        ui.label(self.styled_node_text(node, txt, &font, sz, fg).strong());
                    });
            }

            // --- PROGRESS, METER, DETAILS, DIALOG ---
            "progress" => {
                let val = node.f32_prop("value").unwrap_or(50.0);
                let max = node.f32_prop("max").unwrap_or(100.0).max(0.001);
                let ratio = (val / max).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(ratio)
                        .show_percentage()
                        .fill(self.theme.accent),
                );
            }
            "meter" => {
                let min = node.f32_prop("min").unwrap_or(0.0);
                let max = node.f32_prop("max").unwrap_or(1.0).max(min + 0.001);
                let val = node.f32_prop("value").unwrap_or(min);
                let low = node.f32_prop("low").unwrap_or(min + (max - min) * 0.25);
                let high = node.f32_prop("high").unwrap_or(min + (max - min) * 0.75);
                let ratio = ((val - min) / (max - min)).clamp(0.0, 1.0);
                let fill = if val < low {
                    Color32::from_rgb(239, 68, 68)
                } else if val > high {
                    Color32::from_rgb(34, 197, 94)
                } else {
                    Color32::from_rgb(245, 158, 11)
                };
                ui.add(
                    egui::ProgressBar::new(ratio)
                        .text(format!("{:.2} / {:.2}", val, max))
                        .fill(fill),
                );
            }
            "details" | "accordion" => {
                let summary_text = node
                    .children
                    .iter()
                    .find(|c| c.kind == "summary")
                    .map(|c| c.plain_text())
                    .or_else(|| node.title.clone())
                    .unwrap_or_else(|| "Details".into());
                let default_open = node.bool_prop("open", false);
                let det_id = ui.make_persistent_id(("sml_details_open", &summary_text));
                let mut is_open = ctx
                    .data(|d| d.get_temp::<bool>(det_id))
                    .unwrap_or(default_open);
                let det_w = ui.available_width().max(48.0_f32);
                ui.allocate_ui_with_layout(
                    Vec2::new(det_w, 0.0_f32),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(det_w);
                        ui.set_max_width(det_w);
                        let arrow = if is_open { "▾" } else { "▸" };
                        let header_lbl = format!("{} {}", arrow, summary_text);
                        let resp = ui.add(
                            egui::Label::new(
                                self.styled_text(
                                    &header_lbl,
                                    &self.theme.font_heading,
                                    13.5_f32,
                                    self.theme.accent,
                                )
                                .strong(),
                            )
                            .wrap_mode(TextWrapMode::Wrap)
                            .sense(Sense::click()),
                        );
                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            is_open = !is_open;
                            ctx.data_mut(|d| d.insert_temp(det_id, is_open));
                            ctx.request_repaint();
                        }
                        if is_open {
                            ui.add_space(4.0_f32);
                            let body_w = (det_w - 14.0_f32).max(36.0_f32);
                            ui.horizontal_top(|ui| {
                                ui.add_space(10.0_f32);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(body_w, 0.0_f32),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(body_w);
                                        ui.set_max_width(body_w);
                                        for child in &node.children {
                                            if child.kind != "summary" {
                                                self.render_sml_node(ctx, ui, child, time);
                                            }
                                        }
                                        for txt in &node.body_text {
                                            ui.add(
                                                egui::Label::new(self.styled_text(
                                                    txt,
                                                    &self.theme.font_body,
                                                    13.0_f32,
                                                    self.theme.text_primary,
                                                ))
                                                .wrap_mode(TextWrapMode::Wrap),
                                            );
                                        }
                                    },
                                );
                            });
                        }
                    },
                );
            }
            "dialog" | "modal" => {
                let is_open = if let Some(cond) = node.attr_or_prop("open_if") {
                    self.eval_condition(cond)
                } else {
                    node.bool_prop("open", false)
                };
                if is_open {
                    let modal_title = node.title.as_deref().unwrap_or("Dialog");
                    let modal_frame = egui::Frame::window(&ctx.style())
                        .fill(if self.theme.is_dark {
                            Color32::from_rgb(18, 22, 32)
                        } else {
                            self.theme.surface
                        })
                        .stroke(Stroke::new(1.5_f32, self.theme.accent))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::same(18.0));
                    egui::Window::new(modal_title)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(540.0)
                        .frame(modal_frame)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            if ui.is_sizing_pass() {
                                ctx.request_repaint();
                            }
                            ui.set_max_width(540.0);
                            for txt in &node.body_text {
                                ui.label(self.styled_text(
                                    txt,
                                    &self.theme.font_body,
                                    13.5,
                                    self.theme.text_primary,
                                ));
                            }
                            for child in &node.children {
                                self.render_sml_node(ctx, ui, child, time);
                                ui.add_space(6.0);
                            }
                        });
                }
            }

            // --- PICTORIAL WEB DESIGN ELEMENTS (CSS ZEN GARDEN STYLE) ---
            "gif" => {
                self.render_image_widget(ctx, ui, node, None);
            }
            "sticker" => {
                // Frameless transparent PNG / GIF floating graphic with zero card background
                let raw_src = node.clean_prop("src").unwrap_or_default();
                let full_res = node.bool_prop("full_resolution", false);
                let now_t = ctx.input(|i| i.time);
                let loaded_tex = self
                    .request_or_get_animated_gif_frame(ctx, &raw_src, now_t)
                    .or_else(|| self.request_or_get_texture_with_mode(ctx, &raw_src, full_res));
                let in_horiz_row = ui.layout().is_horizontal();
                let max_row_w = ui.max_rect().width().max(32.0_f32);
                let avail_w = if in_horiz_row && ui.layout().main_wrap() {
                    max_row_w
                } else {
                    ui.available_width().max(32.0_f32)
                };
                let req_w = node
                    .f32_prop("width")
                    .map(|w| (w * self.zoom).clamp(20.0_f32, avail_w));
                let req_h = node
                    .f32_prop("height")
                    .map(|h| (h * self.zoom).clamp(20.0_f32, 720.0_f32));
                let offset_x = node.f32_prop("offset_x").unwrap_or(0.0_f32);
                let offset_y = node.f32_prop("offset_y").unwrap_or(0.0_f32);
                let is_centered = !in_horiz_row
                    && (ui.layout().horizontal_align() == egui::Align::Center
                        || node
                            .raw_prop_clean("align")
                            .map(|a| a.eq_ignore_ascii_case("center"))
                            .unwrap_or(false)
                        || node.bool_prop("lock_middle", false));
                if !in_horiz_row && offset_y > 0.5_f32 {
                    ui.add_space(offset_y);
                }
                if let Some(tex) = loaded_tex {
                    let ts = tex.size_vec2();
                    let aspect = if ts.y > 0.0_f32 { ts.x / ts.y } else { 1.0_f32 };
                    let w = req_w.unwrap_or_else(|| (ts.x * self.zoom).clamp(24.0_f32, avail_w));
                    let h = req_h.unwrap_or_else(|| (w / aspect).clamp(24.0_f32, 720.0_f32));
                    let href_opt = node
                        .clean_prop("href")
                        .or_else(|| node.clean_prop("target"))
                        .filter(|s| !s.trim().is_empty());
                    let is_clickable = href_opt.is_some()
                        || node.raw_prop_clean("set").is_some()
                        || node.raw_prop_clean("action").is_some();
                    let sense = if is_clickable {
                        Sense::click()
                    } else {
                        Sense::hover()
                    };
                    if in_horiz_row {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                            Color32::WHITE,
                        );
                        if resp.hovered() && is_clickable {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.trigger_button_action(node);
                        }
                    } else {
                        let left_pad = if is_centered && avail_w > w {
                            (((avail_w - w) * 0.5_f32) + offset_x)
                                .clamp(0.0_f32, (avail_w - w).max(0.0_f32))
                        } else {
                            offset_x.clamp(0.0_f32, (avail_w - w).max(0.0_f32))
                        };
                        ui.horizontal(|ui| {
                            if left_pad > 0.5_f32 {
                                ui.add_space(left_pad);
                            }
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                                Color32::WHITE,
                            );
                            if resp.hovered() && is_clickable {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                self.trigger_button_action(node);
                            }
                        });
                    }
                }
            }
            "banner" => {
                let slides = crate::parser::collect_banner_slides(node);
                let slide_count = slides.len();
                let interval_secs = crate::parser::parse_banner_slide_interval_secs(node);
                let overlay_src = node.clean_prop("overlay_src").unwrap_or_default();
                let full_res = node.bool_prop("full_resolution", false);
                let radius = node.f32_prop("radius").unwrap_or(14.0_f32).clamp(0.0_f32, 48.0_f32);
                let dim = node.f32_prop("dim").unwrap_or(0.0_f32).clamp(0.0_f32, 0.90_f32);
                let explicit_h = node
                    .explicit_px_prop("height")
                    .or_else(|| node.f32_prop("height"))
                    .or_else(|| node.explicit_px_prop("min_height"))
                    .map(|h| (h * self.zoom).clamp(24.0_f32, 820.0_f32));
                let lock_middle = node.bool_prop("lock_middle", false)
                    || node
                        .raw_prop_clean("position")
                        .map(|p| matches!(p.to_ascii_lowercase().as_str(), "center" | "middle" | "hold_middle"))
                        .unwrap_or(false);
                let offset_y = node.f32_prop("offset_y").unwrap_or(0.0_f32);
                if offset_y > 0.5_f32 {
                    ui.add_space(offset_y);
                }
                let is_pct_prop = |k: &str| {
                    node.attr_or_prop(k)
                        .map(|v| v.trim().trim_matches('"').trim_matches('\'').ends_with('%'))
                        .unwrap_or(false)
                };
                let resolved_mw = node.resolve_dim_px("max_width", outer_w).map(|mw| {
                    if is_pct_prop("max_width") { mw } else { mw * self.zoom }
                });
                let resolved_w = node.resolve_dim_px("width", outer_w).map(|w| {
                    if is_pct_prop("width") { w } else { w * self.zoom }
                });
                let span_ratio_w = if node.attr_or_prop("offset_x").is_some()
                    && !lock_middle
                    && node.span() < 12
                {
                    Some(((node.span() as f32 / 12.0_f32) * outer_w).clamp(120.0_f32, outer_w))
                } else {
                    None
                };
                let banner_outer_w = if let Some(mw) = resolved_mw {
                    outer_w.min(mw).max(120.0_f32)
                } else if let Some(ew) = resolved_w {
                    ew.clamp(120.0_f32, outer_w)
                } else if let Some(sw) = span_ratio_w {
                    sw
                } else {
                    outer_w.max(120.0_f32)
                };
                let offset_x = node.resolve_dim_px("offset_x", outer_w).unwrap_or(0.0_f32);
                let side_pad = if lock_middle && outer_w > banner_outer_w {
                    (((outer_w - banner_outer_w) * 0.5_f32) + offset_x)
                        .clamp(0.0_f32, (outer_w - banner_outer_w).max(0.0_f32))
                } else if offset_x > 0.5_f32 {
                    offset_x.clamp(0.0_f32, (outer_w - banner_outer_w).max(0.0_f32))
                } else {
                    0.0_f32
                };

                let now_t = ctx.input(|i| i.time).max(0.0);
                let banner_state_id = ui.make_persistent_id((
                    "space_banner_slideshow",
                    node.title.as_deref().unwrap_or(""),
                    slides.first().map(|s| s.as_str()).unwrap_or(""),
                    slide_count,
                ));
                let manual_offset: isize = ctx
                    .data(|d| d.get_temp::<isize>(banner_state_id))
                    .unwrap_or(0);
                let auto_step = if slide_count > 1 && interval_secs > 0.0 {
                    (now_t / interval_secs).floor() as isize
                } else {
                    0
                };
                let active_slide_idx = if slide_count > 0 {
                    ((auto_step + manual_offset).rem_euclid(slide_count as isize)) as usize
                } else {
                    0
                };
                let prev_slide_idx = if slide_count > 1 {
                    ((active_slide_idx as isize - 1).rem_euclid(slide_count as isize)) as usize
                } else {
                    active_slide_idx
                };
                let raw_src = slides
                    .get(active_slide_idx)
                    .cloned()
                    .unwrap_or_default();
                let prev_src = slides
                    .get(prev_slide_idx)
                    .cloned()
                    .unwrap_or_default();

                // Pre-warm all slide textures so transitions are seamless
                if slide_count > 1 {
                    for s_url in &slides {
                        let _ = self.request_or_get_texture_with_mode(ctx, s_url, full_res);
                    }
                    let rem_in_slide = interval_secs - (now_t % interval_secs);
                    let fade_dur = (interval_secs * 0.18).clamp(0.25, 0.75);
                    let elapsed_in_slide = now_t % interval_secs;
                    if elapsed_in_slide < fade_dur {
                        ctx.request_repaint_after(Duration::from_millis(28));
                    } else {
                        let wait_ms = ((rem_in_slide * 1000.0) as u64).clamp(40, 2000);
                        ctx.request_repaint_after(Duration::from_millis(wait_ms));
                    }
                }

                let bg_tex = if !raw_src.is_empty() {
                    self.request_or_get_animated_gif_frame(ctx, &raw_src, now_t)
                        .or_else(|| self.request_or_get_texture_with_mode(ctx, &raw_src, full_res))
                } else {
                    None
                };
                let prev_bg_tex = if slide_count > 1 && prev_slide_idx != active_slide_idx && !prev_src.is_empty() {
                    self.request_or_get_texture_with_mode(ctx, &prev_src, full_res)
                } else {
                    None
                };
                let ov_tex = if !overlay_src.is_empty() {
                    self.request_or_get_animated_gif_frame(ctx, &overlay_src, now_t)
                        .or_else(|| self.request_or_get_texture_with_mode(ctx, &overlay_src, full_res))
                } else {
                    None
                };

                // Honor explicit `height: <px>` when set; otherwise scale proportionally to the image's aspect ratio
                let min_h = if let Some(eh) = explicit_h {
                    eh
                } else if let Some(ref tex) = bg_tex {
                    let ts = tex.size_vec2();
                    let tex_aspect = if ts.y > 0.0_f32 { ts.x / ts.y } else { 1.8_f32 };
                    (banner_outer_w / tex_aspect.max(0.25_f32)).clamp(32.0_f32, 760.0_f32)
                } else {
                    (240.0_f32 * self.zoom).clamp(48.0_f32, 820.0_f32)
                };
                let non_slide_children: Vec<SmlNode> = node
                    .children
                    .iter()
                    .filter(|c| c.kind != "slide")
                    .cloned()
                    .collect();
                let has_banner_text = node
                    .title
                    .as_deref()
                    .map(|t| !t.trim().is_empty())
                    .unwrap_or(false)
                    || node
                        .raw_prop_clean("subtitle")
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false)
                    || !node.body_text.is_empty()
                    || !non_slide_children.is_empty();

                let text_col = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, Color32::WHITE))
                    .unwrap_or(Color32::WHITE);
                let hf = self.resolve_node_font(node, &self.theme.font_heading);
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                let align_str = node
                    .raw_prop_clean("align")
                    .unwrap_or_else(|| "left".into())
                    .to_ascii_lowercase();
                let inner_align = match align_str.as_str() {
                    "center" | "centre" => egui::Align::Center,
                    "right" | "end" => egui::Align::Max,
                    _ => egui::Align::Min,
                };

                ui.horizontal_top(|ui| {
                    if side_pad > 0.5_f32 {
                        ui.add_space(side_pad);
                    }
                    let prev_bg_shape_idx = ui.painter().add(egui::Shape::Noop);
                    let bg_shape_idx = ui.painter().add(egui::Shape::Noop);
                    let ov_shape_idx = ui.painter().add(egui::Shape::Noop);
                    let dim_shape_idx = ui.painter().add(egui::Shape::Noop);
                    let pad_x = if has_banner_text {
                        node.f32_prop("padding").unwrap_or(24.0_f32).clamp(10.0_f32, 64.0_f32)
                    } else {
                        0.0_f32
                    };
                    let pad_y = if has_banner_text {
                        (pad_x * 0.75_f32).clamp(10.0_f32, 48.0_f32)
                    } else {
                        0.0_f32
                    };
                    let inner_b_w = (banner_outer_w - pad_x * 2.0_f32 - 2.0_f32).max(80.0_f32);

                    let banner_border_col = node
                        .attr_or_prop("border_color")
                        .map(|c| parse_sml_color(c, self.theme.border))
                        .unwrap_or(self.theme.border);
                    let banner_border_w =
                        node.f32_prop("border_width").unwrap_or(1.0_f32).clamp(0.0_f32, 24.0_f32);
                    let banner_stroke = if banner_border_col.a() == 0 || banner_border_w <= 0.01_f32
                    {
                        Stroke::NONE
                    } else {
                        Stroke::new(banner_border_w, banner_border_col)
                    };
                    let is_banner_full_bleed = node.bool_prop("full_width", false)
                        || node.bool_prop("flush", false)
                        || node.bool_prop("edge_to_edge", false)
                        || node.f32_prop("margin_x").map(|m| m <= 0.1_f32).unwrap_or(false);
                    let eff_radius = if is_banner_full_bleed { 0.0_f32 } else { radius };
                    let frame_resp = egui::Frame::none()
                        .fill(Color32::TRANSPARENT)
                        .rounding(Rounding::same(eff_radius))
                        .stroke(if is_banner_full_bleed {
                            Stroke::NONE
                        } else {
                            banner_stroke
                        })
                        .inner_margin(egui::Margin::symmetric(pad_x, pad_y))
                        .show(ui, |ui| {
                            ui.set_width(inner_b_w);
                            ui.set_max_width(inner_b_w);
                            ui.set_min_height((min_h - pad_y * 2.0_f32 - 2.0_f32).max(16.0_f32));
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_b_w, 0.0_f32),
                                egui::Layout::top_down(inner_align),
                                |ui| {
                                    ui.set_width(inner_b_w);
                                    ui.set_max_width(inner_b_w);
                                    ui.spacing_mut().item_spacing.y = 8.0_f32;
                                    if let Some(t) = &node.title {
                                        if !t.trim().is_empty() {
                                            let t_sz = node
                                                .f32_prop("heading_size")
                                                .unwrap_or((self.theme.heading_size * 1.05_f32).max(26.0_f32));
                                            self.render_selectable_label(
                                                ctx,
                                                ui,
                                                egui::Label::new(
                                                    self.styled_node_text(node, t, &hf, t_sz, text_col)
                                                        .strong(),
                                                )
                                                .wrap_mode(TextWrapMode::Wrap),
                                                t,
                                            );
                                        }
                                    }
                                    if let Some(sub) = node.raw_prop_clean("subtitle") {
                                        if !sub.trim().is_empty() {
                                            self.render_selectable_label(
                                                ctx,
                                                ui,
                                                egui::Label::new(self.styled_text(
                                                    &sub,
                                                    &bf,
                                                    (self.theme.font_size * 1.08_f32).max(14.5_f32),
                                                    Color32::from_rgba_unmultiplied(
                                                        text_col.r(),
                                                        text_col.g(),
                                                        text_col.b(),
                                                        228,
                                                    ),
                                                ))
                                                .wrap_mode(TextWrapMode::Wrap),
                                                &sub,
                                            );
                                        }
                                    }
                                    for txt in &node.body_text {
                                        self.render_selectable_label(
                                            ctx,
                                            ui,
                                            egui::Label::new(self.styled_node_text(
                                                node,
                                                txt,
                                                &bf,
                                                self.theme.font_size,
                                                text_col,
                                            ))
                                            .wrap_mode(TextWrapMode::Wrap),
                                            txt,
                                        );
                                    }
                                    if !non_slide_children.is_empty() {
                                        ui.add_space(4.0_f32);
                                        self.render_flow_children(
                                            ctx,
                                            ui,
                                            &non_slide_children,
                                            inner_align,
                                            true,
                                            time,
                                        );
                                    }
                                },
                            );
                        });

                    let brect = if is_banner_full_bleed {
                        let clip_r = ui.clip_rect();
                        Rect::from_min_max(
                            Pos2::new(clip_r.left(), frame_resp.response.rect.top()),
                            Pos2::new(clip_r.right(), frame_resp.response.rect.bottom()),
                        )
                    } else {
                        frame_resp.response.rect
                    };
                    let fade_dur = (interval_secs * 0.18).clamp(0.25, 0.75);
                    let elapsed_in_slide = if slide_count > 1 && interval_secs > 0.0 {
                        now_t % interval_secs
                    } else {
                        fade_dur + 1.0
                    };
                    let crossfade_t = if slide_count > 1 && elapsed_in_slide < fade_dur {
                        (elapsed_in_slide / fade_dur).clamp(0.0, 1.0) as f32
                    } else {
                        1.0_f32
                    };

                    let cover_uv = |rect: Rect, tex_sz: Vec2| -> Rect {
                        let tw = tex_sz.x.max(1.0_f32);
                        let th = tex_sz.y.max(1.0_f32);
                        let tex_aspect = tw / th;
                        let box_aspect = rect.width() / rect.height().max(1.0_f32);
                        if (tex_aspect - box_aspect).abs() < 0.01_f32 {
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32))
                        } else if tex_aspect > box_aspect {
                            let vis_u = (box_aspect / tex_aspect).clamp(0.05_f32, 1.0_f32);
                            let u0 = (1.0_f32 - vis_u) * 0.5_f32;
                            Rect::from_min_max(Pos2::new(u0, 0.0_f32), Pos2::new(u0 + vis_u, 1.0_f32))
                        } else {
                            let vis_v = (tex_aspect / box_aspect).clamp(0.05_f32, 1.0_f32);
                            let v0 = (1.0_f32 - vis_v) * 0.5_f32;
                            Rect::from_min_max(Pos2::new(0.0_f32, v0), Pos2::new(1.0_f32, v0 + vis_v))
                        }
                    };

                    if crossfade_t < 0.999_f32 {
                        if let Some(ptex) = prev_bg_tex {
                            let uv = cover_uv(brect, ptex.size_vec2());
                            let pshape = crate::theme::build_rounded_image_shape(
                                brect,
                                eff_radius,
                                ptex.id(),
                                uv,
                                Color32::WHITE,
                            );
                            ui.painter().set(prev_bg_shape_idx, pshape);
                        }
                    }

                    if let Some(tex) = bg_tex {
                        let uv = cover_uv(brect, tex.size_vec2());
                        let alpha = (crossfade_t * 255.0_f32).round().clamp(1.0_f32, 255.0_f32) as u8;
                        let tint = Color32::from_rgba_unmultiplied(alpha, alpha, alpha, alpha);
                        let rshape = crate::theme::build_rounded_image_shape(
                            brect,
                            eff_radius,
                            tex.id(),
                            uv,
                            tint,
                        );
                        ui.painter().set(bg_shape_idx, rshape);
                    } else {
                        let fallback_bg = node
                            .attr_or_prop("background")
                            .map(|b| parse_sml_color(b, Color32::from_rgb(16, 22, 38)))
                            .unwrap_or(Color32::from_rgb(16, 22, 38));
                        ui.painter().set(
                            bg_shape_idx,
                            egui::Shape::rect_filled(brect, Rounding::same(eff_radius), fallback_bg),
                        );
                    }
                    if dim > 0.01_f32 {
                        ui.painter().set(
                            dim_shape_idx,
                            egui::Shape::rect_filled(
                                brect,
                                Rounding::same(eff_radius),
                                Color32::from_black_alpha((dim * 255.0_f32) as u8),
                            ),
                        );
                    }
                    if is_banner_full_bleed && banner_stroke != Stroke::NONE {
                        ui.painter().line_segment(
                            [brect.left_top(), brect.right_top()],
                            banner_stroke,
                        );
                        ui.painter().line_segment(
                            [brect.left_bottom(), brect.right_bottom()],
                            banner_stroke,
                        );
                    }
                    if let Some(otex) = ov_tex {
                        let mut omesh = egui::Mesh::with_texture(otex.id());
                        omesh.add_rect_with_uv(
                            brect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                            Color32::WHITE,
                        );
                        ui.painter().set(ov_shape_idx, egui::Shape::mesh(omesh));
                    }

                    // Multi-image slideshow HUD: interactive slide dots, prev/next arrows & interval badge
                    if slide_count > 1 && node.bool_prop("show_dots", true) {
                        let pill_w = (slide_count as f32 * 18.0_f32 + 94.0_f32).clamp(112.0_f32, brect.width() - 16.0_f32);
                        let pill_h = 24.0_f32;
                        let pill_rect = Rect::from_center_size(
                            Pos2::new(brect.center().x, (brect.bottom() - 18.0_f32).max(brect.top() + 14.0_f32)),
                            Vec2::new(pill_w, pill_h),
                        );
                        ui.painter().rect_filled(
                            pill_rect,
                            Rounding::same(12.0_f32),
                            Color32::from_rgba_unmultiplied(6, 10, 18, 182),
                        );
                        ui.painter().rect_stroke(
                            pill_rect,
                            Rounding::same(12.0_f32),
                            Stroke::new(1.0_f32, self.theme.border),
                        );

                        // Prev button (`‹`)
                        let prev_rect = Rect::from_min_size(
                            Pos2::new(pill_rect.left() + 4.0_f32, pill_rect.top() + 2.0_f32),
                            Vec2::new(20.0_f32, 20.0_f32),
                        );
                        let prev_resp = ui.interact(
                            prev_rect,
                            banner_state_id.with("prev_btn"),
                            Sense::click(),
                        );
                        ui.painter().text(
                            prev_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "‹",
                            resolve_font_id(&bf, 15.0_f32),
                            if prev_resp.hovered() { self.theme.accent } else { Color32::WHITE },
                        );
                        if prev_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if prev_resp.clicked() {
                            ctx.data_mut(|d| d.insert_temp(banner_state_id, manual_offset - 1));
                            ctx.request_repaint();
                        }

                        // Slide indicator dots
                        let dots_start_x = prev_rect.right() + 8.0_f32;
                        for s_idx in 0..slide_count {
                            let dot_center = Pos2::new(
                                dots_start_x + s_idx as f32 * 16.0_f32 + 5.0_f32,
                                pill_rect.center().y,
                            );
                            let dot_hit = Rect::from_center_size(dot_center, Vec2::splat(14.0_f32));
                            let dot_resp = ui.interact(
                                dot_hit,
                                banner_state_id.with(("dot", s_idx)),
                                Sense::click(),
                            );
                            let is_cur = s_idx == active_slide_idx;
                            let dot_r = if is_cur { 4.5_f32 } else if dot_resp.hovered() { 3.8_f32 } else { 3.0_f32 };
                            let dot_col = if is_cur {
                                self.theme.accent
                            } else if dot_resp.hovered() {
                                Color32::WHITE
                            } else {
                                Color32::from_rgba_unmultiplied(203, 213, 225, 160)
                            };
                            ui.painter().circle_filled(dot_center, dot_r, dot_col);
                            if dot_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dot_resp.clicked() {
                                let delta = s_idx as isize - active_slide_idx as isize;
                                ctx.data_mut(|d| d.insert_temp(banner_state_id, manual_offset + delta));
                                ctx.request_repaint();
                            }
                        }

                        // Interval label (`⏱ 4s`)
                        let timer_txt = if (interval_secs - interval_secs.round()).abs() < 0.05 {
                            format!("⏱ {:.0}s", interval_secs)
                        } else {
                            format!("⏱ {:.1}s", interval_secs)
                        };
                        ui.painter().text(
                            Pos2::new(pill_rect.right() - 28.0_f32, pill_rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            timer_txt,
                            resolve_font_id(&self.theme.font_mono, 10.0_f32),
                            Color32::from_rgb(148, 163, 184),
                        );

                        // Next button (`›`)
                        let next_rect = Rect::from_min_size(
                            Pos2::new(pill_rect.right() - 24.0_f32, pill_rect.top() + 2.0_f32),
                            Vec2::new(20.0_f32, 20.0_f32),
                        );
                        let next_resp = ui.interact(
                            next_rect,
                            banner_state_id.with("next_btn"),
                            Sense::click(),
                        );
                        ui.painter().text(
                            next_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "›",
                            resolve_font_id(&bf, 15.0_f32),
                            if next_resp.hovered() { self.theme.accent } else { Color32::WHITE },
                        );
                        if next_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if next_resp.clicked() {
                            ctx.data_mut(|d| d.insert_temp(banner_state_id, manual_offset + 1));
                            ctx.request_repaint();
                        }
                    }
                });
                ui.add_space(10.0_f32);
            }
            "rollover_button" | "pic_button" => {
                let idle_src = node.clean_prop("src").unwrap_or_default();
                let hover_src = node
                    .clean_prop("hover_src")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| idle_src.clone());
                let active_src = node
                    .clean_prop("active_src")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| hover_src.clone());
                let full_res = node.bool_prop("full_resolution", false);
                let max_btn_bound = if ui.layout().is_horizontal() && ui.layout().main_wrap() {
                    ui.max_rect().width().max(64.0_f32)
                } else {
                    ui.available_width().max(64.0_f32)
                };
                let btn_w = (node.f32_prop("width").unwrap_or(200.0_f32) * self.zoom)
                    .clamp(48.0_f32, max_btn_bound);
                let btn_h = (node.f32_prop("height").unwrap_or(54.0_f32) * self.zoom)
                    .clamp(28.0_f32, 260.0_f32);
                let radius = node.f32_prop("radius").unwrap_or(10.0_f32).clamp(0.0_f32, 48.0_f32);
                let label = node.title.clone().unwrap_or_else(|| node.plain_text());
                let font = self.resolve_node_font(node, &self.theme.font_heading);
                let base_fg_col = node
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, Color32::WHITE))
                    .unwrap_or(Color32::WHITE);
                let hover_fg_col = node
                    .attr_or_prop("hover_color")
                    .map(|c| parse_sml_color(c, base_fg_col))
                    .unwrap_or(base_fg_col);

                // Pre-warm idle & hover textures so rollover swap is instantaneous!
                let idle_tex = if !idle_src.is_empty() {
                    self.request_or_get_texture_with_mode(ctx, &idle_src, full_res)
                } else {
                    None
                };
                let hover_tex = if !hover_src.is_empty() {
                    self.request_or_get_texture_with_mode(ctx, &hover_src, full_res)
                } else {
                    None
                };
                let active_tex = if !active_src.is_empty() {
                    self.request_or_get_texture_with_mode(ctx, &active_src, full_res)
                } else {
                    None
                };

                let (rect, resp) = if !ui.layout().is_horizontal() {
                    let is_centered = ui.layout().horizontal_align() == egui::Align::Center
                        || node
                            .raw_prop_clean("align")
                            .map(|a| a.eq_ignore_ascii_case("center"))
                            .unwrap_or(false);
                    let is_right = ui.layout().horizontal_align() == egui::Align::Max
                        || node
                            .raw_prop_clean("align")
                            .map(|a| a.eq_ignore_ascii_case("right"))
                            .unwrap_or(false);
                    let left_pad = if is_centered {
                        ((max_btn_bound - btn_w) * 0.5_f32).max(0.0_f32)
                    } else if is_right {
                        (max_btn_bound - btn_w).max(0.0_f32)
                    } else {
                        0.0_f32
                    };
                    if left_pad > 0.5_f32 {
                        ui.horizontal(|ui| {
                            ui.add_space(left_pad);
                            ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click())
                        })
                        .inner
                    } else {
                        ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click())
                    }
                } else {
                    ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click())
                };
                let is_pressed = resp.is_pointer_button_down_on();
                let is_active_state = self.node_matches_active_state(node)
                    || node.bool_prop("active", false)
                    || node.bool_prop("selected", false);
                let is_pointer_hov = resp.hovered();
                let is_hov = is_pointer_hov || is_active_state;
                let active_fg_col = node
                    .attr_or_prop("active_color")
                    .or_else(|| node.attr_or_prop("selected_color"))
                    .map(|c| parse_sml_color(c, base_fg_col))
                    .unwrap_or(base_fg_col);
                let fg_col = if is_pressed {
                    active_fg_col
                } else if is_pointer_hov {
                    hover_fg_col
                } else if is_active_state {
                    active_fg_col
                } else {
                    base_fg_col
                };
                let explicit_bg = node
                    .attr_or_prop("background")
                    .map(|c| parse_sml_color(c, self.theme.surface));
                let explicit_hov_bg = node
                    .attr_or_prop("hover_background")
                    .map(|c| parse_sml_color(c, explicit_bg.unwrap_or(self.theme.accent)));
                let explicit_act_bg = node
                    .attr_or_prop("active_background")
                    .or_else(|| node.attr_or_prop("selected_background"))
                    .map(|c| {
                        parse_sml_color(
                            c,
                            explicit_hov_bg.or(explicit_bg).unwrap_or(self.theme.accent),
                        )
                    });
                let explicit_fill = if is_pressed {
                    explicit_act_bg.or(explicit_hov_bg).or(explicit_bg)
                } else if is_pointer_hov {
                    explicit_hov_bg.or(explicit_bg)
                } else if is_active_state {
                    explicit_act_bg.or(explicit_bg)
                } else {
                    explicit_bg
                };
                let border_col = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, self.theme.accent))
                    .unwrap_or(self.theme.accent);
                let chosen_tex = if is_pressed {
                    active_tex.or(hover_tex).or(idle_tex)
                } else if is_hov {
                    hover_tex.or(idle_tex)
                } else {
                    idle_tex
                };

                if let Some(tex) = chosen_tex {
                    ui.painter().image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                        Color32::WHITE,
                    );
                    if let Some(wash) = explicit_fill {
                        if wash.a() > 0 {
                            let overlay = Color32::from_rgba_unmultiplied(
                                wash.r(),
                                wash.g(),
                                wash.b(),
                                ((wash.a() as f32) * 0.58_f32).round().clamp(0.0, 230.0) as u8,
                            );
                            ui.painter().rect_filled(rect, Rounding::same(radius), overlay);
                        }
                    }
                    if node.attr_or_prop("border_color").is_some() && border_col.a() > 0 {
                        ui.painter().rect_stroke(
                            rect,
                            Rounding::same(radius),
                            Stroke::new(1.5_f32, border_col),
                        );
                    }
                } else {
                    let fill = explicit_fill.unwrap_or_else(|| {
                        if is_hov {
                            self.theme.accent
                        } else {
                            self.theme.surface
                        }
                    });
                    ui.painter().rect_filled(rect, Rounding::same(radius), fill);
                    if border_col.a() > 0 {
                        ui.painter().rect_stroke(
                            rect,
                            Rounding::same(radius),
                            Stroke::new(1.5_f32, border_col),
                        );
                    }
                }
                if is_hov {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().rect_stroke(
                        rect.expand(1.5_f32),
                        Rounding::same(radius),
                        Stroke::new(2.0_f32, self.theme.accent),
                    );
                }
                if !label.trim().is_empty() {
                    let wrap_w = (rect.width() - 12.0_f32).max(24.0_f32);
                    let font_id =
                        resolve_font_id(&font, self.scaled(node.f32_prop("size").unwrap_or(14.0_f32)));
                    let clipped_painter = ui.painter().with_clip_rect(rect);
                    let galley =
                        clipped_painter.layout(label.clone(), font_id.clone(), fg_col, wrap_w);
                    let shadow_pos = Pos2::new(
                        rect.center().x - galley.size().x * 0.5_f32 + 1.0_f32,
                        rect.center().y - galley.size().y * 0.5_f32 + 1.0_f32,
                    );
                    let text_pos = Pos2::new(
                        rect.center().x - galley.size().x * 0.5_f32,
                        rect.center().y - galley.size().y * 0.5_f32,
                    );
                    clipped_painter.galley(
                        shadow_pos,
                        clipped_painter.layout(
                            label,
                            font_id,
                            Color32::from_black_alpha(170),
                            wrap_w,
                        ),
                        Color32::BLACK,
                    );
                    clipped_painter.galley(text_pos, galley, fg_col);
                }
                if resp.clicked() {
                    self.trigger_button_action(node);
                }
            }

            // --- MEDIA, FIGURES, CANVAS, EMBED ---
            "image" | "img" | "picture" => {
                self.render_image_widget(ctx, ui, node, None);
            }
            "figure" => {
                self.subtle_section_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        for child in &node.children {
                            if child.kind == "figcaption" {
                                ui.add_space(4.0);
                                ui.label(
                                    self.styled_text(
                                        child.plain_text(),
                                        &self.theme.font_body,
                                        12.0,
                                        self.theme.text_muted,
                                    )
                                    .italics(),
                                );
                            } else {
                                self.render_sml_node(ctx, ui, child, time);
                            }
                        }
                    });
                });
            }
            "audio" => {
                let src = node
                    .clean_prop("src")
                    .or_else(|| node.children.iter().find_map(|c| c.clean_prop("src")))
                    .unwrap_or_default();
                let label = node
                    .title
                    .clone()
                    .unwrap_or_else(|| format!("Audio ({})", src));
                self.subtle_section_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let is_curr = self.active_track_src == src && self.is_playing;
                        if ui.button(if is_curr { "⏸" } else { "▶" }).clicked() {
                            self.toggle_track(&label, &src);
                        }
                        ui.label(self.styled_text(
                            &label,
                            &self.theme.font_body,
                            13.0,
                            self.theme.text_primary,
                        ));
                    });
                });
            }
            "video" => {
                let src = node
                    .clean_prop("src")
                    .or_else(|| node.children.iter().find_map(|c| c.clean_prop("src")))
                    .unwrap_or_default();
                let poster_tex = node
                    .clean_prop("poster")
                    .and_then(|p| self.request_or_get_texture(ctx, &p));
                let local_candidate = self.resolve_local_path(&src);
                let local_opt = local_candidate.is_file().then_some(local_candidate.as_path());
                let autoplay = node.bool_prop("autoplay", false);
                let looping = node.bool_prop("loop", false);
                let muted_default = node.bool_prop("muted", false);
                let show_controls = node.bool_prop("controls", true);
                let requested_height = node.f32_prop("height").map(|h| h * self.zoom);
                let min_card_height = node.f32_prop("min_height").map(|h| h * self.zoom);
                let caption = node.raw_prop_clean("caption");
                let stream_handle = self._audio_stream.as_ref().map(|(_, h)| h);
                let vid_filler = self.video_manager.render_video_player(
                    ctx,
                    ui,
                    VideoRenderConfig {
                        id_key: &src,
                        title: node.title.as_deref(),
                        caption: caption.as_deref(),
                        local_path: local_opt,
                        poster_tex,
                        autoplay,
                        looping,
                        muted_default,
                        show_controls,
                        requested_height,
                        min_card_height,
                        accent: self.theme.accent,
                        border: self.theme.border,
                        text_primary: self.theme.text_primary,
                        text_muted: self.theme.text_muted,
                    },
                    stream_handle,
                );
                self.current_col_snap_filler += vid_filler;
            }
            "svg" => {
                self.render_svg_node(ctx, ui, node, None);
            }
            "canvas" => {
                let h = node.f32_prop("height").unwrap_or(96.0);
                let w = ui.available_width().max(120.0);
                if let Some(t) = &node.title {
                    ui.label(self.styled_text(
                        t,
                        &self.theme.font_heading,
                        12.0,
                        self.theme.text_muted,
                    ));
                }
                let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 8.0, Color32::from_rgb(10, 14, 22));
                painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, self.theme.border));
                let steps = 64usize;
                let mut pts = Vec::with_capacity(steps + 1);
                let phase = time as f32 * 2.2;
                for i in 0..=steps {
                    let t_norm = i as f32 / steps as f32;
                    let x = rect.left() + t_norm * rect.width();
                    let y = rect.center().y
                        + (t_norm * std::f32::consts::TAU * 2.5 + phase).sin()
                            * (rect.height() * 0.30);
                    pts.push(Pos2::new(x, y));
                }
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(2.0_f32, self.theme.accent),
                ));
                if self.is_playing {
                    ctx.request_repaint();
                }
            }
            "iframe" | "embed" | "object" => {
                let raw_src = node
                    .clean_prop("src")
                    .or_else(|| node.clean_prop("data"))
                    .unwrap_or_default();
                let resolved_src = self.resolve_media_src(&raw_src);
                let host_label = Url::parse(&resolved_src)
                    .ok()
                    .and_then(|u| u.host_str().map(|h| h.to_string()))
                    .unwrap_or_else(|| "Embedded Media".to_string());
                let is_spotify = host_label.contains("spotify.com");
                let badge = if is_spotify {
                    "🎵 Spotify Playlist / Audio Embed"
                } else {
                    "🌐 Embedded Web Widget"
                };

                let embed_max_w = if outer_w > 820.0_f32 {
                    760.0_f32
                } else {
                    outer_w
                };
                let embed_w = outer_w.min(embed_max_w).max(160.0_f32);
                let side_pad = ((outer_w - embed_w) * 0.5_f32).max(0.0_f32);

                ui.horizontal_top(|ui| {
                    if side_pad > 0.5_f32 {
                        ui.add_space(side_pad);
                    }
                    egui::Frame::none()
                        .fill(if is_spotify {
                            Color32::from_rgb(24, 28, 32)
                        } else {
                            self.theme.surface
                        })
                        .stroke(Stroke::new(1.0_f32, self.theme.border))
                        .rounding(Rounding::same(10.0_f32))
                        .inner_margin(egui::Margin::symmetric(18.0_f32, 14.0_f32))
                        .show(ui, |ui| {
                            let ew = (embed_w - 36.0_f32).max(100.0_f32);
                            ui.allocate_ui_with_layout(
                                Vec2::new(ew, 0.0_f32),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(ew);
                                    ui.set_max_width(ew);
                                    ui.horizontal_wrapped(|ui| {
                                        let title_col = if is_spotify {
                                            Color32::from_rgb(30, 215, 96)
                                        } else {
                                            self.theme.accent
                                        };
                                        ui.label(
                                            self.styled_text(
                                                format!("{} ({})", badge, host_label),
                                                &self.theme.font_heading,
                                                13.5_f32,
                                                title_col,
                                            )
                                            .strong(),
                                        );
                                        if ui.button("🌐 Open Player in Browser →").clicked()
                                            && !resolved_src.is_empty()
                                        {
                                            let open_url = resolved_src.replace("/embed/", "/");
                                            let _ = webbrowser::open(&open_url);
                                            self.status_toast = format!(
                                                "🌐 Opened external player: {}",
                                                open_url
                                            );
                                        }
                                        if ui.button("Open Space →").clicked()
                                            && !resolved_src.is_empty()
                                        {
                                            self.navigate_to(&resolved_src);
                                        }
                                        if ui.button("📋 Copy Link").clicked()
                                            && !resolved_src.is_empty()
                                        {
                                            write_os_clipboard(ctx, &resolved_src);
                                            self.status_toast = format!(
                                                "📋 Copied embed URL: {}",
                                                resolved_src
                                            );
                                        }
                                    });
                                },
                            );
                        });
                });
            }

            // --- SPATIAL WIDGETS ---
            "deck" => {
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        self.render_audio_deck(ui, node, time, inner_w);
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
            }
            "gallery" => {
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        self.render_gallery(ctx, ui, node, inner_w);
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
            }
            "compare" => {
                let before_src = node.clean_prop("before").or_else(|| node.clean_prop("src"));
                let after_src = node.clean_prop("after").or_else(|| node.clean_prop("src"));
                let full_res = node.bool_prop("full_resolution", false);
                let comp_h = (node.f32_prop("height").unwrap_or(220.0_f32) * self.zoom)
                    .clamp(64.0_f32, 720.0_f32);
                let hf = self.resolve_node_font(node, &self.theme.font_heading);
                let bf = self.resolve_node_font(node, &self.theme.font_body);
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        if let Some(title) = &node.title {
                            ui.label(
                                self.styled_node_text(
                                    node,
                                    format!("⇄  {}", title),
                                    &hf,
                                    node.f32_prop("size").unwrap_or(15.5_f32),
                                    self.theme.text_primary,
                                )
                                .strong(),
                            );
                            ui.add_space(6.0_f32);
                        }
                        let (art_rect, art_resp) = ui.allocate_exact_size(
                            Vec2::new(inner_w, comp_h),
                            Sense::click_and_drag(),
                        );
                        if art_resp.hovered() || art_resp.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if (art_resp.dragged() || art_resp.clicked()) && art_rect.width() > 4.0_f32 {
                            if let Some(pos) = art_resp.interact_pointer_pos() {
                                self.compare_slider =
                                    ((pos.x - art_rect.left()) / art_rect.width())
                                        .clamp(0.0_f32, 1.0_f32);
                            }
                        }
                        let now_t = ctx.input(|i| i.time);
                        let before_tex = before_src.as_deref().and_then(|s| {
                            self.request_or_get_animated_gif_frame(ctx, s, now_t)
                                .or_else(|| self.request_or_get_texture_with_mode(ctx, s, full_res))
                        });
                        let after_tex = after_src.as_deref().and_then(|s| {
                            self.request_or_get_animated_gif_frame(ctx, s, now_t)
                                .or_else(|| self.request_or_get_texture_with_mode(ctx, s, full_res))
                        });
                        let frac = self.compare_slider.clamp(0.0_f32, 1.0_f32);
                        let split_x = art_rect.left() + art_rect.width() * frac;
                        let left_rect =
                            Rect::from_min_max(art_rect.min, Pos2::new(split_x, art_rect.max.y));
                        let right_rect =
                            Rect::from_min_max(Pos2::new(split_x, art_rect.min.y), art_rect.max);
                        if let Some(ref atex) = after_tex {
                            if right_rect.width() > 0.5_f32 {
                                ui.painter().image(
                                    atex.id(),
                                    right_rect,
                                    Rect::from_min_max(
                                        Pos2::new(frac, 0.0_f32),
                                        Pos2::new(1.0_f32, 1.0_f32),
                                    ),
                                    Color32::WHITE,
                                );
                            }
                        } else {
                            ui.painter().rect_filled(
                                right_rect,
                                6.0_f32,
                                Color32::from_rgb(36, 44, 62),
                            );
                        }
                        if let Some(ref btex) = before_tex {
                            if left_rect.width() > 0.5_f32 {
                                ui.painter().image(
                                    btex.id(),
                                    left_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(frac, 1.0_f32)),
                                    Color32::WHITE,
                                );
                            }
                        } else {
                            ui.painter().rect_filled(
                                left_rect,
                                6.0_f32,
                                Color32::from_rgb(24, 28, 38),
                            );
                        }
                        ui.painter().line_segment(
                            [
                                Pos2::new(split_x, art_rect.top()),
                                Pos2::new(split_x, art_rect.bottom()),
                            ],
                            Stroke::new(2.2_f32, self.theme.accent),
                        );
                        let handle_c = Pos2::new(split_x, art_rect.center().y);
                        ui.painter().circle_filled(
                            handle_c,
                            10.0_f32,
                            Color32::from_rgba_unmultiplied(11, 15, 25, 225),
                        );
                        ui.painter().circle_stroke(
                            handle_c,
                            10.0_f32,
                            Stroke::new(1.8_f32, self.theme.accent),
                        );
                        ui.painter().text(
                            handle_c,
                            egui::Align2::CENTER_CENTER,
                            "↔",
                            resolve_font_id("system-ui", 11.0_f32),
                            Color32::WHITE,
                        );
                        ui.add_space(4.0_f32);
                        let prev_sw = ui.spacing().slider_width;
                        ui.spacing_mut().slider_width =
                            (inner_w - 16.0_f32).clamp(60.0_f32, 320.0_f32);
                        ui.add(
                            egui::Slider::new(&mut self.compare_slider, 0.0..=1.0)
                                .show_value(false),
                        );
                        ui.spacing_mut().slider_width = prev_sw;
                        if let Some(cap) = node.raw_prop_clean("caption") {
                            ui.add_space(2.0_f32);
                            ui.label(self.styled_node_text(
                                node,
                                cap,
                                &bf,
                                11.5_f32,
                                self.theme.text_muted,
                            ));
                        }
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
            }
            "portals" => {
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        self.render_portals(ui, node, inner_w);
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
            }
            "guestbook" => {
                let min_h = node.f32_prop("min_height").unwrap_or(0.0_f32);
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        self.render_guestbook(ctx, ui, node, inner_w);
                        if min_h > 20.0_f32 {
                            let target_inner_h = (min_h - 36.0_f32).max(20.0_f32);
                            let natural_inner_h = ui.min_rect().height();
                            if target_inner_h > natural_inner_h {
                                let filler = target_inner_h - natural_inner_h;
                                ui.allocate_rect(
                                    Rect::from_min_size(
                                        ui.min_rect().min,
                                        Vec2::new(1.0_f32, target_inner_h),
                                    ),
                                    Sense::hover(),
                                );
                                self.current_col_snap_filler += filler;
                            }
                        }
                    });
                });
            }
            "image_map" | "map_image" | "mapped_image" => {
                self.render_image_map(ctx, ui, node, outer_w, inner_w, time);
            }
            _ => {}
        }
    }

    fn is_hidden_input_node(node: &SmlNode) -> bool {
        node.kind == "input"
            && node
                .raw_prop_clean("type")
                .map(|t| t.eq_ignore_ascii_case("hidden"))
                .unwrap_or(false)
    }

    fn link_wraps_block_or_image(node: &SmlNode) -> bool {
        node.children.iter().any(|c| {
            matches!(
                c.kind.as_str(),
                "image" | "img" | "picture" | "div" | "card" | "section" | "article" | "figure"
            ) || Self::link_wraps_block_or_image(c)
        })
    }

    fn is_flow_inline_node(node: &SmlNode) -> bool {
        if Self::is_hidden_input_node(node) {
            return false;
        }
        if matches!(node.kind.as_str(), "link" | "a") && Self::link_wraps_block_or_image(node) {
            return false;
        }
        if matches!(node.kind.as_str(), "label" | "output") {
            return node.bool_prop("inline", false);
        }
        if node.kind == "input"
            && node
                .raw_prop_clean("type")
                .map(|t| t.eq_ignore_ascii_case("range"))
                .unwrap_or(false)
        {
            return node.bool_prop("inline", false);
        }
        Self::is_inline_kind(&node.kind)
            || matches!(node.kind.as_str(), "input" | "button" | "select")
    }

    fn estimate_inline_item_width(node: &SmlNode) -> f32 {
        match node.kind.as_str() {
            "svg" => node.f32_prop("width").unwrap_or(22.0_f32) + 8.0_f32,
            "rollover_button" | "pic_button" => {
                node.f32_prop("width").unwrap_or(200.0_f32) + 8.0_f32
            }
            "sticker" | "gif" | "image" | "img" | "picture" => {
                node.f32_prop("width").unwrap_or(180.0_f32) + 8.0_f32
            }
            "spacer" => 8.0_f32,
            "input" => {
                let itype = node
                    .raw_prop_clean("type")
                    .unwrap_or_else(|| "text".into())
                    .to_ascii_lowercase();
                match itype.as_str() {
                    "hidden" => 0.0_f32,
                    "submit" | "reset" | "button" => {
                        let lbl = node
                            .raw_prop_clean("value")
                            .or_else(|| node.title.clone())
                            .unwrap_or_else(|| "Submit".into());
                        (lbl.chars().count() as f32 * 7.4_f32 + 24.0_f32).max(60.0_f32)
                    }
                    "checkbox" | "radio" => {
                        let lbl = node.raw_prop_clean("label").unwrap_or_default();
                        lbl.chars().count() as f32 * 7.2_f32 + 26.0_f32
                    }
                    _ => node
                        .f32_prop("width")
                        .or_else(|| {
                            node.f32_prop("char_size")
                                .map(|s| (s * 7.8_f32).clamp(140.0_f32, 520.0_f32))
                        })
                        .unwrap_or_else(|| {
                            let iname = node.raw_prop_clean("name").unwrap_or_default();
                            if itype == "search" || iname == "q" {
                                500.0_f32
                            } else {
                                280.0_f32
                            }
                        }),
                }
            }
            "button" => {
                let lbl = node.title.clone().unwrap_or_else(|| node.plain_text());
                (lbl.chars().count() as f32 * 7.4_f32 + 24.0_f32).max(60.0_f32)
            }
            "link" | "a" => {
                let is_btn = node
                    .raw_prop_clean("variant")
                    .map(|v| v.eq_ignore_ascii_case("button"))
                    .unwrap_or(false);
                if node.children.iter().any(|c| c.kind == "svg") && node.plain_text().trim().is_empty()
                {
                    30.0_f32
                } else {
                    let txt = node.title.clone().unwrap_or_else(|| node.plain_text());
                    if is_btn {
                        (txt.chars().count() as f32 * 7.6_f32 + 28.0_f32).max(84.0_f32)
                    } else {
                        (txt.chars().count() as f32 * 7.2_f32 + 4.0_f32).max(20.0_f32)
                    }
                }
            }
            "span" if node.body_text.is_empty() && !node.children.is_empty() => node
                .children
                .iter()
                .map(Self::estimate_inline_item_width)
                .sum::<f32>()
                .max(12.0_f32),
            _ => (node.plain_text().chars().count() as f32 * 7.2_f32).max(16.0_f32),
        }
    }

    fn render_aligned_inline_group(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        items: &[SmlNode],
        align: egui::Align,
        gap: f32,
        time: f64,
    ) {
        let visible_items: Vec<&SmlNode> = items
            .iter()
            .filter(|n| !Self::is_hidden_input_node(n) && self.check_visibility(n))
            .collect();
        for n in items {
            if Self::is_hidden_input_node(n) {
                if let Some(k) = n.raw_prop_clean("name").or_else(|| n.raw_prop_clean("id")) {
                    let def_v = n.raw_prop_clean("value").unwrap_or_default();
                    self.state.entry(k).or_insert(def_v);
                }
            }
        }
        if visible_items.is_empty() {
            return;
        }

        let avail_w = ui.available_width().max(60.0_f32);
        if matches!(align, egui::Align::Min) {
            ui.allocate_ui_with_layout(
                Vec2::new(avail_w, 0.0_f32),
                egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                |ui| {
                    ui.set_max_width(avail_w);
                    ui.spacing_mut().item_spacing = Vec2::new(gap, 8.0_f32);
                    for item in &visible_items {
                        self.render_sml_node(ctx, ui, item, time);
                    }
                },
            );
            return;
        }

        // Pack inline items into wrapped lines that each fit inside `avail_w`, then center/right-align each line!
        let mut lines: Vec<(Vec<&SmlNode>, f32)> = Vec::new();
        let mut cur_line: Vec<&SmlNode> = Vec::new();
        let mut cur_est_w = 0.0_f32;
        for item in &visible_items {
            let iw = Self::estimate_inline_item_width(item);
            let next_w = if cur_line.is_empty() {
                iw
            } else {
                cur_est_w + gap + iw
            };
            if !cur_line.is_empty() && next_w > avail_w - 8.0_f32 {
                lines.push((cur_line, cur_est_w));
                cur_line = vec![*item];
                cur_est_w = iw;
            } else {
                cur_line.push(*item);
                cur_est_w = next_w;
            }
        }
        if !cur_line.is_empty() {
            lines.push((cur_line, cur_est_w));
        }

        for (_line_idx, (line_items, est_w)) in lines.into_iter().enumerate() {
            if _line_idx > 0 {
                ui.add_space(6.0_f32);
            }
            let line_w_id = ui.id().with((
                "aligned_inline_line_w",
                _line_idx,
                line_items.len(),
                (self.zoom * 100.0_f32).round() as i32,
            ));
            let cached_w = ctx.data(|d| d.get_temp::<f32>(line_w_id));
            let used_w = cached_w.unwrap_or(est_w).min(avail_w);
            let left_pad = if used_w < avail_w - 2.0_f32 {
                match align {
                    egui::Align::Center => ((avail_w - used_w) * 0.5_f32).max(0.0_f32),
                    egui::Align::Max => (avail_w - used_w - 4.0_f32).max(0.0_f32),
                    _ => 0.0_f32,
                }
            } else {
                0.0_f32
            };

            let row_layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
            let mut measured_w = 0.0_f32;
            ui.allocate_ui_with_layout(Vec2::new(avail_w, 0.0_f32), row_layout, |ui| {
                ui.set_max_width(avail_w);
                ui.spacing_mut().item_spacing = Vec2::new(gap, 6.0_f32);
                if left_pad > 0.5_f32 {
                    ui.add_space(left_pad);
                }
                let start_x = ui.cursor().min.x;
                for item in &line_items {
                    self.render_sml_node(ctx, ui, item, time);
                }
                let end_x = ui.min_rect().right();
                if end_x > start_x {
                    measured_w = (end_x - start_x).min(avail_w);
                }
            });
            if measured_w > 1.0_f32 {
                let prev = cached_w.unwrap_or(0.0_f32);
                if (measured_w - prev).abs() > 1.5_f32 {
                    ctx.data_mut(|d| d.insert_temp(line_w_id, measured_w));
                    ctx.request_repaint();
                }
            }
        }
    }

    fn render_flow_children(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        children: &[SmlNode],
        align: egui::Align,
        add_block_spacing: bool,
        time: f64,
    ) {
        let mut inline_run: Vec<SmlNode> = Vec::new();
        let mut span_block_run: Vec<SmlNode> = Vec::new();
        let align_name = match align {
            egui::Align::Center => Some("center"),
            egui::Align::Max => Some("right"),
            _ => None,
        };

        for child in children {
            if Self::is_hidden_input_node(child) {
                if let Some(k) = child
                    .raw_prop_clean("name")
                    .or_else(|| child.raw_prop_clean("id"))
                {
                    let def_v = child.raw_prop_clean("value").unwrap_or_default();
                    self.state.entry(k).or_insert(def_v);
                }
                continue;
            }
            if !self.check_visibility(child) {
                continue;
            }

            if matches!(child.kind.as_str(), "br" | "wbr") {
                if !span_block_run.is_empty() {
                    let batch = std::mem::take(&mut span_block_run);
                    self.render_span_aware_blocks(ctx, ui, &batch, 12.0_f32, false, time);
                }
                if !inline_run.is_empty() {
                    self.render_aligned_inline_group(ctx, ui, &inline_run, align, 8.0_f32, time);
                    inline_run.clear();
                    ui.add_space(4.0_f32);
                } else {
                    ui.add_space(6.0_f32);
                }
            } else if Self::is_flow_inline_node(child) && child.span() >= 12 {
                if !span_block_run.is_empty() {
                    let batch = std::mem::take(&mut span_block_run);
                    self.render_span_aware_blocks(ctx, ui, &batch, 12.0_f32, false, time);
                    if add_block_spacing {
                        ui.add_space(4.0_f32);
                    }
                }
                inline_run.push(child.clone());
            } else if child.span() < 12 {
                if !inline_run.is_empty() {
                    self.render_aligned_inline_group(ctx, ui, &inline_run, align, 8.0_f32, time);
                    inline_run.clear();
                    if add_block_spacing {
                        ui.add_space(4.0_f32);
                    }
                }
                span_block_run.push(child.clone());
            } else {
                if !span_block_run.is_empty() {
                    let batch = std::mem::take(&mut span_block_run);
                    self.render_span_aware_blocks(ctx, ui, &batch, 12.0_f32, false, time);
                    if add_block_spacing {
                        ui.add_space(4.0_f32);
                    }
                }
                if !inline_run.is_empty() {
                    self.render_aligned_inline_group(ctx, ui, &inline_run, align, 8.0_f32, time);
                    inline_run.clear();
                    if add_block_spacing {
                        ui.add_space(4.0_f32);
                    }
                }
                if let Some(a_str) = align_name {
                    if child.attr_or_prop("align").is_none()
                        && matches!(
                            child.kind.as_str(),
                            "div"
                                | "p"
                                | "text"
                                | "form"
                                | "image"
                                | "img"
                                | "picture"
                                | "sticker"
                                | "gif"
                                | "rollover_button"
                                | "pic_button"
                                | "h1"
                                | "h2"
                                | "h3"
                                | "h4"
                                | "h5"
                                | "h6"
                                | "heading"
                        )
                    {
                        let mut inherited = child.clone();
                        inherited.set_attr_clean("align", a_str);
                        self.render_sml_node(ctx, ui, &inherited, time);
                    } else {
                        self.render_sml_node(ctx, ui, child, time);
                    }
                } else {
                    self.render_sml_node(ctx, ui, child, time);
                }
                if add_block_spacing {
                    ui.add_space(4.0_f32);
                }
            }
        }

        if !span_block_run.is_empty() {
            self.render_span_aware_blocks(ctx, ui, &span_block_run, 12.0_f32, false, time);
        }
        if !inline_run.is_empty() {
            self.render_aligned_inline_group(ctx, ui, &inline_run, align, 8.0_f32, time);
        }
    }

    fn is_visually_empty_cell(node: &SmlNode) -> bool {
        if Self::is_hidden_input_node(node) {
            return true;
        }
        if matches!(
            node.kind.as_str(),
            "image" | "img" | "picture" | "svg" | "input" | "button" | "select" | "textarea"
                | "iframe" | "video" | "audio"
        ) {
            return false;
        }
        if let Some(t) = &node.title {
            if !t.trim().is_empty() {
                return false;
            }
        }
        if node.body_text.iter().any(|t| !t.trim().is_empty()) {
            return false;
        }
        node.children.iter().all(Self::is_visually_empty_cell)
    }

    fn render_table(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        table: &SmlNode,
        time: f64,
    ) {
        if let Some(cap) = table.children.iter().find(|c| c.kind == "caption") {
            let cap_txt = cap.plain_text();
            self.render_selectable_label(
                ctx,
                ui,
                egui::Label::new(
                    self.styled_text(
                        &cap_txt,
                        &self.theme.font_heading,
                        13.0_f32,
                        self.theme.accent,
                    )
                    .strong(),
                ),
                &cap_txt,
            );
            ui.add_space(4.0_f32);
        } else if let Some(t) = &table.title {
            self.render_selectable_label(
                ctx,
                ui,
                egui::Label::new(
                    self.styled_text(t, &self.theme.font_heading, 13.0_f32, self.theme.accent)
                        .strong(),
                ),
                t,
            );
            ui.add_space(4.0_f32);
        }

        let mut rows: Vec<(bool, SmlNode)> = Vec::new();
        for child in &table.children {
            match child.kind.as_str() {
                "thead" => {
                    for r in child.children.iter().filter(|r| r.kind == "tr") {
                        rows.push((true, r.clone()));
                    }
                }
                "tbody" | "tfoot" => {
                    for r in child.children.iter().filter(|r| r.kind == "tr") {
                        rows.push((false, r.clone()));
                    }
                }
                "tr" => {
                    let is_hdr = child.children.iter().any(|c| c.kind == "th");
                    rows.push((is_hdr, child.clone()));
                }
                _ => {}
            }
        }

        let has_border = table
            .raw_prop_clean("border")
            .map(|b| {
                let t = b.trim();
                !t.is_empty() && t != "0" && !t.eq_ignore_ascii_case("none")
            })
            .unwrap_or(false);
        let is_data_table = has_border
            || table
                .children
                .iter()
                .any(|c| matches!(c.kind.as_str(), "caption" | "thead" | "tfoot"))
            || rows
                .iter()
                .any(|(is_hdr, r)| *is_hdr || r.children.iter().any(|c| c.kind == "th"));

        if !is_data_table {
            // Classic HTML multi-column layout table (borderless, proportional full-width columns)
            let avail_w = ui.available_width().max(200.0_f32);
            let cell_gap = table
                .f32_prop("cellspacing")
                .unwrap_or(8.0_f32)
                .clamp(0.0_f32, 24.0_f32);
            let cell_pad = table
                .f32_prop("cellpadding")
                .unwrap_or(2.0_f32)
                .clamp(0.0_f32, 24.0_f32);

            for (_, row) in &rows {
                let cells: Vec<&SmlNode> = row
                    .children
                    .iter()
                    .filter(|c| matches!(c.kind.as_str(), "td" | "th"))
                    .collect();
                if cells.is_empty() {
                    continue;
                }
                let total_gaps = (cells.len().saturating_sub(1) as f32) * cell_gap;
                let usable_w = (avail_w - total_gaps).max(120.0_f32);

                let mut specs: Vec<(Option<f32>, bool)> = Vec::with_capacity(cells.len());
                for cell in &cells {
                    let empty = Self::is_visually_empty_cell(cell);
                    let w_opt = match cell.raw_prop_clean("width") {
                        Some(ws) if ws.trim().ends_with('%') => ws
                            .trim()
                            .trim_end_matches('%')
                            .parse::<f32>()
                            .ok()
                            .map(|pct| usable_w * (pct / 100.0_f32).clamp(0.05_f32, 0.90_f32)),
                        Some(_) => cell.f32_prop("width").map(|px| px.clamp(24.0_f32, usable_w)),
                        None => None,
                    };
                    specs.push((w_opt, empty));
                }

                // On narrower viewports, gently compress empty spacer columns so center forms stay spacious
                let unsized_count = specs.iter().filter(|(w, _)| w.is_none()).count();
                if usable_w < 700.0_f32 && unsized_count > 0 {
                    for (w_opt, is_empty) in &mut specs {
                        if *is_empty {
                            if let Some(w) = w_opt {
                                *w *= 0.45_f32;
                            }
                        }
                    }
                }

                let mut explicit_sum: f32 = specs.iter().filter_map(|(w, _)| *w).sum();
                let min_unsized_reserve = (unsized_count as f32) * 140.0_f32;
                if unsized_count > 0 && explicit_sum + min_unsized_reserve > usable_w {
                    let target_explicit = (usable_w - min_unsized_reserve).max(usable_w * 0.35_f32);
                    if explicit_sum > 0.0_f32 {
                        let scale = target_explicit / explicit_sum;
                        for (w_opt, _) in &mut specs {
                            if let Some(w) = w_opt {
                                *w *= scale;
                            }
                        }
                        explicit_sum = specs.iter().filter_map(|(w, _)| *w).sum();
                    }
                } else if unsized_count == 0 && explicit_sum > usable_w && explicit_sum > 0.0_f32 {
                    let scale = usable_w / explicit_sum;
                    for (w_opt, _) in &mut specs {
                        if let Some(w) = w_opt {
                            *w *= scale;
                        }
                    }
                }

                let default_col_w = if unsized_count > 0 {
                    ((usable_w - explicit_sum).max(60.0_f32)) / (unsized_count as f32)
                } else {
                    usable_w / (cells.len() as f32)
                };

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = cell_gap;
                    for (cell, (w_opt, is_empty)) in cells.iter().zip(specs.into_iter()) {
                        let col_w = w_opt.unwrap_or(default_col_w).max(20.0_f32);
                        if is_empty {
                            ui.allocate_exact_size(Vec2::new(col_w, 4.0_f32), Sense::hover());
                        } else {
                            let align_str = cell
                                .raw_prop_clean("align")
                                .or_else(|| row.raw_prop_clean("align"))
                                .unwrap_or_else(|| "left".into())
                                .to_ascii_lowercase();
                            let cell_align = match align_str.as_str() {
                                "center" => egui::Align::Center,
                                "right" => egui::Align::Max,
                                _ => egui::Align::Min,
                            };
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_w, 0.0_f32),
                                egui::Layout::top_down(cell_align),
                                |ui| {
                                    ui.set_width(col_w);
                                    ui.set_max_width(col_w);
                                    if cell_pad > 0.5_f32 {
                                        ui.add_space(cell_pad);
                                    }
                                    for txt in &cell.body_text {
                                        if !txt.trim().is_empty() {
                                            let bf =
                                                self.resolve_node_font(cell, &self.theme.font_body);
                                            ui.label(self.styled_text(
                                                txt,
                                                &bf,
                                                12.5_f32,
                                                self.theme.text_primary,
                                            ));
                                        }
                                    }
                                    if !cell.children.is_empty() {
                                        self.render_flow_children(
                                            ctx,
                                            ui,
                                            &cell.children,
                                            cell_align,
                                            false,
                                            time,
                                        );
                                    }
                                },
                            );
                        }
                    }
                });
                ui.add_space(4.0_f32);
            }
            return;
        }

        let table_outer_w = ui.available_width().max(80.0_f32);
        let table_inner_w = (table_outer_w - 18.0_f32).max(64.0_f32);
        let num_cols = rows
            .iter()
            .map(|(_, r)| r.children.len())
            .max()
            .unwrap_or(1)
            .max(1);
        let col_gap = 12.0_f32;
        let usable_cols_w =
            (table_inner_w - (num_cols.saturating_sub(1) as f32) * col_gap - 4.0_f32).max(60.0_f32);
        let mut col_weights = vec![6.0_f32; num_cols];
        for (_, row) in &rows {
            for (c_idx, cell) in row.children.iter().enumerate() {
                if c_idx < num_cols {
                    let chars = cell.plain_text().chars().count().clamp(4, 38) as f32;
                    if chars > col_weights[c_idx] {
                        col_weights[c_idx] = chars;
                    }
                }
            }
        }
        // Dampen extreme differences with `.sqrt()` so short columns stay crisp & wide columns wrap cleanly
        let damped_weights: Vec<f32> = col_weights.iter().map(|w| w.sqrt().max(2.0_f32)).collect();
        let weight_sum: f32 = damped_weights.iter().sum::<f32>().max(1.0_f32);
        let mut col_widths: Vec<f32> = damped_weights
            .iter()
            .map(|w| ((usable_cols_w * (*w / weight_sum)).floor()).max(52.0_f32))
            .collect();
        let sum_cw: f32 = col_widths.iter().sum();
        if sum_cw > usable_cols_w && sum_cw > 1.0_f32 {
            let scale = usable_cols_w / sum_cw;
            for cw in &mut col_widths {
                *cw = (*cw * scale).floor().max(24.0_f32);
            }
        }

        egui::Frame::none()
            .stroke(Stroke::new(1.0_f32, self.theme.border))
            .rounding(Rounding::same(6.0_f32))
            .inner_margin(egui::Margin::same(8.0_f32))
            .show(ui, |ui| {
                ui.set_width(table_inner_w);
                ui.set_max_width(table_inner_w);
                egui::ScrollArea::horizontal()
                    .id_salt(ui.next_auto_id())
                    .max_width(table_inner_w)
                    .show(ui, |ui| {
                        egui::Grid::new(ui.next_auto_id())
                            .striped(true)
                            .min_col_width(32.0_f32)
                            .spacing([col_gap, 8.0_f32])
                            .show(ui, |ui| {
                                for (is_header_row, row) in &rows {
                                    for (c_idx, cell) in row.children.iter().enumerate() {
                                        let is_th = *is_header_row || cell.kind == "th";
                                        let cw = col_widths
                                            .get(c_idx)
                                            .copied()
                                            .unwrap_or(80.0_f32);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(cw, 0.0_f32),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_width(cw);
                                                ui.set_max_width(cw);
                                                if is_th && cell.children.is_empty() {
                                                    let hf = self.resolve_node_font(
                                                        cell,
                                                        &self.theme.font_heading,
                                                    );
                                                    let c_txt = cell.plain_text();
                                                    self.render_selectable_label(
                                                        ctx,
                                                        ui,
                                                        egui::Label::new(
                                                            self.styled_text(
                                                                &c_txt,
                                                                &hf,
                                                                12.0_f32,
                                                                self.theme.accent,
                                                            )
                                                            .strong(),
                                                        )
                                                        .wrap_mode(TextWrapMode::Wrap),
                                                        &c_txt,
                                                    );
                                                } else if cell.children.is_empty() {
                                                    let bf = self.resolve_node_font(
                                                        cell,
                                                        &self.theme.font_body,
                                                    );
                                                    let c_txt = cell.plain_text();
                                                    self.render_selectable_label(
                                                        ctx,
                                                        ui,
                                                        egui::Label::new(self.styled_text(
                                                            &c_txt,
                                                            &bf,
                                                            12.0_f32,
                                                            self.theme.text_primary,
                                                        ))
                                                        .wrap_mode(TextWrapMode::Wrap),
                                                        &c_txt,
                                                    );
                                                } else {
                                                    self.render_flow_children(
                                                        ctx,
                                                        ui,
                                                        &cell.children,
                                                        egui::Align::Min,
                                                        false,
                                                        time,
                                                    );
                                                }
                                            },
                                        );
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    }

    fn render_input_control(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, node: &SmlNode) {
        let input_type = node
            .raw_prop_clean("type")
            .unwrap_or_else(|| "text".into())
            .to_ascii_lowercase();
        let key = node
            .raw_prop_clean("name")
            .or_else(|| node.raw_prop_clean("bind"))
            .or_else(|| node.raw_prop_clean("id"))
            .map(|k| {
                k.trim()
                    .strip_prefix("@state.")
                    .unwrap_or(k.trim())
                    .to_string()
            })
            .unwrap_or_else(|| format!("input_{}", input_type));
        let placeholder = node
            .raw_prop_clean("placeholder")
            .or_else(|| node.title.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Enter value…".to_string());
        let default_val = node.raw_prop_clean("value").unwrap_or_default();

        match input_type.as_str() {
            "hidden" => {
                self.state.entry(key).or_insert(default_val);
            }
            "checkbox" => {
                let cur = self
                    .state
                    .entry(key.clone())
                    .or_insert_with(|| {
                        if node.bool_prop("checked", false) {
                            "true".into()
                        } else {
                            "false".into()
                        }
                    })
                    .clone();
                let mut checked = cur == "true";
                let lbl = node
                    .raw_prop_clean("label")
                    .or_else(|| node.title.clone())
                    .unwrap_or_else(|| key.clone());
                if ui.checkbox(&mut checked, lbl).changed() {
                    self.state
                        .insert(key, if checked { "true".into() } else { "false".into() });
                }
            }
            "radio" => {
                let radio_val = if default_val.is_empty() {
                    "on".to_string()
                } else {
                    default_val
                };
                let cur = self.state.get(&key).cloned().unwrap_or_default();
                let lbl = node
                    .raw_prop_clean("label")
                    .or_else(|| node.title.clone())
                    .unwrap_or_else(|| radio_val.clone());
                if ui.radio(cur == radio_val, lbl).clicked() {
                    self.state.insert(key, radio_val);
                }
            }
            "range" => {
                let min = node.f32_prop("min").unwrap_or(0.0);
                let max = node.f32_prop("max").unwrap_or(100.0);
                let cur_str = self
                    .state
                    .entry(key.clone())
                    .or_insert_with(|| min.to_string())
                    .clone();
                let mut val = cur_str.parse::<f32>().unwrap_or(min);
                let avail_slider = ui.available_width().max(96.0_f32);
                let prev_slider_w = ui.spacing().slider_width;
                ui.spacing_mut().slider_width =
                    (avail_slider - 72.0_f32).clamp(44.0_f32, 260.0_f32);
                let changed = ui.add(egui::Slider::new(&mut val, min..=max)).changed();
                ui.spacing_mut().slider_width = prev_slider_w;
                if changed {
                    self.state.insert(key, format!("{:.0}", val));
                }
            }
            "number" => {
                let cur_str = self
                    .state
                    .entry(key.clone())
                    .or_insert_with(|| {
                        if default_val.is_empty() {
                            "0".into()
                        } else {
                            default_val
                        }
                    })
                    .clone();
                let mut val = cur_str.parse::<f64>().unwrap_or(0.0);
                if ui.add(egui::DragValue::new(&mut val)).changed() {
                    self.state.insert(key, format!("{}", val));
                }
            }
            "color" => {
                let cur_str = self
                    .state
                    .entry(key.clone())
                    .or_insert_with(|| "#d4af37".into())
                    .clone();
                let mut c = parse_sml_color(&cur_str, self.theme.accent);
                if ui.color_edit_button_srgba(&mut c).changed() {
                    self.state
                        .insert(key, format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()));
                }
            }
            "file" => {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.dialog_queue.is_busy(),
                            egui::Button::new("📂 Choose File…"),
                        )
                        .clicked()
                    {
                        let state_key = key.clone();
                        let dir = self.current_base_dir.clone();
                        self.dialog_queue
                            .spawn_dialog(Some(ctx.clone()), move || {
                                rfd::FileDialog::new()
                                    .set_directory(&dir)
                                    .pick_file()
                                    .map(|path| BrowserDialogOutcome::FormFileInput {
                                        state_key,
                                        path,
                                    })
                            });
                    }
                    let chosen = self
                        .state
                        .get(&key)
                        .map(|s| s.as_str())
                        .unwrap_or("No file selected");
                    ui.label(self.styled_text(
                        chosen,
                        &self.theme.font_mono,
                        11.5,
                        self.theme.text_muted,
                    ));
                });
            }
            "submit" | "reset" | "button" => {
                let lbl = if !default_val.is_empty() {
                    default_val.clone()
                } else {
                    node.title.clone().unwrap_or_else(|| match input_type.as_str() {
                        "submit" => "Submit".into(),
                        "reset" => "Reset".into(),
                        _ => "Button".into(),
                    })
                };
                let font = self.resolve_node_font(node, &self.theme.font_body);
                let (default_fill, default_border_col, default_fg) = if self.theme.is_dark {
                    (
                        Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                        self.theme.border,
                        self.theme.text_primary,
                    )
                } else {
                    (
                        Color32::from_rgb(248, 249, 250),
                        Color32::from_rgb(218, 220, 224),
                        Color32::from_rgb(60, 64, 67),
                    )
                };
                let is_state_active = self.node_matches_active_state(node)
                    || node.bool_prop("active", false)
                    || node.bool_prop("selected", false);
                let mut btn_fill = node
                    .attr_or_prop("background")
                    .map(|b| parse_sml_color(b, default_fill))
                    .unwrap_or(default_fill);
                if is_state_active {
                    if let Some(act_bg) = node
                        .attr_or_prop("active_background")
                        .or_else(|| node.attr_or_prop("selected_background"))
                    {
                        btn_fill = parse_sml_color(act_bg, btn_fill);
                    }
                }
                let mut btn_fg = if let Some(c) = node.attr_or_prop("color") {
                    parse_sml_color(c, default_fg)
                } else {
                    Self::ensure_readable_fg(default_fg, btn_fill)
                };
                if is_state_active {
                    if let Some(act_fg) = node
                        .attr_or_prop("active_color")
                        .or_else(|| node.attr_or_prop("selected_color"))
                    {
                        btn_fg = parse_sml_color(act_fg, btn_fg);
                    }
                }
                let border_w = node.f32_prop("border_width").unwrap_or(1.0_f32);
                let border_col = node
                    .attr_or_prop("border_color")
                    .map(|c| parse_sml_color(c, default_border_col))
                    .unwrap_or(default_border_col);
                let radius = node.f32_prop("radius").unwrap_or(6.0_f32).clamp(0.0_f32, 32.0_f32);
                let btn_size = node.f32_prop("size").unwrap_or(13.0_f32);
                let resp = self.render_rollover_button(
                    ctx,
                    ui,
                    Some(node),
                    &lbl,
                    &font,
                    btn_size,
                    false,
                    btn_fill,
                    btn_fg,
                    border_w,
                    border_col,
                    radius,
                    Vec2::new(0.0_f32, 32.0_f32),
                );
                if resp.clicked() {
                    if input_type == "submit" {
                        let submit_kv = node.raw_prop_clean("name").map(|n| (n, lbl.clone()));
                        if !self.submit_active_form(submit_kv) {
                            self.trigger_button_action(node);
                        }
                    } else {
                        self.trigger_button_action(node);
                    }
                }
            }
            "password" => {
                let avail_w = (ui.available_width() - 24.0_f32).max(60.0_f32);
                let desired_w = node.f32_prop("width").unwrap_or(260.0_f32).min(avail_w);
                let enter_before = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can_back = self.history_pos > 0;
                let can_fwd = self.history_pos + 1 < self.history.len();
                let resp = {
                    let val_ref = self.state.entry(key).or_insert(default_val);
                    let r = ui.add(
                        egui::TextEdit::singleline(val_ref)
                            .password(true)
                            .hint_text(placeholder)
                            .desired_width(desired_w)
                            .margin(egui::Margin::symmetric(10.0_f32, 7.0_f32)),
                    );
                    Self::attach_text_context_menu(
                        ctx,
                        &r,
                        val_ref,
                        true,
                        can_back,
                        can_fwd,
                        &mut self.pending_page_ctx_action,
                    );
                    r
                };
                let enter_submitted = (resp.lost_focus() || resp.has_focus())
                    && (enter_before || ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if enter_submitted {
                    let _ = self.submit_active_form(None);
                }
            }
            _ => {
                let is_search_pill = input_type == "search" || key == "q";
                let avail_w = (ui.available_width() - 24.0_f32).max(60.0_f32);
                let desired_w = node
                    .f32_prop("width")
                    .or_else(|| {
                        node.f32_prop("char_size")
                            .map(|sz| (sz * 7.8_f32).clamp(140.0_f32, 520.0_f32))
                    })
                    .unwrap_or_else(|| if is_search_pill { 500.0_f32 } else { 280.0_f32 })
                    .min(avail_w);
                let enter_before = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can_back = self.history_pos > 0;
                let can_fwd = self.history_pos + 1 < self.history.len();
                let resp = if is_search_pill {
                    let pill_fill = if self.theme.is_dark {
                        Color32::from_rgb(32, 33, 36)
                    } else {
                        Color32::WHITE
                    };
                    let pill_border = if self.theme.is_dark {
                        Color32::from_rgb(95, 99, 104)
                    } else {
                        Color32::from_rgb(223, 225, 229)
                    };
                    let hint_str = if placeholder.is_empty() {
                        "Search…".to_string()
                    } else {
                        placeholder
                    };
                    let val_ref = self.state.entry(key).or_insert(default_val);
                    let mut inner_resp: Option<egui::Response> = None;
                    egui::Frame::none()
                        .fill(pill_fill)
                        .stroke(Stroke::new(1.0_f32, pill_border))
                        .rounding(Rounding::same(22.0_f32))
                        .inner_margin(egui::Margin::symmetric(14.0_f32, 8.0_f32))
                        .shadow(egui::epaint::Shadow {
                            offset: Vec2::new(0.0, 1.0),
                            blur: 4.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(18),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("🔍")
                                        .size(14.0_f32)
                                        .color(self.theme.text_muted),
                                );
                                let text_w = (desired_w - 56.0_f32).max(80.0_f32);
                                let r = ui.add(
                                    egui::TextEdit::singleline(val_ref)
                                        .frame(false)
                                        .hint_text(hint_str)
                                        .desired_width(text_w)
                                        .margin(egui::Margin::symmetric(4.0_f32, 2.0_f32)),
                                );
                                Self::attach_text_context_menu(
                                    ctx,
                                    &r,
                                    val_ref,
                                    true,
                                    can_back,
                                    can_fwd,
                                    &mut self.pending_page_ctx_action,
                                );
                                inner_resp = Some(r);
                            });
                        });
                    inner_resp.unwrap()
                } else {
                    let val_ref = self.state.entry(key).or_insert(default_val);
                    let r = ui.add(
                        egui::TextEdit::singleline(val_ref)
                            .hint_text(placeholder)
                            .desired_width(desired_w)
                            .margin(egui::Margin::symmetric(10.0_f32, 7.0_f32)),
                    );
                    Self::attach_text_context_menu(
                        ctx,
                        &r,
                        val_ref,
                        true,
                        can_back,
                        can_fwd,
                        &mut self.pending_page_ctx_action,
                    );
                    r
                };
                if let Some(tip) = node.raw_prop_clean("title") {
                    if !tip.is_empty() {
                        resp.clone().on_hover_text(tip);
                    }
                }
                let enter_submitted = (resp.lost_focus() || resp.has_focus())
                    && (enter_before || ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if enter_submitted {
                    let _ = self.submit_active_form(None);
                }
            }
        }
    }

    fn render_audio_deck(
        &mut self,
        ui: &mut egui::Ui,
        node: &SmlNode,
        time: f64,
        inner_w: f32,
    ) {
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);

        if let Some(title) = &node.title {
            ui.label(
                self.styled_text(
                    format!("🎵  {}", title),
                    &hf,
                    16.0_f32,
                    self.theme.text_primary,
                )
                .strong(),
            );
        }
        ui.add_space(6.0_f32);

        let (viz_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 34.0_f32), Sense::hover());
        let painter = ui.painter_at(viz_rect);
        painter.rect_filled(viz_rect, 6.0, Color32::from_rgb(12, 15, 22));
        let bars = 36usize;
        let bar_w = (viz_rect.width() / bars as f32) - 2.0;
        for i in 0..bars {
            let phase = if self.is_playing {
                time as f32 * 4.5
            } else {
                0.4
            };
            let amp = if self.is_playing {
                ((i as f32 * 0.45 + phase).sin().abs() * 0.75 + 0.18).clamp(0.15, 0.95)
            } else {
                0.20 + (i as f32 * 0.3).sin().abs() * 0.15
            };
            let bh = viz_rect.height() * amp;
            let x = viz_rect.left() + i as f32 * (bar_w + 2.0) + 2.0;
            let bar = Rect::from_min_max(
                Pos2::new(x, viz_rect.bottom() - bh),
                Pos2::new(x + bar_w.max(2.0), viz_rect.bottom() - 2.0),
            );
            painter.rect_filled(bar, 2.0, self.theme.accent);
        }

        ui.add_space(8.0_f32);
        let row_w = (inner_w - 4.0_f32).max(60.0_f32);
        let track_txt_w = (row_w - 42.0_f32).max(40.0_f32);
        for track in node.children.iter().filter(|c| c.kind == "track") {
            let track_title = track.title.as_deref().unwrap_or("Track");
            let track_src = track.clean_prop("src").unwrap_or_default();
            let is_current = self.active_track_title == track_title;
            ui.horizontal_top(|ui| {
                ui.set_max_width(row_w);
                if ui
                    .button(if is_current && self.is_playing {
                        "⏸"
                    } else {
                        "▶"
                    })
                    .clicked()
                {
                    self.toggle_track(track_title, &track_src);
                }
                ui.allocate_ui_with_layout(
                    Vec2::new(track_txt_w, 0.0_f32),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(track_txt_w);
                        ui.set_max_width(track_txt_w);
                        let col = if is_current {
                            self.theme.accent
                        } else {
                            self.theme.text_primary
                        };
                        ui.add(
                            egui::Label::new(
                                self.styled_text(track_title, &bf, 13.5, col).strong(),
                            )
                            .wrap_mode(TextWrapMode::Wrap),
                        );
                        if let Some(notes) = track.raw_prop_clean("notes") {
                            ui.add(
                                egui::Label::new(self.styled_text(
                                    notes,
                                    &bf,
                                    11.5_f32,
                                    self.theme.text_muted,
                                ))
                                .wrap_mode(TextWrapMode::Wrap),
                            );
                        }
                    },
                );
            });
            ui.add_space(6.0_f32);
        }
    }

    fn render_gallery(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        inner_w: f32,
    ) {
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);

        let base_sz = node.f32_prop("size").unwrap_or(12.5_f32);
        let title_sz = node
            .f32_prop("heading_size")
            .unwrap_or_else(|| node.f32_prop("size").unwrap_or(16.0_f32));
        if let Some(title) = &node.title {
            let g_title = format!("🖼  {}", title);
            self.render_selectable_label(
                ctx,
                ui,
                egui::Label::new(
                    self.styled_node_text(
                        node,
                        &g_title,
                        &hf,
                        title_sz,
                        self.theme.text_primary,
                    )
                    .strong(),
                ),
                title,
            );
            ui.add_space(8.0_f32);
        }
        let items: Vec<SmlNode> = node
            .children
            .iter()
            .filter(|c| c.kind == "item")
            .cloned()
            .collect();
        let req_cols = node
            .attr_or_prop("columns")
            .and_then(|c| c.trim().parse::<usize>().ok())
            .unwrap_or(3)
            .max(1);
        let cols = if inner_w < 420.0_f32 {
            1
        } else if inner_w < 680.0_f32 {
            req_cols.min(2)
        } else {
            req_cols
        };
        let col_gap = node.f32_prop("gap").unwrap_or(10.0_f32).clamp(2.0_f32, 64.0_f32);
        let card_outer_w =
            (((inner_w - (cols as f32 - 1.0) * col_gap) / cols as f32).floor()).max(72.0_f32);
        let card_inner_w = (card_outer_w - 22.0_f32).max(48.0_f32);

        for row_items in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                for item in row_items {
                    ui.allocate_ui_with_layout(
                        Vec2::new(card_outer_w, 0.0_f32),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            egui::Frame::none()
                                .fill(Color32::from_rgb(14, 17, 24))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                                ))
                                .rounding(Rounding::same(8.0_f32))
                                .inner_margin(egui::Margin::same(10.0_f32))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        let is_split = item
                                            .raw_prop_clean("mode")
                                            .map(|m| m.eq_ignore_ascii_case("split_compare"))
                                            .unwrap_or(false)
                                            || (item.clean_prop("before").is_some()
                                                && item.clean_prop("after").is_some());
                                        let item_full_res = item.bool_prop("full_resolution", false)
                                            || node.bool_prop("full_resolution", false);
                                        let now_t = ctx.input(|i| i.time);
                                        let primary_src = if is_split {
                                            item.clean_prop("before")
                                                .or_else(|| item.clean_prop("after"))
                                                .or_else(|| item.clean_prop("src"))
                                        } else {
                                            item.clean_prop("src")
                                                .or_else(|| item.clean_prop("after"))
                                                .or_else(|| item.clean_prop("before"))
                                        };
                                        let primary_tex = primary_src.as_deref().and_then(|s| {
                                            self.request_or_get_animated_gif_frame(ctx, s, now_t)
                                                .or_else(|| {
                                                    self.request_or_get_texture_with_mode(
                                                        ctx,
                                                        s,
                                                        item_full_res,
                                                    )
                                                })
                                        });
                                        let native_aspect = primary_tex.as_ref().and_then(|t| {
                                            let sz = t.size_vec2();
                                            (sz.y > 0.0).then_some(sz.x / sz.y)
                                        });
                                        let (pic_w, art_h) =
                                            crate::parser::compute_gallery_item_picture_size(
                                                node,
                                                item,
                                                card_inner_w,
                                                1.0,
                                                native_aspect,
                                            );
                                        let (slot_rect, art_resp) = ui.allocate_exact_size(
                                            Vec2::new(card_inner_w, art_h),
                                            if is_split {
                                                Sense::click_and_drag()
                                            } else {
                                                Sense::hover()
                                            },
                                        );
                                        let x_pad = ((card_inner_w - pic_w).max(0.0_f32)) * 0.5_f32;
                                        let art_rect = Rect::from_min_size(
                                            Pos2::new(slot_rect.min.x + x_pad, slot_rect.min.y),
                                            Vec2::new(pic_w, art_h),
                                        );
                                        if is_split {
                                            if art_resp.hovered() || art_resp.dragged() {
                                                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                            }
                                            if (art_resp.dragged() || art_resp.clicked())
                                                && art_rect.width() > 4.0_f32
                                            {
                                                if let Some(pos) = art_resp.interact_pointer_pos() {
                                                    self.compare_slider = ((pos.x - art_rect.left())
                                                        / art_rect.width())
                                                        .clamp(0.0_f32, 1.0_f32);
                                                }
                                            }
                                            let before_src = item
                                                .clean_prop("before")
                                                .or_else(|| item.clean_prop("src"));
                                            let after_src = item
                                                .clean_prop("after")
                                                .or_else(|| item.clean_prop("src"));
                                            let before_tex = before_src.as_deref().and_then(|s| {
                                                self.request_or_get_animated_gif_frame(ctx, s, now_t)
                                                    .or_else(|| {
                                                        self.request_or_get_texture_with_mode(
                                                            ctx,
                                                            s,
                                                            item_full_res,
                                                        )
                                                    })
                                            });
                                            let after_tex = after_src.as_deref().and_then(|s| {
                                                self.request_or_get_animated_gif_frame(ctx, s, now_t)
                                                    .or_else(|| {
                                                        self.request_or_get_texture_with_mode(
                                                            ctx,
                                                            s,
                                                            item_full_res,
                                                        )
                                                    })
                                            });
                                            let frac = self.compare_slider.clamp(0.0_f32, 1.0_f32);
                                            let split_x = art_rect.left() + art_rect.width() * frac;
                                            let left_rect = Rect::from_min_max(
                                                art_rect.min,
                                                Pos2::new(split_x, art_rect.max.y),
                                            );
                                            let right_rect = Rect::from_min_max(
                                                Pos2::new(split_x, art_rect.min.y),
                                                art_rect.max,
                                            );
                                            // Paint 'after' across full rect (or right side) and 'before' on left side [0..frac]
                                            if let Some(ref atex) = after_tex {
                                                if right_rect.width() > 0.5_f32 {
                                                    ui.painter().image(
                                                        atex.id(),
                                                        right_rect,
                                                        Rect::from_min_max(
                                                            Pos2::new(frac, 0.0_f32),
                                                            Pos2::new(1.0_f32, 1.0_f32),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                }
                                            } else {
                                                ui.painter().rect_filled(
                                                    right_rect,
                                                    6.0_f32,
                                                    Color32::from_rgb(36, 44, 62),
                                                );
                                            }
                                            if let Some(ref btex) = before_tex {
                                                if left_rect.width() > 0.5_f32 {
                                                    ui.painter().image(
                                                        btex.id(),
                                                        left_rect,
                                                        Rect::from_min_max(
                                                            Pos2::ZERO,
                                                            Pos2::new(frac, 1.0_f32),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                }
                                            } else {
                                                ui.painter().rect_filled(
                                                    left_rect,
                                                    6.0_f32,
                                                    Color32::from_rgb(24, 28, 38),
                                                );
                                            }
                                            // Draw crisp glowing divider bar + circular grab handle at `split_x`
                                            ui.painter().line_segment(
                                                [
                                                    Pos2::new(split_x, art_rect.top()),
                                                    Pos2::new(split_x, art_rect.bottom()),
                                                ],
                                                Stroke::new(2.2_f32, self.theme.accent),
                                            );
                                            let handle_c = Pos2::new(split_x, art_rect.center().y);
                                            ui.painter().circle_filled(
                                                handle_c,
                                                10.0_f32,
                                                Color32::from_rgba_unmultiplied(11, 15, 25, 225),
                                            );
                                            ui.painter().circle_stroke(
                                                handle_c,
                                                10.0_f32,
                                                Stroke::new(1.8_f32, self.theme.accent),
                                            );
                                            ui.painter().text(
                                                handle_c,
                                                egui::Align2::CENTER_CENTER,
                                                "↔",
                                                resolve_font_id("system-ui", 11.0_f32),
                                                Color32::WHITE,
                                            );
                                        } else {
                                            let fit_mode = item
                                                .raw_prop_clean("fit")
                                                .or_else(|| node.raw_prop_clean("fit"))
                                                .unwrap_or_else(|| "cover".into());
                                            if let Some(tex) = primary_tex {
                                                let tex_sz = tex.size_vec2();
                                                let tex_aspect =
                                                    (tex_sz.x / tex_sz.y.max(1.0_f32)).max(0.01_f32);
                                                let box_aspect = (art_rect.width()
                                                    / art_rect.height().max(1.0_f32))
                                                .max(0.01_f32);
                                                if fit_mode.eq_ignore_ascii_case("contain") {
                                                    ui.painter().rect_filled(
                                                        art_rect,
                                                        6.0_f32,
                                                        Color32::from_rgb(16, 20, 29),
                                                    );
                                                    let (draw_w, draw_h) =
                                                        if tex_aspect > box_aspect {
                                                            (
                                                                art_rect.width(),
                                                                (art_rect.width() / tex_aspect)
                                                                    .min(art_rect.height()),
                                                            )
                                                        } else {
                                                            (
                                                                (art_rect.height() * tex_aspect)
                                                                    .min(art_rect.width()),
                                                                art_rect.height(),
                                                            )
                                                        };
                                                    let draw_rect = Rect::from_center_size(
                                                        art_rect.center(),
                                                        Vec2::new(draw_w, draw_h),
                                                    );
                                                    ui.painter().image(
                                                        tex.id(),
                                                        draw_rect,
                                                        Rect::from_min_max(
                                                            Pos2::ZERO,
                                                            Pos2::new(1.0, 1.0),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                } else if fit_mode.eq_ignore_ascii_case("fill")
                                                    || fit_mode.eq_ignore_ascii_case("stretch")
                                                {
                                                    ui.painter().image(
                                                        tex.id(),
                                                        art_rect,
                                                        Rect::from_min_max(
                                                            Pos2::ZERO,
                                                            Pos2::new(1.0, 1.0),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                } else {
                                                    let uv = if (tex_aspect - box_aspect).abs()
                                                        < 0.01_f32
                                                    {
                                                        Rect::from_min_max(
                                                            Pos2::ZERO,
                                                            Pos2::new(1.0, 1.0),
                                                        )
                                                    } else if tex_aspect > box_aspect {
                                                        let vis_w = (box_aspect / tex_aspect)
                                                            .clamp(0.05_f32, 1.0_f32);
                                                        let u0 = (1.0_f32 - vis_w) * 0.5_f32;
                                                        Rect::from_min_max(
                                                            Pos2::new(u0, 0.0_f32),
                                                            Pos2::new(u0 + vis_w, 1.0_f32),
                                                        )
                                                    } else {
                                                        let vis_h = (tex_aspect / box_aspect)
                                                            .clamp(0.05_f32, 1.0_f32);
                                                        let v0 = (1.0_f32 - vis_h) * 0.5_f32;
                                                        Rect::from_min_max(
                                                            Pos2::new(0.0_f32, v0),
                                                            Pos2::new(1.0_f32, v0 + vis_h),
                                                        )
                                                    };
                                                    ui.painter().image(
                                                        tex.id(),
                                                        art_rect,
                                                        uv,
                                                        Color32::WHITE,
                                                    );
                                                }
                                            } else if primary_src.is_some() {
                                                ui.painter().rect_filled(
                                                    art_rect,
                                                    6.0_f32,
                                                    Color32::from_rgb(24, 28, 38),
                                                );
                                            }
                                        }
                                        if is_split {
                                            ui.add_space(4.0);
                                            let prev_sw = ui.spacing().slider_width;
                                            ui.spacing_mut().slider_width =
                                                (card_inner_w - 8.0_f32).clamp(40.0_f32, 220.0_f32);
                                            ui.add(
                                                egui::Slider::new(
                                                    &mut self.compare_slider,
                                                    0.0..=1.0,
                                                )
                                                .show_value(false),
                                            );
                                            ui.spacing_mut().slider_width = prev_sw;
                                        }
                                        let item_hf = self.resolve_node_font(item, &hf);
                                        let item_bf = self.resolve_node_font(item, &bf);
                                        let item_sz = item.f32_prop("size").unwrap_or(base_sz);
                                        let item_col = item
                                            .attr_or_prop("color")
                                            .map(|c| parse_sml_color(c, self.theme.text_primary))
                                            .unwrap_or(self.theme.text_primary);
                                        let item_indent = item
                                            .f32_prop("indent")
                                            .or_else(|| node.f32_prop("indent"))
                                            .unwrap_or(0.0_f32)
                                            .clamp(0.0_f32, (card_inner_w * 0.6_f32).max(0.0_f32));
                                        let item_margin_y = item
                                            .f32_prop("margin_y")
                                            .or_else(|| node.f32_prop("margin_y"))
                                            .unwrap_or(0.0_f32)
                                            .clamp(0.0_f32, 48.0_f32);
                                        let item_wrap = if item.bool_prop("wrap", node.bool_prop("wrap", true)) {
                                            TextWrapMode::Wrap
                                        } else {
                                            TextWrapMode::Truncate
                                        };
                                        let item_align = match item
                                            .raw_prop_clean("align")
                                            .or_else(|| node.raw_prop_clean("align"))
                                            .unwrap_or_else(|| "left".into())
                                            .to_ascii_lowercase()
                                            .as_str()
                                        {
                                            "center" => egui::Align::Center,
                                            "right" => egui::Align::Max,
                                            _ => egui::Align::Min,
                                        };
                                        let show_bullets = item.bool_prop("bullets", node.bool_prop("bullets", false));
                                        ui.add_space(6.0_f32 + item_margin_y * 0.5_f32);
                                        let text_col_w = (card_inner_w - item_indent).max(32.0_f32);
                                        ui.horizontal_top(|ui| {
                                            if item_indent > 0.5_f32 {
                                                ui.add_space(item_indent);
                                            }
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(text_col_w, 0.0_f32),
                                                egui::Layout::top_down(item_align),
                                                |ui| {
                                                    ui.set_width(text_col_w);
                                                    ui.set_max_width(text_col_w);
                                                    if let Some(t) = &item.title {
                                                        self.render_selectable_label(
                                                            ctx,
                                                            ui,
                                                            egui::Label::new(
                                                                self.styled_node_text(
                                                                    item,
                                                                    t,
                                                                    &item_hf,
                                                                    item_sz,
                                                                    item_col,
                                                                )
                                                                .strong(),
                                                            )
                                                            .wrap_mode(item_wrap),
                                                            t,
                                                        );
                                                    }
                                                    if let Some(caption) = item.raw_prop_clean("caption") {
                                                        ui.add_space(2.0_f32 + item_margin_y * 0.25_f32);
                                                        let cap_sz = (item_sz * 0.88_f32).max(10.0_f32);
                                                        self.render_selectable_label(
                                                            ctx,
                                                            ui,
                                                            egui::Label::new(self.styled_node_text(
                                                                item,
                                                                &caption,
                                                                &item_bf,
                                                                cap_sz,
                                                                self.theme.text_muted,
                                                            ))
                                                            .wrap_mode(item_wrap),
                                                            &caption,
                                                        );
                                                    }
                                                    for txt in &item.body_text {
                                                        if !txt.trim().is_empty() {
                                                            ui.add_space(2.0_f32 + item_margin_y * 0.25_f32);
                                                            let disp = if show_bullets && !txt.trim_start().starts_with('•') {
                                                                format!("•  {}", txt)
                                                            } else {
                                                                txt.clone()
                                                            };
                                                            self.render_selectable_label(
                                                                ctx,
                                                                ui,
                                                                egui::Label::new(self.styled_node_text(
                                                                    item,
                                                                    &disp,
                                                                    &item_bf,
                                                                    (item_sz * 0.92_f32).max(10.5_f32),
                                                                    item_col,
                                                                ))
                                                                .wrap_mode(item_wrap),
                                                                &disp,
                                                            );
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });
                                });
                        },
                    );
                }
            });
            ui.add_space(col_gap);
        }
    }

    fn render_portals(&mut self, ui: &mut egui::Ui, node: &SmlNode, inner_w: f32) {
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);

        if let Some(title) = &node.title {
            ui.label(
                self.styled_text(
                    format!("🌐  {}", title),
                    &hf,
                    15.0_f32,
                    self.theme.text_primary,
                )
                .strong(),
            );
            ui.add_space(8.0_f32);
        }
        let portals: Vec<SmlNode> = node
            .children
            .iter()
            .filter(|c| c.kind == "portal")
            .cloned()
            .collect();
        let req_cols = node
            .attr_or_prop("columns")
            .and_then(|c| c.trim().parse::<usize>().ok())
            .unwrap_or(3)
            .max(1);
        let cols = if inner_w < 380.0_f32 {
            1
        } else if inner_w < 620.0_f32 {
            req_cols.min(2)
        } else {
            req_cols
        };
        let col_gap = 10.0_f32;
        let card_outer_w = ((inner_w - (cols as f32 - 1.0) * col_gap) / cols as f32).max(70.0_f32);
        // Subtract 20px inner margins (10px * 2) + 2px stroke (1px * 2) = 22px
        let card_inner_w = (card_outer_w - 22.0_f32).max(45.0_f32);
        let mut jump_target: Option<String> = None;

        for row_portals in portals.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                for portal in row_portals {
                    let p_title = portal.title.as_deref().unwrap_or("Portal");
                    let target = portal
                        .clean_prop("target")
                        .unwrap_or_else(|| "space://saxon.studio/index.space".into());
                    ui.allocate_ui_with_layout(
                        Vec2::new(card_outer_w, 0.0_f32),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(card_outer_w);
                            egui::Frame::none()
                                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 8))
                                .stroke(Stroke::new(1.0_f32, self.theme.border))
                                .rounding(Rounding::same(8.0_f32))
                                .inner_margin(egui::Margin::same(10.0_f32))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        ui.add(
                                            egui::Label::new(
                                                self.styled_text(
                                                    p_title,
                                                    &hf,
                                                    12.5_f32,
                                                    self.theme.accent,
                                                )
                                                .strong(),
                                            )
                                            .wrap_mode(egui::TextWrapMode::Wrap),
                                        );
                                        if let Some(badge) = portal.raw_prop_clean("badge") {
                                            ui.add(
                                                egui::Label::new(self.styled_text(
                                                    badge,
                                                    &bf,
                                                    11.0_f32,
                                                    self.theme.text_muted,
                                                ))
                                                .wrap_mode(egui::TextWrapMode::Wrap),
                                            );
                                        }
                                        ui.add_space(6.0_f32);
                                        let enter_resp = ui.button("Enter →");
                                        if enter_resp.clicked() {
                                            jump_target = Some(target.clone());
                                        }
                                        let portal_target_menu = target.clone();
                                        enter_resp.context_menu(|ui| {
                                            if ui.button(format!("➕ {}", i18n::tr("Open Link in New Tab"))).clicked() {
                                                self.pending_ctx_actions.push(
                                                    DeferredUiAction::OpenLinkInNewTab(
                                                        portal_target_menu.clone(),
                                                    ),
                                                );
                                                ui.close_menu();
                                            }
                                            if ui.button(format!("🔗 {}", i18n::tr("Open Link"))).clicked() {
                                                self.pending_ctx_actions.push(
                                                    DeferredUiAction::Navigate(
                                                        portal_target_menu.clone(),
                                                    ),
                                                );
                                                ui.close_menu();
                                            }
                                        });
                                    });
                                });
                        },
                    );
                }
            });
            ui.add_space(col_gap);
        }
        if let Some(target) = jump_target {
            self.navigate_to(&target);
        }
    }

    fn render_guestbook(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        inner_w: f32,
    ) {
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);

        ui.label(
            self.styled_text("VISITOR REGISTER", &hf, 13.5_f32, self.theme.text_primary)
                .strong(),
        );
        ui.add_space(6.0_f32);
        let gb_row_w = (inner_w - 8.0_f32).max(60.0_f32);
        for entry in &self.guestbook_entries {
            ui.horizontal_wrapped(|ui| {
                ui.set_width(gb_row_w);
                ui.set_max_width(gb_row_w);
                ui.label(
                    self.styled_text(&entry.author, &bf, 11.5_f32, self.theme.accent)
                        .strong(),
                );
                ui.add(
                    egui::Label::new(self.styled_text(
                        &entry.message,
                        &bf,
                        11.5_f32,
                        self.theme.text_primary,
                    ))
                    .wrap_mode(TextWrapMode::Wrap),
                );
                ui.label(self.styled_text(
                    format!("({})", entry.timestamp),
                    &bf,
                    10.0_f32,
                    self.theme.text_muted,
                ));
            });
            ui.add_space(4.0_f32);
        }
        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            ui.set_max_width(inner_w);
            let enter_before = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let can_back = self.history_pos > 0;
            let can_fwd = self.history_pos + 1 < self.history.len();
            let msg_resp = ui.add(
                egui::TextEdit::singleline(&mut self.new_guestbook_msg)
                    .hint_text("Sign guestbook…")
                    .desired_width((inner_w - 78.0_f32).max(56.0_f32)),
            );
            Self::attach_text_context_menu(
                ctx,
                &msg_resp,
                &mut self.new_guestbook_msg,
                true,
                can_back,
                can_fwd,
                &mut self.pending_page_ctx_action,
            );
            let submit_enter = (msg_resp.lost_focus() || msg_resp.has_focus()) && enter_before;
            if (ui.button("Post").clicked() || submit_enter)
                && !self.new_guestbook_msg.trim().is_empty()
            {
                let clean_msg = self.new_guestbook_msg.trim().to_string();
                let author = self.new_guestbook_author.clone();
                self.guestbook_entries.push(GuestbookEntry {
                    author: author.clone(),
                    message: clean_msg.clone(),
                    timestamp: "Now".into(),
                });
                self.new_guestbook_msg.clear();
                if let Some(mesh_dom) = extract_mesh_domain_from_url(&self.address_bar) {
                    let is_builtin_local = matches!(
                        self.address_bar.as_str(),
                        "space://home.space"
                            | "space://home.space/"
                            | "space://internet2.space"
                            | "space://internet2.space/"
                            | "space://conservatory.space"
                            | "space://conservatory.space/"
                    ) && self.dns_node.get_peer_record(&mesh_dom).is_none();
                    if !is_builtin_local
                        && (self.dns_node.resolve(&mesh_dom).is_err()
                            || matches!(
                                self.current_mesh_status(),
                                MeshStatus::OfflineQueued | MeshStatus::ServingMirror
                            ))
                    {
                        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
                        let payload = format!(
                            "{{\"type\":\"guestbook\",\"author\":\"{}\",\"message\":\"{}\"}}",
                            esc(&author),
                            esc(&clean_msg)
                        );
                        let _ =
                            self.submit_to_mesh_or_queue(&mesh_dom, "/guestbook", payload.as_bytes());
                    } else {
                        self.status_toast = "✍ Signed Visitor Register!".into();
                    }
                } else {
                    self.status_toast = "✍ Signed Visitor Register!".into();
                }
            }
        });
    }

    fn parse_hotspot_fraction(node: &SmlNode, key_a: &str, key_b: &str, default_pct: f32) -> f32 {
        let raw = node
            .raw_prop_clean(key_a)
            .or_else(|| node.raw_prop_clean(key_b));
        if let Some(s) = raw {
            let trimmed = s.trim();
            let had_pct = trimmed.ends_with('%');
            let num_str = trimmed
                .trim_end_matches('%')
                .trim_end_matches("px")
                .trim();
            if let Ok(v) = num_str.parse::<f32>() {
                if had_pct || v > 1.0_f32 {
                    return (v / 100.0_f32).clamp(0.0_f32, 1.0_f32);
                } else {
                    return v.clamp(0.0_f32, 1.0_f32);
                }
            }
        }
        (default_pct / 100.0_f32).clamp(0.0_f32, 1.0_f32)
    }

    fn render_image_map(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        node: &SmlNode,
        outer_w: f32,
        inner_w: f32,
        time: f64,
    ) {
        let frameless = node.bool_prop("frameless", false);
        let hf = self.resolve_node_font(node, &self.theme.font_heading);
        let bf = self.resolve_node_font(node, &self.theme.font_body);
        let mf = self.theme.font_mono.clone();
        let raw_src = node.clean_prop("src").unwrap_or_default();
        let full_res = node.bool_prop("full_resolution", true);
        let radius = node
            .f32_prop("radius")
            .unwrap_or(10.0_f32)
            .clamp(0.0_f32, 36.0_f32);
        let overlay_state_key = node
            .raw_prop_clean("overlay_state")
            .unwrap_or_else(|| "show_bridge_map_areas".into());
        let default_show_overlays = node.bool_prop("show_overlays", false);
        let show_overlays = self
            .state
            .get(&overlay_state_key)
            .map(|v| {
                let t = v.trim();
                t.eq_ignore_ascii_case("true") || t == "1" || t.eq_ignore_ascii_case("yes")
            })
            .unwrap_or(default_show_overlays);
        let state_key = node
            .raw_prop_clean("state_key")
            .unwrap_or_else(|| "bridge_hud".into());

        let render_body = |this: &mut Self, ui: &mut egui::Ui, map_w: f32| {
            ui.set_width(map_w);
            ui.set_max_width(map_w);

            if let Some(badge_txt) = node.raw_prop_clean("badge") {
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(
                        this.theme.accent.r(),
                        this.theme.accent.g(),
                        this.theme.accent.b(),
                        34,
                    ))
                    .stroke(Stroke::new(1.0_f32, this.theme.accent))
                    .rounding(Rounding::same(99.0_f32))
                    .inner_margin(egui::Margin::symmetric(9.0_f32, 2.5_f32))
                    .show(ui, |ui| {
                        ui.label(
                            this.styled_text(badge_txt, &bf, 11.0_f32, this.theme.accent)
                                .strong(),
                        );
                    });
                ui.add_space(5.0_f32);
            }

            if let Some(title) = &node.title {
                if !title.trim().is_empty() {
                    let t_lbl = format!("🗺  {}", title.to_uppercase());
                    let toggle_lbl = if show_overlays {
                        "👁 Hide Mapped Areas"
                    } else {
                        "🎯 Display Mapped Areas"
                    };
                    let toggle_fill = if show_overlays {
                        Color32::from_rgba_unmultiplied(
                            this.theme.accent.r(),
                            this.theme.accent.g(),
                            this.theme.accent.b(),
                            44,
                        )
                    } else {
                        this.theme.surface
                    };
                    let mut toggle_clicked = false;
                    ui.horizontal_wrapped(|ui| {
                        this.render_selectable_label(
                            ctx,
                            ui,
                            egui::Label::new(
                                this.styled_node_text(
                                    node,
                                    &t_lbl,
                                    &hf,
                                    12.0_f32,
                                    this.theme.accent,
                                )
                                .strong(),
                            )
                            .wrap_mode(TextWrapMode::Wrap),
                            title,
                        );
                        ui.add_space(8.0_f32);
                        let btn_resp = this.render_rollover_button(
                            ctx,
                            ui,
                            None,
                            toggle_lbl,
                            &bf,
                            11.5_f32,
                            show_overlays,
                            toggle_fill,
                            if show_overlays {
                                this.theme.accent
                            } else {
                                this.theme.text_primary
                            },
                            1.0_f32,
                            this.theme.accent,
                            6.0_f32,
                            Vec2::new(0.0_f32, 24.0_f32),
                        );
                        if btn_resp
                            .on_hover_text(
                                "Toggle visual HUD outlines on the mapped areas (areas are always clickable even when transparent!)",
                            )
                            .clicked()
                        {
                            toggle_clicked = true;
                        }
                    });
                    if toggle_clicked {
                        let next_val = if show_overlays { "false" } else { "true" };
                        this.state
                            .insert(overlay_state_key.clone(), next_val.to_string());
                        this.status_toast = if show_overlays {
                            "👁 Mapped areas set to transparent (hover or click any screen directly)"
                                .into()
                        } else {
                            "🎯 Displaying all mapped interactive areas".into()
                        };
                    }
                    ui.add_space(4.0_f32);
                }
            }

            if let Some(headline) = node.raw_prop_clean("headline") {
                if !headline.trim().is_empty() {
                    this.render_selectable_label(
                        ctx,
                        ui,
                        egui::Label::new(
                            this.styled_node_text(
                                node,
                                &headline,
                                &hf,
                                16.5_f32,
                                this.theme.text_primary,
                            )
                            .strong(),
                        )
                        .wrap_mode(TextWrapMode::Wrap),
                        &headline,
                    );
                    ui.add_space(3.0_f32);
                }
            }

            if let Some(status) = node
                .raw_prop_clean("status")
                .or_else(|| node.raw_prop_clean("subtitle"))
            {
                if !status.trim().is_empty() {
                    this.render_selectable_label(
                        ctx,
                        ui,
                        egui::Label::new(this.styled_text(
                            &status,
                            &bf,
                            12.5_f32,
                            this.theme.text_muted,
                        ))
                        .wrap_mode(TextWrapMode::Wrap),
                        &status,
                    );
                    ui.add_space(8.0_f32);
                }
            }

            let now_t = ctx.input(|i| i.time);
            let src_lc = raw_src.to_ascii_lowercase();
            let is_video_src = src_lc.ends_with(".mp4")
                || src_lc.ends_with(".mov")
                || src_lc.ends_with(".m4v")
                || src_lc.ends_with(".webm");
            let loaded_tex = if is_video_src {
                let local_vid = this.resolve_local_path(&raw_src);
                this.video_manager
                    .get_or_advance_looping_frame(ctx, &raw_src, &local_vid)
                    .or_else(|| {
                        node.clean_prop("poster").and_then(|p| {
                            this.request_or_get_texture_with_mode(ctx, &p, full_res)
                        })
                    })
            } else if !raw_src.is_empty() {
                this.request_or_get_animated_gif_frame(ctx, &raw_src, now_t)
                    .or_else(|| this.request_or_get_texture_with_mode(ctx, &raw_src, full_res))
            } else {
                None
            };

            let explicit_h = node
                .explicit_px_prop("height")
                .or_else(|| node.f32_prop("height"))
                .map(|h| (h * this.zoom).clamp(120.0_f32, 960.0_f32));

            let img_h = if let Some(eh) = explicit_h {
                eh
            } else if let Some(ref tex) = loaded_tex {
                let ts = tex.size_vec2();
                let aspect = if ts.y > 0.0_f32 { ts.x / ts.y } else { 1.78_f32 };
                (map_w / aspect.max(0.35_f32)).clamp(180.0_f32, 920.0_f32)
            } else {
                (map_w / 1.78_f32).clamp(220.0_f32, 680.0_f32)
            };

            let (img_rect, _img_resp) =
                ui.allocate_exact_size(Vec2::new(map_w, img_h), Sense::hover());

            if let Some(ref tex) = loaded_tex {
                let mut mesh = egui::Mesh::with_texture(tex.id());
                mesh.add_rect_with_uv(
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32)),
                    Color32::WHITE,
                );
                ui.painter().add(egui::Shape::mesh(mesh));
            } else {
                ui.painter().rect_filled(
                    img_rect,
                    Rounding::same(radius),
                    Color32::from_rgb(10, 15, 28),
                );
            }
            ui.painter().rect_stroke(
                img_rect,
                Rounding::same(radius),
                Stroke::new(1.2_f32, this.theme.border),
            );

            let hotspots: Vec<SmlNode> = node
                .children
                .iter()
                .filter(|c| matches!(c.kind.as_str(), "hotspot" | "area" | "zone"))
                .cloned()
                .collect();

            let mut hovered_info: Option<(String, String, String, Color32)> = None;
            let mut clicked_hotspot: Option<SmlNode> = None;

            let time_now = ctx.input(|i| i.time);
            let pointer_pos = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));

            for (hs_idx, hs) in hotspots.iter().enumerate() {
                let hs_shape = this.scm_registry.resolve_hotspot_shape(&hs);
                let fx = Self::parse_hotspot_fraction(&hs, "x", "left", 10.0_f32);
                let fy = Self::parse_hotspot_fraction(&hs, "y", "top", 10.0_f32);
                let fw = Self::parse_hotspot_fraction(&hs, "width", "w", 18.0_f32)
                    .clamp(0.03_f32, (1.0_f32 - fx).max(0.03_f32));
                let fh = Self::parse_hotspot_fraction(&hs, "height", "h", 14.0_f32)
                    .clamp(0.03_f32, (1.0_f32 - fy).max(0.03_f32));

                let mut hs_rect = Rect::from_min_size(
                    Pos2::new(
                        img_rect.left() + img_rect.width() * fx,
                        img_rect.top() + img_rect.height() * fy,
                    ),
                    Vec2::new(img_rect.width() * fw, img_rect.height() * fh),
                );

                // Compute screen-space vertices for polygonal / shaped hotspots
                let poly_pts: Vec<Pos2> = match hs_shape.shape.as_str() {
                    "polygon" if hs_shape.points.len() >= 3 => {
                        let pts: Vec<Pos2> = hs_shape
                            .points
                            .iter()
                            .map(|(px, py)| {
                                Pos2::new(
                                    img_rect.left() + img_rect.width() * *px,
                                    img_rect.top() + img_rect.height() * *py,
                                )
                            })
                            .collect();
                        let mut min_x = f32::INFINITY;
                        let mut min_y = f32::INFINITY;
                        let mut max_x = f32::NEG_INFINITY;
                        let mut max_y = f32::NEG_INFINITY;
                        for p in &pts {
                            min_x = min_x.min(p.x);
                            min_y = min_y.min(p.y);
                            max_x = max_x.max(p.x);
                            max_y = max_y.max(p.y);
                        }
                        if max_x > min_x && max_y > min_y {
                            hs_rect = Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y));
                        }
                        pts
                    }
                    "polygon" => {
                        // Sleek chamfered octagon fallback when `points` is omitted
                        let ch = (hs_rect.width().min(hs_rect.height()) * 0.22_f32).clamp(6.0_f32, 26.0_f32);
                        vec![
                            Pos2::new(hs_rect.left() + ch, hs_rect.top()),
                            Pos2::new(hs_rect.right() - ch, hs_rect.top()),
                            Pos2::new(hs_rect.right(), hs_rect.top() + ch),
                            Pos2::new(hs_rect.right(), hs_rect.bottom() - ch),
                            Pos2::new(hs_rect.right() - ch, hs_rect.bottom()),
                            Pos2::new(hs_rect.left() + ch, hs_rect.bottom()),
                            Pos2::new(hs_rect.left(), hs_rect.bottom() - ch),
                            Pos2::new(hs_rect.left(), hs_rect.top() + ch),
                        ]
                    }
                    "triangle" => vec![
                        Pos2::new(hs_rect.center().x, hs_rect.top()),
                        Pos2::new(hs_rect.right(), hs_rect.bottom()),
                        Pos2::new(hs_rect.left(), hs_rect.bottom()),
                    ],
                    "diamond" => vec![
                        Pos2::new(hs_rect.center().x, hs_rect.top()),
                        Pos2::new(hs_rect.right(), hs_rect.center().y),
                        Pos2::new(hs_rect.center().x, hs_rect.bottom()),
                        Pos2::new(hs_rect.left(), hs_rect.center().y),
                    ],
                    "hexagon" => {
                        let cx = hs_rect.center().x;
                        let cy = hs_rect.center().y;
                        let rx = hs_rect.width() * 0.5_f32;
                        let ry = hs_rect.height() * 0.5_f32;
                        (0..6)
                            .map(|k| {
                                let a = (k as f32) * std::f32::consts::TAU / 6.0_f32 - std::f32::consts::FRAC_PI_6;
                                Pos2::new(cx + rx * a.cos(), cy + ry * a.sin())
                            })
                            .collect()
                    }
                    _ => Vec::new(),
                };

                let circle_radius = hs_rect.width().min(hs_rect.height()) * 0.5_f32;
                let hs_title = hs
                    .title
                    .clone()
                    .or_else(|| hs.raw_prop_clean("label"))
                    .unwrap_or_else(|| format!("Zone {}", hs_idx + 1));
                let hs_badge = hs
                    .raw_prop_clean("badge")
                    .unwrap_or_else(|| hs_title.clone());
                let hs_desc = hs
                    .raw_prop_clean("description")
                    .or_else(|| hs.raw_prop_clean("caption"))
                    .or_else(|| {
                        let p = hs.plain_text();
                        (!p.trim().is_empty()).then_some(p)
                    })
                    .unwrap_or_default();
                let hs_col = hs
                    .attr_or_prop("color")
                    .map(|c| parse_sml_color(c, this.theme.accent))
                    .unwrap_or(this.theme.accent);

                let hs_id = ui.make_persistent_id(("sml_img_map_hs", &raw_src, hs_idx, &hs_title));
                let hs_resp = ui.interact(hs_rect, hs_id, Sense::click());

                // Exact geometric hit-testing inside circle, ellipse, triangle, diamond, hexagon, or free-form polygon
                let ptr_inside_shape = match (pointer_pos, hs_shape.shape.as_str()) {
                    (Some(p), "circle") => crate::scm::point_in_ellipse(
                        p.x,
                        p.y,
                        hs_rect.center().x,
                        hs_rect.center().y,
                        circle_radius,
                        circle_radius,
                    ),
                    (Some(p), "ellipse") => crate::scm::point_in_ellipse(
                        p.x,
                        p.y,
                        hs_rect.center().x,
                        hs_rect.center().y,
                        hs_rect.width() * 0.5_f32,
                        hs_rect.height() * 0.5_f32,
                    ),
                    (Some(p), "triangle" | "diamond" | "hexagon" | "polygon") if poly_pts.len() >= 3 => {
                        let tuples: Vec<(f32, f32)> = poly_pts.iter().map(|pt| (pt.x, pt.y)).collect();
                        crate::scm::point_in_polygon(p.x, p.y, &tuples)
                    }
                    _ => true,
                };
                let is_hov = hs_resp.hovered() && ptr_inside_shape;
                let pulse_wave = ((time_now as f32 * 2.6_f32 + hs_idx as f32 * 0.9_f32).sin() * 0.5_f32 + 0.5_f32)
                    .clamp(0.0_f32, 1.0_f32);

                if show_overlays || is_hov || hs_shape.radar {
                    let painter = ui.painter_at(img_rect);
                    let fill_alpha = if is_hov {
                        52
                    } else if show_overlays {
                        22
                    } else {
                        10
                    };
                    let stroke_w = if is_hov { 2.4_f32 } else { 1.4_f32 };
                    let stroke_alpha = if is_hov {
                        250
                    } else if show_overlays {
                        185
                    } else {
                        (65.0_f32 + 75.0_f32 * pulse_wave) as u8
                    };
                    let fill_col = Color32::from_rgba_unmultiplied(
                        hs_col.r(),
                        hs_col.g(),
                        hs_col.b(),
                        fill_alpha,
                    );
                    let stroke = Stroke::new(
                        stroke_w,
                        Color32::from_rgba_unmultiplied(
                            hs_col.r(),
                            hs_col.g(),
                            hs_col.b(),
                            stroke_alpha,
                        ),
                    );

                    match hs_shape.shape.as_str() {
                        "circle" | "ellipse" => {
                            let c = hs_rect.center();
                            let r = circle_radius.max(8.0_f32);
                            painter.circle_filled(c, r, fill_col);
                            painter.circle_stroke(c, r, stroke);
                            // Inner targeting ring + N/E/S/W reticle ticks
                            painter.circle_stroke(
                                c,
                                (r * 0.72_f32).max(4.0_f32),
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(hs_col.r(), hs_col.g(), hs_col.b(), 110)),
                            );
                            let tick = (r * 0.16_f32).clamp(4.0_f32, 12.0_f32);
                            let t_stroke = Stroke::new(1.6_f32, hs_col);
                            painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y - r + tick)], t_stroke);
                            painter.line_segment([Pos2::new(c.x, c.y + r), Pos2::new(c.x, c.y + r - tick)], t_stroke);
                            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x - r + tick, c.y)], t_stroke);
                            painter.line_segment([Pos2::new(c.x + r, c.y), Pos2::new(c.x + r - tick, c.y)], t_stroke);
                            // Pulsing outer radar ring
                            if hs_shape.pulse || is_hov {
                                let pr = r + pulse_wave * 8.0_f32;
                                let pa = ((1.0_f32 - pulse_wave) * 145.0_f32) as u8;
                                painter.circle_stroke(
                                    c,
                                    pr,
                                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(hs_col.r(), hs_col.g(), hs_col.b(), pa)),
                                );
                                ctx.request_repaint();
                            }
                            // Rotating sci-fi radar sweep arm
                            if hs_shape.radar {
                                let angle = (time_now as f32 * 1.65_f32) % std::f32::consts::TAU;
                                let tip = Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin());
                                painter.line_segment(
                                    [c, tip],
                                    Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(hs_col.r(), hs_col.g(), hs_col.b(), 210)),
                                );
                                painter.circle_filled(c, 3.0_f32, hs_col);
                                ctx.request_repaint();
                            }
                        }
                        "triangle" | "diamond" | "hexagon" | "polygon" if poly_pts.len() >= 3 => {
                            // Translucent fill + crisp closed outline (supports any convex or concave free-form shape)
                            painter.add(egui::Shape::convex_polygon(
                                poly_pts.clone(),
                                fill_col,
                                Stroke::NONE,
                            ));
                            painter.add(egui::Shape::closed_line(poly_pts.clone(), stroke));
                            // Glowing sci-fi vertex nodes
                            for pt in &poly_pts {
                                painter.circle_filled(
                                    *pt,
                                    if is_hov { 3.6_f32 } else { 2.4_f32 },
                                    hs_col,
                                );
                            }
                            if hs_shape.pulse && is_hov {
                                ctx.request_repaint();
                            }
                        }
                        _ => {
                            painter.rect_filled(hs_rect, Rounding::same(6.0_f32), fill_col);
                            painter.rect_stroke(hs_rect, Rounding::same(6.0_f32), stroke);

                            // Sci-fi corner targeting brackets
                            let b_len = (hs_rect.width().min(hs_rect.height()) * 0.16_f32)
                                .clamp(6.0_f32, 16.0_f32);
                            let c_stroke = Stroke::new(
                                if is_hov { 2.6_f32 } else { 1.8_f32 },
                                hs_col,
                            );
                            let tl = hs_rect.left_top();
                            let tr = hs_rect.right_top();
                            let bl = hs_rect.left_bottom();
                            let br = hs_rect.right_bottom();
                            painter.line_segment([tl, tl + Vec2::new(b_len, 0.0)], c_stroke);
                            painter.line_segment([tl, tl + Vec2::new(0.0, b_len)], c_stroke);
                            painter.line_segment([tr, tr - Vec2::new(b_len, 0.0)], c_stroke);
                            painter.line_segment([tr, tr + Vec2::new(0.0, b_len)], c_stroke);
                            painter.line_segment([bl, bl + Vec2::new(b_len, 0.0)], c_stroke);
                            painter.line_segment([bl, bl - Vec2::new(0.0, b_len)], c_stroke);
                            painter.line_segment([br, br - Vec2::new(b_len, 0.0)], c_stroke);
                            painter.line_segment([br, br - Vec2::new(0.0, b_len)], c_stroke);
                        }
                    }

                    // HUD badge pill inside hotspot (centered for shapes, top-left for rect)
                    if hs_rect.width() >= 54.0_f32 && hs_rect.height() >= 24.0_f32 {
                        let badge_font = resolve_font_id(&mf, this.scaled(10.0_f32));
                        let max_bw = (hs_rect.width() - 10.0_f32).max(32.0_f32);
                        let galley = painter.layout_no_wrap(
                            hs_badge.clone(),
                            badge_font,
                            if is_hov {
                                Color32::from_rgb(8, 12, 22)
                            } else {
                                Color32::WHITE
                            },
                        );
                        let pill_w = (galley.size().x + 12.0_f32).min(max_bw);
                        let pill_h = (galley.size().y + 5.0_f32).max(16.0_f32);
                        let pill_origin = if hs_shape.shape == "rect" {
                            hs_rect.min + Vec2::new(5.0_f32, 5.0_f32)
                        } else {
                            Pos2::new(
                                hs_rect.center().x - pill_w * 0.5_f32,
                                hs_rect.center().y - pill_h * 0.5_f32,
                            )
                        };
                        let pill_rect = Rect::from_min_size(pill_origin, Vec2::new(pill_w, pill_h));
                        let pill_bg = if is_hov {
                            hs_col
                        } else {
                            Color32::from_rgba_unmultiplied(7, 11, 22, 218)
                        };
                        painter.rect_filled(pill_rect, Rounding::same(4.0_f32), pill_bg);
                        painter.rect_stroke(
                            pill_rect,
                            Rounding::same(4.0_f32),
                            Stroke::new(1.0_f32, hs_col),
                        );
                        let text_pos = Pos2::new(
                            pill_rect.left() + 6.0_f32,
                            pill_rect.center().y - galley.size().y * 0.5_f32,
                        );
                        painter.with_clip_rect(pill_rect).galley(
                            text_pos,
                            galley,
                            if is_hov {
                                Color32::from_rgb(8, 12, 22)
                            } else {
                                hs_col
                            },
                        );
                    }
                }

                if is_hov {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    hovered_info = Some((
                        hs_title.clone(),
                        hs_badge.clone(),
                        hs_desc.clone(),
                        hs_col,
                    ));
                    let tip_text = if hs_desc.is_empty() {
                        format!("🎯 {} — Click to activate", hs_title)
                    } else {
                        format!("🎯 {}\n{}", hs_title, hs_desc)
                    };
                    hs_resp.clone().on_hover_text(tip_text);
                }

                if hs_resp.clicked() && ptr_inside_shape {
                    clicked_hotspot = Some(hs.clone());
                }
            }

            if let Some(hs) = clicked_hotspot {
                let hs_title = hs
                    .title
                    .clone()
                    .or_else(|| hs.raw_prop_clean("label"))
                    .unwrap_or_else(|| "Hotspot".into());
                let hs_desc = hs.raw_prop_clean("description").unwrap_or_default();
                let hud_val = if hs_desc.is_empty() {
                    hs_title.clone()
                } else {
                    format!("{} — {}", hs_title, hs_desc)
                };
                this.state.insert(state_key.clone(), hud_val);
                this.trigger_button_action(&hs);
            }

            // Live Interactive Bridge HUD Status Bar right below the mapped image
            ui.add_space(8.0_f32);
            let active_hud_text = this
                .state
                .get(&state_key)
                .cloned()
                .unwrap_or_else(|| {
                    "Hover or click any holographic HUD screen or bridge console above to jump or mutate @state live"
                        .into()
                });
            let (hud_badge, hud_line, hud_col) = if let Some((ht, hb, hd, hc)) = hovered_info {
                let detail = if hd.is_empty() {
                    ht
                } else {
                    format!("{}  •  {}", ht, hd)
                };
                (format!("🎯 TARGET: {}", hb), detail, hc)
            } else {
                (
                    format!("🛰 MAPPED HUD ({} ZONES)", hotspots.len()),
                    active_hud_text,
                    this.theme.accent,
                )
            };

            egui::Frame::none()
                .fill(Color32::from_rgb(9, 14, 26))
                .stroke(Stroke::new(1.0_f32, hud_col))
                .rounding(Rounding::same(8.0_f32))
                .inner_margin(egui::Margin::symmetric(12.0_f32, 8.0_f32))
                .show(ui, |ui| {
                    let bar_w = (map_w - 26.0_f32).max(60.0_f32);
                    ui.set_width(bar_w);
                    ui.set_max_width(bar_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            this.styled_text(&hud_badge, &mf, 11.5_f32, hud_col)
                                .strong(),
                        );
                        ui.label(this.styled_text("▸", &bf, 12.0_f32, this.theme.text_muted));
                        ui.add(
                            egui::Label::new(this.styled_text(
                                &hud_line,
                                &bf,
                                12.5_f32,
                                this.theme.text_primary,
                            ))
                            .wrap_mode(TextWrapMode::Wrap),
                        );
                    });
                });

            // Quick-jump pill bar for every hotspot + any additional non-hotspot children (like `details`, `pre`, `row`)
            if !hotspots.is_empty() && node.bool_prop("show_legend", true) {
                ui.add_space(6.0_f32);
                let mut legend_clicked: Option<SmlNode> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0_f32, 6.0_f32);
                    for hs in &hotspots {
                        let hs_title = hs
                            .title
                            .clone()
                            .or_else(|| hs.raw_prop_clean("label"))
                            .unwrap_or_else(|| "Zone".into());
                        let hs_col = hs
                            .attr_or_prop("color")
                            .map(|c| parse_sml_color(c, this.theme.accent))
                            .unwrap_or(this.theme.accent);
                        let pill_fill = Color32::from_rgba_unmultiplied(
                            hs_col.r(),
                            hs_col.g(),
                            hs_col.b(),
                            24,
                        );
                        let resp = this.render_rollover_button(
                            ctx,
                            ui,
                            Some(hs),
                            &hs_title,
                            &bf,
                            11.5_f32,
                            false,
                            pill_fill,
                            this.theme.text_primary,
                            1.0_f32,
                            hs_col,
                            6.0_f32,
                            Vec2::new(0.0_f32, 26.0_f32),
                        );
                        if resp.clicked() {
                            legend_clicked = Some(hs.clone());
                        }
                    }
                });
                if let Some(hs) = legend_clicked {
                    let hs_title = hs
                        .title
                        .clone()
                        .or_else(|| hs.raw_prop_clean("label"))
                        .unwrap_or_else(|| "Hotspot".into());
                    let hs_desc = hs.raw_prop_clean("description").unwrap_or_default();
                    let hud_val = if hs_desc.is_empty() {
                        hs_title
                    } else {
                        format!("{} — {}", hs_title, hs_desc)
                    };
                    this.state.insert(state_key.clone(), hud_val);
                    this.trigger_button_action(&hs);
                }
            }

            let extra_children: Vec<SmlNode> = node
                .children
                .iter()
                .filter(|c| !matches!(c.kind.as_str(), "hotspot" | "area" | "zone"))
                .cloned()
                .collect();
            if !extra_children.is_empty() {
                ui.add_space(6.0_f32);
                this.render_flow_children(ctx, ui, &extra_children, egui::Align::Min, true, time);
            }
        };

        let raw_cap_w = node
            .f32_prop("max_width")
            .or_else(|| node.f32_prop("width"))
            .map(|w| (w * self.zoom).clamp(160.0_f32, outer_w.max(160.0_f32)));
        let eff_outer_w = raw_cap_w.unwrap_or(outer_w).max(80.0_f32);
        let eff_inner_w = (eff_outer_w - Self::CARD_H_OVERHEAD)
            .min(inner_w)
            .max(80.0_f32);
        let lock_mid = node.bool_prop("lock_middle", false)
            || node.bool_prop("hold_middle", false)
            || node
                .raw_prop_clean("position")
                .map(|p| p.eq_ignore_ascii_case("center") || p.eq_ignore_ascii_case("middle"))
                .unwrap_or(false);
        let pos_right = node
            .raw_prop_clean("position")
            .map(|p| p.eq_ignore_ascii_case("right"))
            .unwrap_or(false);
        let off_x = node.f32_prop("offset_x").unwrap_or(0.0_f32) * self.zoom;
        let off_y = node.f32_prop("offset_y").unwrap_or(0.0_f32) * self.zoom;
        let pad_left = if lock_mid {
            (((outer_w - eff_outer_w) * 0.5_f32) + off_x).max(0.0_f32)
        } else if pos_right {
            ((outer_w - eff_outer_w) + off_x).max(0.0_f32)
        } else {
            off_x.max(0.0_f32)
        };

        if off_y > 0.5_f32 {
            ui.add_space(off_y);
        }
        ui.horizontal_top(|ui| {
            if pad_left > 0.5_f32 {
                ui.add_space(pad_left);
            }
            if frameless {
                ui.vertical(|ui| {
                    render_body(self, ui, eff_outer_w);
                });
            } else {
                self.card_frame().show(ui, |ui| {
                    ui.vertical(|ui| {
                        render_body(self, ui, eff_inner_w);
                    });
                });
            }
        });
    }

    fn render_downloads_drawer(&mut self, ctx: &egui::Context) {
        if !self.show_downloads_panel {
            return;
        }
        let mut keep_open = self.show_downloads_panel;
        egui::Window::new("⬇ Downloads & File Saver")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(520.0_f32)
            .min_width(380.0_f32)
            .show(ctx, |ui| {
                // 1. Default Downloads Folder picker (`~/Downloads` by default, or any folder chosen!)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "📂 Default Save Folder: {}",
                            self.downloader.default_dir.display()
                        ))
                        .size(12.0_f32)
                        .strong(),
                    );
                    if ui
                        .add_enabled(
                            !self.dialog_queue.is_busy(),
                            egui::Button::new("Change Folder…").small(),
                        )
                        .on_hover_text("Choose any folder on disk as your default Downloads folder")
                        .clicked()
                    {
                        let start_dir = self.downloader.default_dir.clone();
                        self.dialog_queue
                            .spawn_dialog(Some(ctx.clone()), move || {
                                rfd::FileDialog::new()
                                    .set_directory(&start_dir)
                                    .pick_folder()
                                    .map(BrowserDialogOutcome::DefaultDownloadFolder)
                            });
                    }
                    if ui
                        .small_button("Open Folder")
                        .on_hover_text("Open default Downloads folder in Finder")
                        .clicked()
                    {
                        reveal_in_file_manager(&self.downloader.default_dir);
                    }
                });

                ui.separator();

                // 2. Direct URL Downloader input
                ui.label(
                    RichText::new("Download any file URL (right-click to Paste):")
                        .size(12.0_f32)
                        .color(self.theme.text_muted),
                );
                let enter_dl = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can_back = self.history_pos > 0;
                let can_fwd = self.history_pos + 1 < self.history.len();
                let dl_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.download_url_input)
                        .hint_text("https://example.com/archive.zip, image.jpg, or audio.flac…")
                        .desired_width(f32::INFINITY),
                );
                Self::attach_text_context_menu(
                    ctx,
                    &dl_resp,
                    &mut self.download_url_input,
                    true,
                    can_back,
                    can_fwd,
                    &mut self.pending_page_ctx_action,
                );

                ui.horizontal(|ui| {
                    let trigger_enter =
                        (dl_resp.lost_focus() || dl_resp.has_focus()) && enter_dl;
                    if (ui.button("⬇ Save to Downloads").clicked() || trigger_enter)
                        && !self.download_url_input.trim().is_empty()
                    {
                        let target_url = self.download_url_input.trim().to_string();
                        self.start_download_default(ctx, &target_url, None);
                    }
                    if ui
                        .button("📂 Save As… (Choose Folder)")
                        .on_hover_text("Choose exact folder and filename")
                        .clicked()
                        && !self.download_url_input.trim().is_empty()
                    {
                        let target_url = self.download_url_input.trim().to_string();
                        self.start_download_save_as(ctx, &target_url, None);
                    }
                });

                ui.add_space(4.0_f32);
                // 3. Save current page (.space or .html) to Downloads or any folder
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Current Page:").size(12.0_f32));
                    if ui.small_button("⬇ Save .space to Downloads").clicked() {
                        let page_name = self
                            .ast
                            .as_ref()
                            .ok()
                            .and_then(|r| r.title.clone())
                            .unwrap_or_else(|| "page".into());
                        let safe: String = page_name
                            .chars()
                            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                            .collect();
                        let fname = format!("{}.space", safe.trim_matches('_'));
                        if let Ok(p) = self.downloader.save_bytes_with_choice(
                            self.raw_sml.as_bytes(),
                            &self.address_bar,
                            &fname,
                            false,
                        ) {
                            self.status_toast = format!("💾 Saved page to {}", p.display());
                        }
                    }
                    if ui
                        .add_enabled(
                            !self.dialog_queue.is_busy(),
                            egui::Button::new("📂 Save .space As… (Choose Folder)").small(),
                        )
                        .clicked()
                    {
                        let start_dir = self.downloader.default_dir.clone();
                        let bytes = self.raw_sml.as_bytes().to_vec();
                        let source_label = self.address_bar.clone();
                        let suggested_name = "page.space".to_string();
                        self.dialog_queue
                            .spawn_dialog(Some(ctx.clone()), move || {
                                rfd::FileDialog::new()
                                    .set_directory(&start_dir)
                                    .set_file_name(&suggested_name)
                                    .save_file()
                                    .map(|dest| BrowserDialogOutcome::SavePageBytesAs {
                                        bytes,
                                        source_label,
                                        suggested_name,
                                        dest,
                                    })
                            });
                    }
                });

                ui.separator();

                // 4. Live Download Queue & History
                let snapshot = self
                    .downloader
                    .entries
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Recent Downloads ({})", snapshot.len()))
                            .size(12.5_f32)
                            .strong(),
                    );
                    if !snapshot.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Clear Finished").clicked() {
                                if let Ok(mut list) = self.downloader.entries.lock() {
                                    list.retain(|e| e.status == DownloadStatus::InProgress);
                                }
                            }
                        });
                    }
                });

                if snapshot.is_empty() {
                    ui.label(
                        RichText::new(
                            "No downloads yet. Right-click any image or link on a page, or paste a URL above!",
                        )
                        .size(12.0_f32)
                        .italics()
                        .color(self.theme.text_muted),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(260.0_f32)
                        .show(ui, |ui| {
                            for item in &snapshot {
                                egui::Frame::none()
                                    .stroke(Stroke::new(1.0_f32, self.theme.border))
                                    .rounding(Rounding::same(6.0_f32))
                                    .inner_margin(egui::Margin::symmetric(10.0_f32, 8.0_f32))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&item.filename)
                                                    .size(13.0_f32)
                                                    .strong(),
                                            )
                                            .on_hover_text(&item.source_url);
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.small_button("📂 Show in Finder").clicked()
                                                    {
                                                        reveal_in_file_manager(&item.dest_path);
                                                    }
                                                },
                                            );
                                        });

                                        match &item.status {
                                            DownloadStatus::InProgress => {
                                                let ratio = match item.total_bytes {
                                                    Some(tot) if tot > 0 => {
                                                        (item.bytes_downloaded as f32 / tot as f32)
                                                            .clamp(0.0_f32, 1.0_f32)
                                                    }
                                                    _ => 0.35_f32,
                                                };
                                                let prog_txt = match item.total_bytes {
                                                    Some(tot) => format!(
                                                        "{} / {}",
                                                        format_bytes(item.bytes_downloaded),
                                                        format_bytes(tot)
                                                    ),
                                                    None => format!(
                                                        "{} downloaded…",
                                                        format_bytes(item.bytes_downloaded)
                                                    ),
                                                };
                                                ui.add(
                                                    egui::ProgressBar::new(ratio)
                                                        .text(prog_txt)
                                                        .animate(true),
                                                );
                                            }
                                            DownloadStatus::Completed => {
                                                ui.colored_label(
                                                    Color32::from_rgb(34, 197, 94),
                                                    format!(
                                                        "✔ Saved ({}) → {}",
                                                        format_bytes(item.bytes_downloaded),
                                                        item.dest_path.display()
                                                    ),
                                                );
                                            }
                                            DownloadStatus::Failed(err) => {
                                                ui.colored_label(
                                                    Color32::from_rgb(239, 68, 68),
                                                    format!("✖ {}", err),
                                                );
                                            }
                                        }
                                    });
                                ui.add_space(4.0_f32);
                            }
                        });
                }
            });
        self.show_downloads_panel = keep_open;
    }

    fn render_left_tab_bar(&mut self, ctx: &egui::Context) {
        if !self.show_left_tab_bar {
            return;
        }
        self.sync_active_tab_snapshot();
        let style_snap = self.chrome_style.clone();
        let mut switch_target: Option<usize> = None;
        let mut close_target: Option<usize> = None;
        let mut close_others_target: Option<usize> = None;
        let mut duplicate_target: Option<usize> = None;
        let mut reload_target: Option<usize> = None;
        let mut create_new_tab = false;
        let mut hide_bar = false;

        egui::SidePanel::left("space_left_vertical_tab_bar")
            .resizable(true)
            .default_width(214.0_f32)
            .width_range(155.0_f32..=320.0_f32)
            .frame(
                egui::Frame::none()
                    .fill(style_snap.header_bg_start)
                    .stroke(Stroke::new(1.0_f32, style_snap.nav_icon_border))
                    .inner_margin(egui::Margin::symmetric(8.0_f32, 8.0_f32)),
            )
            .show(ctx, |ui| {
                let panel_w = ui.available_width().max(130.0_f32);
                ui.horizontal(|ui| {
                    ui.set_max_width(panel_w);
                    ui.label(
                        RichText::new(format!("🗂 Tabs ({})", self.tabs.len()))
                            .size(12.5_f32)
                            .strong()
                            .color(style_snap.pill_text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0_f32;
                        if chrome_neon_pill(
                            ui,
                            "◀",
                            style_snap.pill_text,
                            Some(style_snap.pill_bg),
                            style_snap.nav_icon_border,
                            &style_snap,
                            true,
                            true,
                            false,
                        )
                        .on_hover_text("Hide Left Tab Bar (toggle in ☰ Menu)")
                        .clicked()
                        {
                            hide_bar = true;
                        }
                        if chrome_neon_pill(
                            ui,
                            "+",
                            style_snap.cyan_neon,
                            Some(style_snap.pill_bg),
                            style_snap.cyan_neon,
                            &style_snap,
                            true,
                            true,
                            true,
                        )
                        .on_hover_text("New Tab (⌘T)")
                        .clicked()
                        {
                            create_new_tab = true;
                        }
                    });
                });
                ui.add_space(4.0_f32);
                ui.separator();
                ui.add_space(4.0_f32);

                let tabs_snap = self.tabs.clone();
                let active_idx = self.active_tab_idx;
                egui::ScrollArea::vertical()
                    .id_salt("space_left_tab_bar_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row_w = ui.available_width().max(120.0_f32);
                        for (idx, tab) in tabs_snap.iter().enumerate() {
                            let is_active = idx == active_idx;
                            let fill_col = if is_active {
                                Color32::from_rgba_unmultiplied(
                                    style_snap.pill_bg.r().saturating_add(20),
                                    style_snap.pill_bg.g().saturating_add(24),
                                    style_snap.pill_bg.b().saturating_add(34),
                                    250,
                                )
                            } else {
                                style_snap.pill_bg
                            };
                            let border_col = if is_active {
                                style_snap.cyan_neon
                            } else {
                                style_snap.nav_icon_border
                            };
                            let border_w = if is_active { 1.6_f32 } else { 1.0_f32 };
                            let icon = if tab.web_url_mode { "🌐" } else { "🪐" };
                            let clean_title = if tab.title.trim().is_empty() {
                                fallback_title_from_url(&tab.address_bar)
                            } else {
                                tab.title.clone()
                            };

                            let frame_resp = egui::Frame::none()
                                .fill(fill_col)
                                .stroke(Stroke::new(border_w, border_col))
                                .rounding(Rounding::same(8.0_f32))
                                .inner_margin(egui::Margin::symmetric(8.0_f32, 6.0_f32))
                                .show(ui, |ui| {
                                    ui.set_width((row_w - 18.0_f32).max(100.0_f32));
                                    ui.set_max_width((row_w - 18.0_f32).max(100.0_f32));
                                    ui.horizontal(|ui| {
                                        let title_max_w =
                                            (ui.available_width() - 26.0_f32).max(60.0_f32);
                                        let title_resp = ui.add_sized(
                                            Vec2::new(title_max_w, 20.0_f32),
                                            egui::Button::new(
                                                RichText::new(format!("{} {}", icon, clean_title))
                                                    .size(12.0_f32)
                                                    .color(if is_active {
                                                        Color32::WHITE
                                                    } else {
                                                        style_snap.pill_text
                                                    })
                                                    .strong(),
                                            )
                                            .frame(false)
                                            .wrap_mode(TextWrapMode::Truncate),
                                        );
                                        if title_resp.clicked() {
                                            switch_target = Some(idx);
                                        }
                                        if title_resp.middle_clicked() {
                                            close_target = Some(idx);
                                        }
                                        let title_resp = title_resp.on_hover_text(format!(
                                            "{}\n{}",
                                            clean_title, tab.address_bar
                                        ));
                                        title_resp.context_menu(|ui| {
                                            if ui.button("➕ New Tab").clicked() {
                                                create_new_tab = true;
                                                ui.close_menu();
                                            }
                                            if ui.button("⧉ Duplicate Tab").clicked() {
                                                duplicate_target = Some(idx);
                                                ui.close_menu();
                                            }
                                            if ui.button("⟳ Reload Tab").clicked() {
                                                reload_target = Some(idx);
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui.button("✖ Close Tab").clicked() {
                                                close_target = Some(idx);
                                                ui.close_menu();
                                            }
                                            if tabs_snap.len() > 1
                                                && ui.button("✖ Close Other Tabs").clicked()
                                            {
                                                close_others_target = Some(idx);
                                                ui.close_menu();
                                            }
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button(
                                                        RichText::new("✖")
                                                            .size(10.5_f32)
                                                            .color(style_snap.pill_text),
                                                    )
                                                    .on_hover_text("Close Tab")
                                                    .clicked()
                                                {
                                                    close_target = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            if is_active && style_snap.is_chrome_dark() {
                                paint_neon_halo(
                                    ui.painter(),
                                    frame_resp.response.rect,
                                    8.0_f32,
                                    style_snap.cyan_neon,
                                    style_snap.glow_intensity * 0.85_f32,
                                    frame_resp.response.hovered(),
                                );
                            }
                            ui.add_space(5.0_f32);
                        }

                        ui.add_space(2.0_f32);
                        if chrome_neon_pill(
                            ui,
                            "+ New Tab",
                            style_snap.cyan_neon,
                            Some(style_snap.pill_bg),
                            style_snap.cyan_neon,
                            &style_snap,
                            true,
                            false,
                            true,
                        )
                        .on_hover_text("Create a new tab (space://home.space)")
                        .clicked()
                        {
                            create_new_tab = true;
                        }
                    });
            });

        if hide_bar {
            self.show_left_tab_bar = false;
        }
        if create_new_tab {
            self.open_new_tab(None, true);
        } else if let Some(idx) = duplicate_target {
            self.duplicate_tab(idx);
        } else if let Some(idx) = reload_target {
            self.switch_to_tab(idx);
            let cur = self.address_bar.clone();
            self.navigate_internal(&cur, false);
        } else if let Some(idx) = close_others_target {
            self.close_other_tabs(idx);
        } else if let Some(idx) = close_target {
            self.close_tab(idx);
        } else if let Some(idx) = switch_target {
            self.switch_to_tab(idx);
        }
    }

    fn render_studio_drawer(&mut self, ctx: &egui::Context) {
        if !self.show_source_editor {
            return;
        }
        egui::SidePanel::right("sml_studio_drawer")
            .resizable(true)
            .default_width(470.0)
            .min_width(340.0)
            .frame(
                egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin {
                    left: 10.0,
                    right: 0.0,
                    top: 8.0,
                    bottom: 8.0,
                }),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .inner_margin(egui::Margin {
                        left: 0.0,
                        right: 10.0,
                        top: 0.0,
                        bottom: 0.0,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let hdr = if self.web_url_mode {
                                "</> Active HTML Webpage → .space Converter"
                            } else {
                                "</> Live SML Source"
                            };
                            ui.label(
                                RichText::new(hdr)
                                    .size(13.0)
                                    .strong()
                                    .color(Color32::from_rgb(212, 175, 55)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖").clicked() {
                                    self.show_source_editor = false;
                                }
                            });
                        });
                        ui.separator();

                        if self.web_url_mode {
                            ui.label(
                                RichText::new(format!(
                                    "Viewing HTML page: {}",
                                    self.current_page_title()
                                ))
                                .size(11.5)
                                .color(Color32::from_rgb(56, 189, 248)),
                            );
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button(
                                        RichText::new("⇄ Convert HTML Page to .space (in Browser)")
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    let _ = self.convert_active_html_to_space_in_browser();
                                }
                                if ui.button("⊞ Convert & Edit in SpaceIDE").clicked() {
                                    self.show_source_editor = false;
                                    self.open_pending_html_in_ide();
                                }
                            });
                            ui.add_space(4.0);
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.studio_undo_stack.is_empty(),
                                        egui::Button::new("↩ Undo"),
                                    )
                                    .on_hover_text("Undo last Live SML Source edit")
                                    .clicked()
                                {
                                    self.studio_burst_active = false;
                                    if let Some(prev) = self.studio_undo_stack.pop() {
                                        self.studio_redo_stack.push(self.raw_sml.clone());
                                        self.raw_sml = prev;
                                        self.reparse();
                                        self.status_toast = "↩ Undid SML Source edit".into();
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        !self.studio_redo_stack.is_empty(),
                                        egui::Button::new("↪ Redo"),
                                    )
                                    .on_hover_text("Redo Live SML Source edit")
                                    .clicked()
                                {
                                    self.studio_burst_active = false;
                                    if let Some(next) = self.studio_redo_stack.pop() {
                                        self.studio_undo_stack.push(self.raw_sml.clone());
                                        self.raw_sml = next;
                                        self.reparse();
                                        self.status_toast = "↪ Redid SML Source edit".into();
                                    }
                                }
                                if ui.button("▶ Parse & Render SML").clicked() {
                                    self.reparse();
                                    self.status_toast = "✔ Re-rendered live SML source".into();
                                }
                                if ui.button("💾 Save .space").clicked() {
                                    self.save_current_sml();
                                }
                                if ui
                                    .button("⇄ Recode HTML in SpaceIDE…")
                                    .on_hover_text(
                                        "Open SpaceIDE's Simple HTML → SML Recoder (paste or load simple HTML)",
                                    )
                                    .clicked()
                                {
                                    self.show_source_editor = false;
                                    self.open_pending_html_in_ide();
                                }
                            });
                            if let Err(err) = &self.ast {
                                ui.colored_label(
                                    Color32::from_rgb(248, 113, 113),
                                    format!("SML Error: {}", err),
                                );
                            }
                            ui.add_space(4.0);
                        }
                    });

                let can_back = self.history_pos > 0;
                let can_fwd = self.history_pos + 1 < self.history.len();
                egui::ScrollArea::vertical()
                    .id_salt("browser_studio_sml_scroll")
                    .drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let scroll_clip = ui.clip_rect();
                        egui::Frame::none()
                            .inner_margin(egui::Margin {
                                left: 0.0,
                                right: 12.0,
                                top: 0.0,
                                bottom: 6.0,
                            })
                            .show(ui, |ui| {
                                if self.web_url_mode {
                                    let mut html_preview = self
                                        .pending_html_for_ide
                                        .as_ref()
                                        .map(|(h, _)| h.clone())
                                        .unwrap_or_else(|| {
                                            format!(
                                                "<!-- Fetching HTML source for {} ... Click 'Convert HTML Page to .space' above to convert immediately! -->",
                                                self.address_bar
                                            )
                                        });
                                    let resp = ui.add(
                                        egui::TextEdit::multiline(&mut html_preview)
                                            .font(resolve_font_id("consolas", 12.0))
                                            .code_editor()
                                            .desired_rows(34)
                                            .desired_width(f32::INFINITY),
                                    );
                                    auto_scroll_multiline_on_drag(ctx, ui, scroll_clip, &resp);
                                    Self::attach_text_context_menu(
                                        ctx,
                                        &resp,
                                        &mut html_preview,
                                        false,
                                        can_back,
                                        can_fwd,
                                        &mut self.pending_page_ctx_action,
                                    );
                                } else {
                                    let before_studio_edit = self.raw_sml.clone();
                                    let resp = ui.add(
                                        egui::TextEdit::multiline(&mut self.raw_sml)
                                            .font(resolve_font_id("consolas", 12.5))
                                            .code_editor()
                                            .desired_rows(34)
                                            .desired_width(f32::INFINITY),
                                    );
                                    auto_scroll_multiline_on_drag(ctx, ui, scroll_clip, &resp);
                                    Self::attach_text_context_menu(
                                        ctx,
                                        &resp,
                                        &mut self.raw_sml,
                                        false,
                                        can_back,
                                        can_fwd,
                                        &mut self.pending_page_ctx_action,
                                    );
                                    let boundary_key = ctx.input(|i| {
                                        i.key_pressed(egui::Key::Enter)
                                            || i.key_pressed(egui::Key::Space)
                                    });
                                    if self.raw_sml != before_studio_edit
                                        && (!self.studio_burst_active
                                            || self
                                                .raw_sml
                                                .len()
                                                .abs_diff(before_studio_edit.len())
                                                > 1)
                                    {
                                        if self.studio_undo_stack.last().map(|s| s.as_str())
                                            != Some(before_studio_edit.as_str())
                                        {
                                            self.studio_undo_stack.push(before_studio_edit);
                                            if self.studio_undo_stack.len() > 80 {
                                                self.studio_undo_stack.remove(0);
                                            }
                                            self.studio_redo_stack.clear();
                                        }
                                        self.studio_burst_active = true;
                                    } else if !resp.has_focus() || boundary_key {
                                        self.studio_burst_active = false;
                                    }
                                }
                            });
                    });
            });
    }

    pub fn load_sml_document(&mut self, sml: String, address: &str) {
        self.address_bar = address.to_string();
        self.raw_sml = crate::parser::strip_optional_markdown_fence(&sml).to_string();
        self.reparse();
    }

    pub fn current_address(&self) -> &str {
        &self.address_bar
    }

    pub fn state_value(&self, key: &str) -> Option<&str> {
        self.state.get(key).map(|s| s.as_str())
    }

    pub fn set_state_value(&mut self, key: &str, val: &str) {
        self.state.insert(key.to_string(), val.to_string());
    }

    pub fn has_valid_ast(&self) -> bool {
        self.ast.is_ok()
    }

    pub fn is_web_url_mode(&self) -> bool {
        self.web_url_mode
    }

    pub fn last_webview_central_rect(&self) -> Option<Rect> {
        self.last_webview_central_rect
    }

    pub fn is_webview_paused_for_overlay(&self) -> bool {
        self.last_webview_paused_for_overlay
    }

    /// Converts an `egui` top-left `CentralPanel` logical `Rect` into platform-accurate `wry` child
    /// bounds `(x, y, width, height)`. On macOS (`AppKit`), `winit`'s content `NSView` uses an
    /// unflipped bottom-left coordinate origin (`y = 0` at the bottom of `screen_rect`), whereas
    /// Windows and Linux (`GTK`/`X11`/`Wayland`) use a top-left origin.
    pub fn compute_webview_logical_rect(
        screen_rect: Rect,
        central_rect: Rect,
    ) -> (f64, f64, f64, f64) {
        let x = central_rect.min.x.max(0.0_f32) as f64;
        let w = central_rect.width().max(100.0_f32) as f64;
        let h = central_rect.height().max(100.0_f32) as f64;
        #[cfg(target_os = "macos")]
        let y = (screen_rect.height() - central_rect.max.y).max(0.0_f32) as f64;
        #[cfg(not(target_os = "macos"))]
        let y = central_rect.min.y.max(0.0_f32) as f64;
        (x, y, w, h)
    }

    pub fn render_ui(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        if !self.fonts_initialized {
            install_standard_fonts(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(
                crate::embedded_app_icon(),
            )));
            ctx.on_end_pass(
                "space_browser_os_clipboard_sync",
                Arc::new(|ctx| {
                    let copied = ctx.output(|o| o.copied_text.clone());
                    if !copied.is_empty() {
                        if let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(copied);
                        }
                    }
                }),
            );
            self.fonts_initialized = true;
        }
        self.ui_ctx = Some(ctx.clone());

        // Drain completed native worker-thread file/folder/save dialogs (safe on macOS winit!)
        self.poll_dialog_outcomes(ctx);

        // Support dragging & dropping any `.space` / `.sml` / `.sml.md` / `.html` file onto SpaceBrowser!
        if !self.ide_mode_active {
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            for df in dropped {
                if let Some(p) = df.path {
                    self.navigate_to(&p.display().to_string());
                    break;
                }
            }
        }

        // Guard against `epaint` Frame-0 panic if `install_standard_fonts` was queued mid-pass
        let fonts_bound = ctx.fonts(|f| {
            f.families()
                .iter()
                .any(|fam| matches!(fam, egui::FontFamily::Name(n) if n.as_ref() == "arial"))
        });
        if !fonts_bound {
            install_standard_fonts(ctx);
            ctx.request_repaint();
            return;
        }

        // Poll any finished non-blocking HTTP/HTTPS page fetch + HTML-to-SML conversion
        self.poll_async_navigation();
        self.poll_webview_and_html_state();

        // Upload any finished background image downloads to GPU textures
        self.drain_loaded_images(ctx);
        self.prune_texture_cache_if_needed();

        // Keep browser chrome, Studio code drawer, and Downloads drawer in crisp dark styling;
        // webpage light/dark visuals are scoped directly to CentralPanel below.
        ctx.set_visuals(egui::Visuals::dark());

        if self.is_playing {
            ctx.request_repaint();
        } else if self.active_nav_url.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.in_flight_images.load(Ordering::Relaxed) > 0
            || self.downloader.active_count() > 0
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        let time = ctx.input(|i| i.time);
        self.poll_ide_sync_file(time);
        if self.watched_ide_sync_file.is_some() {
            ctx.request_repaint_after(Duration::from_millis(600));
        }

        // =========================================================================
        // BUILT-IN SPACE-IDE MODE (Dreamweaver-style Visual Canvas + Right Code)
        // =========================================================================
        if self.ide_mode_active {
            if let Some(wv) = &self.active_webview {
                let _ = wv.set_visible(false);
            }
            self.last_webview_paused_for_overlay = true;
            ctx.set_visuals(egui::Visuals::dark());
            let mut switch_to_browser = false;
            let mut launch_external = false;

            egui::TopBottomPanel::top("browser_ide_menu_strip")
                .frame(
                    egui::Frame::none()
                        .fill(Color32::from_rgb(10, 12, 18))
                        .inner_margin(egui::Margin::symmetric(12.0_f32, 4.0_f32)),
                )
                .show(ctx, |ui| {
                    egui::menu::bar(ui, |ui| {
                        ui.menu_button(format!("☰ {}", i18n::tr("Menu")), |ui| {
                            ui.set_min_width(240.0);
                            if ui
                                .button(format!("🌐 {}", i18n::tr("Switch to SpaceBrowser View")))
                                .clicked()
                            {
                                switch_to_browser = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .add_enabled(
                                    !self.embedded_ide.is_dialog_busy(),
                                    egui::Button::new(format!("📂 {}", i18n::tr("Open… (⌘O)"))),
                                )
                                .clicked()
                            {
                                self.embedded_ide.open_file_dialog();
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("💾 {}", i18n::tr("Save (⌘S)")))
                                .clicked()
                            {
                                let _ = self.embedded_ide.save_file(false);
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("💾 {}", i18n::tr("Save As… (⇧⌘S)")))
                                .clicked()
                            {
                                let _ = self.embedded_ide.save_file(true);
                                ui.close_menu();
                            }
                            ui.checkbox(
                                &mut self.embedded_ide.watch_file_on_disk,
                                format!("🔄 {}", i18n::tr("Sync (Auto-Reload Disk Changes)")),
                            );
                            if ui
                                .button(format!("⇄ {}", i18n::tr("Recode HTML…")))
                                .clicked()
                            {
                                self.embedded_ide.html_recode_modal_open =
                                    !self.embedded_ide.html_recode_modal_open;
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("↗ {}", i18n::tr("Pop Out IDE")))
                                .clicked()
                            {
                                launch_external = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .add_enabled(
                                    self.embedded_ide.can_undo(),
                                    egui::Button::new(format!("↩ {}", i18n::tr("Undo (⌘Z)"))),
                                )
                                .clicked()
                            {
                                if self.embedded_ide.undo() {
                                    self.raw_sml = self.embedded_ide.raw_sml.clone();
                                    self.reparse();
                                }
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(
                                    self.embedded_ide.can_redo(),
                                    egui::Button::new(format!("↪ {}", i18n::tr("Redo (⇧⌘Z)"))),
                                )
                                .clicked()
                            {
                                if self.embedded_ide.redo() {
                                    self.raw_sml = self.embedded_ide.raw_sml.clone();
                                    self.reparse();
                                }
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .button(format!("❓ {}", i18n::tr("Help…")))
                                .clicked()
                            {
                                self.help_guide.open = true;
                                ui.close_menu();
                            }
                        });
                        ui.menu_button(format!("🌐 {}", i18n::tr("Languages")), |ui| {
                            self.render_languages_menu_contents(ui);
                        });
                        ui.separator();
                        if ui
                            .selectable_label(false, format!("🌐 {}", i18n::tr("SpaceBrowser")))
                            .on_hover_text("Return to live interactive SpaceBrowser")
                            .clicked()
                        {
                            switch_to_browser = true;
                        }
                        let _ = ui.selectable_label(
                            true,
                            format!("⊞ {}", i18n::tr("SpaceIDE (Visual + Live Code)")),
                        );
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.embedded_ide.can_undo(),
                                egui::Button::new(format!("↩ {}", i18n::tr("Undo"))),
                            )
                            .on_hover_text("Undo last SpaceIDE visual or code edit (⌘Z)")
                            .clicked()
                        {
                            if self.embedded_ide.undo() {
                                self.raw_sml = self.embedded_ide.raw_sml.clone();
                                self.reparse();
                            }
                        }
                        if ui
                            .add_enabled(
                                self.embedded_ide.can_redo(),
                                egui::Button::new(format!("↪ {}", i18n::tr("Redo"))),
                            )
                            .on_hover_text("Redo SpaceIDE edit (⇧⌘Z)")
                            .clicked()
                        {
                            if self.embedded_ide.redo() {
                                self.raw_sml = self.embedded_ide.raw_sml.clone();
                                self.reparse();
                            }
                        }
                    });
                });

            self.help_guide.render_window(ctx);
            let action = self.embedded_ide.render_ui(ctx, true);
            match action {
                SpaceIdeHostAction::SyncLiveSml(updated) => {
                    self.raw_sml = updated;
                    self.reparse();
                }
                SpaceIdeHostAction::ReturnToBrowser {
                    updated_sml,
                    active_file,
                } => {
                    self.raw_sml = updated_sml;
                    if let Some(p) = active_file {
                        self.address_bar = p.display().to_string();
                    }
                    self.reparse();
                    self.web_url_mode = false;
                    self.ide_mode_active = false;
                    self.status_toast = "✔ Applied SpaceIDE changes to Browser".into();
                }
                SpaceIdeHostAction::PopOutStandalone => {
                    self.raw_sml = self.embedded_ide.raw_sml.clone();
                    self.reparse();
                    self.launch_standalone_ide_window();
                }
                SpaceIdeHostAction::None => {}
            }

            if switch_to_browser {
                self.raw_sml = self.embedded_ide.raw_sml.clone();
                self.reparse();
                self.web_url_mode = false;
                self.ide_mode_active = false;
                self.status_toast = "🌐 Returned to SpaceBrowser view".into();
            }
            if launch_external {
                self.raw_sml = self.embedded_ide.raw_sml.clone();
                self.reparse();
                self.launch_standalone_ide_window();
            }
            return;
        }

        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            self.show_find_bar = !self.show_find_bar;
        }

        let addr_bar_id = egui::Id::new("space_browser_address_bar");
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::L)) {
            ctx.memory_mut(|m| m.request_focus(addr_bar_id));
        }

        let mut chrome_dropdown_open = false;
        let style_snap = self.chrome_style.clone();
        egui::TopBottomPanel::top("browser_chrome_top")
            .frame(
                egui::Frame::none()
                    .fill(style_snap.header_bg_start)
                    .inner_margin(egui::Margin::symmetric(12.0_f32, 7.0_f32)),
            )
            .show(ctx, |ui| {
                let header_bg_idx = ui.painter().add(egui::Shape::Noop);
                let viewport_w = ctx.screen_rect().width();
                let tight_bar = viewport_w < 1400.0_f32;
                let very_tight_bar = viewport_w < 1160.0_f32;
                let ultra_tight_bar = viewport_w < 860.0_f32;
                let header_inner_w = (viewport_w - 24.0_f32).max(200.0_f32);

                ui.vertical(|ui| {
                    ui.set_width(header_inner_w);
                    ui.set_max_width(header_inner_w);
                    ui.horizontal(|ui| {
                        ui.set_max_width(header_inner_w);
                        ui.set_max_height(36.0_f32);
                        ui.spacing_mut().item_spacing.x = if ultra_tight_bar {
                            3.0_f32
                        } else if very_tight_bar {
                            3.5_f32
                        } else if tight_bar {
                            4.2_f32
                        } else {
                            5.0_f32
                        };

                        // 1. Cosmic Neon ☰ Menu Button
                        let old_menu_widgets = ui.visuals().widgets.clone();
                        let old_menu_pad = ui.spacing().button_padding;
                        {
                            let w = &mut ui.visuals_mut().widgets;
                            w.inactive.weak_bg_fill = style_snap.pill_bg;
                            w.inactive.bg_fill = style_snap.pill_bg;
                            w.inactive.bg_stroke = Stroke::NONE;
                            w.inactive.rounding = Rounding::same(7.0_f32);
                            w.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(
                                style_snap.pill_bg.r().saturating_add(22),
                                style_snap.pill_bg.g().saturating_add(24),
                                style_snap.pill_bg.b().saturating_add(30),
                                245,
                            );
                            w.hovered.bg_fill = w.hovered.weak_bg_fill;
                            w.hovered.bg_stroke = Stroke::NONE;
                            w.hovered.rounding = Rounding::same(7.0_f32);
                            w.open = w.hovered;
                        }
                        ui.spacing_mut().button_padding = if tight_bar {
                            Vec2::new(7.0_f32, 3.5_f32)
                        } else {
                            Vec2::new(9.5_f32, 4.0_f32)
                        };

                        let menu_btn_txt = if ultra_tight_bar {
                            "☰".to_string()
                        } else {
                            format!("☰ {}", i18n::tr("Menu"))
                        };
                        let menu_resp = ui.menu_button(
                            RichText::new(menu_btn_txt)
                                .size(if tight_bar { 11.6_f32 } else { 12.2_f32 })
                                .color(style_snap.pill_text)
                                .strong(),
                            |ui| {
                                chrome_dropdown_open = true;
                                ui.set_min_width(275.0_f32);
                                // --- LEFT TAB BAR & NEW TAB ---
                                if ui
                                    .checkbox(
                                        &mut self.show_left_tab_bar,
                                        format!("🗂 {}", i18n::tr("Show Left Tab Bar")),
                                    )
                                    .on_hover_text(
                                        "Turn the Chrome-style left vertical tab bar On or Off",
                                    )
                                    .changed()
                                {
                                    self.status_toast = if self.show_left_tab_bar {
                                        "🗂 Left Tab Bar enabled".into()
                                    } else {
                                        "🗂 Left Tab Bar hidden".into()
                                    };
                                    ui.close_menu();
                                }
                                if ui
                                    .button(format!("➕ {}", i18n::tr("New Tab  (⌘T)")))
                                    .clicked()
                                {
                                    self.show_left_tab_bar = true;
                                    self.open_new_tab(None, true);
                                    ui.close_menu();
                                }
                                ui.separator();
                                // --- CUSTOM HOME BUTTON ADDRESS & SPACEPAGES TOGGLE ---
                                if ui
                                    .button(
                                        RichText::new(i18n::tr("🏠 Home Button & 📒 SpacePages Settings…"))
                                            .color(Color32::from_rgb(56, 189, 248))
                                            .strong(),
                                    )
                                    .on_hover_text(
                                        "Change your 🏠 Home button to any web address and toggle 📒 SpacePages for your own .space page",
                                    )
                                    .clicked()
                                {
                                    self.show_home_spacepages_window = true;
                                    ui.close_menu();
                                }
                                ui.menu_button(
                                    format!("🏠 {}", i18n::tr("Set Home Address & Toggle SpacePages")),
                                    |ui| {
                                    ui.set_min_width(300.0_f32);
                                    ui.label(
                                        RichText::new("🏠 Home Button Web / Space Address:")
                                            .color(Color32::from_rgb(56, 189, 248))
                                            .strong(),
                                    );
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut self.chrome_style.custom_home_url,
                                            )
                                            .hint_text("https://www.google.com or space://home.space")
                                            .desired_width(280.0_f32),
                                        )
                                        .changed()
                                    {
                                        self.maybe_persist_chrome_style();
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.small_button("📌 Use Current Page").clicked() {
                                            self.chrome_style.custom_home_url =
                                                self.address_bar.clone();
                                            self.maybe_persist_chrome_style();
                                            self.status_toast = format!(
                                                "🏠 Set Home button to {}",
                                                self.chrome_style.custom_home_url
                                            );
                                        }
                                        if ui.small_button("🔍 Google").clicked() {
                                            self.chrome_style.custom_home_url =
                                                "https://www.google.com".to_string();
                                            self.maybe_persist_chrome_style();
                                            self.status_toast =
                                                "🏠 Set Home button to https://www.google.com"
                                                    .into();
                                        }
                                        if ui.small_button("🌌 Default Home").clicked() {
                                            self.chrome_style.custom_home_url =
                                                "space://home.space".to_string();
                                            self.maybe_persist_chrome_style();
                                            self.status_toast =
                                                "🏠 Reset Home button to space://home.space".into();
                                        }
                                    });
                                    ui.separator();
                                    ui.label(
                                        RichText::new("📒 SpacePages Button Mode:")
                                            .color(Color32::from_rgb(192, 132, 252))
                                            .strong(),
                                    );
                                    if ui
                                        .checkbox(
                                            &mut self.chrome_style.use_custom_spacepages,
                                            "Toggle 📒 SpacePages to my own .space page",
                                        )
                                        .changed()
                                    {
                                        self.maybe_persist_chrome_style();
                                        self.status_toast = if self.chrome_style.use_custom_spacepages
                                        {
                                            format!(
                                                "📒 SpacePages button now opens your own page: {}",
                                                self.chrome_style.effective_spacepages_url()
                                            )
                                        } else {
                                            "📒 SpacePages button now opens SpacePages Directory (space://spacelist.space)".into()
                                        };
                                    }
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut self.chrome_style.custom_spacepages_url,
                                            )
                                            .hint_text("space://my_page.space or local .space file")
                                            .desired_width(280.0_f32),
                                        )
                                        .changed()
                                    {
                                        self.chrome_style.use_custom_spacepages = true;
                                        self.maybe_persist_chrome_style();
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .add_enabled(
                                                !self.dialog_queue.is_busy(),
                                                egui::Button::new("📂 Pick .space File…").small(),
                                            )
                                            .clicked()
                                        {
                                            self.open_pick_custom_spacepages_dialog();
                                            ui.close_menu();
                                        }
                                        if ui.small_button("📌 Use Current Page").clicked() {
                                            self.chrome_style.custom_spacepages_url =
                                                self.address_bar.clone();
                                            self.chrome_style.use_custom_spacepages = true;
                                            self.maybe_persist_chrome_style();
                                            self.status_toast = format!(
                                                "📒 Set SpacePages button to {}",
                                                self.chrome_style.custom_spacepages_url
                                            );
                                        }
                                    });
                                });
                                ui.separator();
                                // --- FAVORITES & PASSWORDS ---
                                if ui
                                    .button(
                                        RichText::new(i18n::tr("★ All Favorites & Import…"))
                                            .color(Color32::from_rgb(251, 191, 36))
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    self.vault_ui.open = true;
                                    self.vault_ui.active_tab = VaultTab::Favorites;
                                    ui.close_menu();
                                }
                                let all_favs_snap = self.favorites.entries.clone();
                                ui.menu_button(
                                    format!("★ {} ({})", i18n::tr("Bookmarks"), all_favs_snap.len()),
                                    |ui| {
                                        ui.set_min_width(250.0_f32);
                                        if ui.button(i18n::tr("➕ Bookmark Current Page")).clicked() {
                                            let title = self.current_page_title();
                                            self.favorites.add_or_update(
                                                &title,
                                                &self.address_bar,
                                                "Toolbar",
                                                true,
                                            );
                                            self.maybe_persist_favorites();
                                            self.status_toast =
                                                format!("★ Added '{}' to Favorites", title);
                                            ui.close_menu();
                                        }
                                        if ui.button("★ Manage / Remove / Import Favorites…").clicked()
                                        {
                                            self.vault_ui.open = true;
                                            self.vault_ui.active_tab = VaultTab::Favorites;
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        egui::ScrollArea::vertical()
                                            .max_height(320.0_f32)
                                            .show(ui, |ui| {
                                                for entry in &all_favs_snap {
                                                    if ui
                                                        .button(&entry.title)
                                                        .on_hover_text(&entry.url)
                                                        .clicked()
                                                    {
                                                        let u = entry.url.clone();
                                                        self.navigate_to(&u);
                                                        ui.close_menu();
                                                    }
                                                }
                                            });
                                    },
                                );
                                if ui
                                    .button(
                                        RichText::new(i18n::tr("🔑 Passwords Manager & Import…"))
                                            .color(Color32::from_rgb(56, 189, 248))
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    self.vault_ui.open = true;
                                    self.vault_ui.active_tab = VaultTab::Passwords;
                                    ui.close_menu();
                                }
                                if !self.passwords.is_locked() {
                                    if let Some(matched_pw) =
                                        self.passwords.find_for_url(&self.address_bar).cloned()
                                    {
                                        if ui
                                            .button(format!(
                                                "🔐 Auto-Fill Login ({})",
                                                matched_pw.username
                                            ))
                                            .clicked()
                                        {
                                            autofill_sml_state(
                                                &mut self.state,
                                                &matched_pw.username,
                                                &matched_pw.password,
                                            );
                                            if let Some(wv) = &self.active_webview {
                                                let js = build_webview_autofill_script(
                                                    &matched_pw.username,
                                                    &matched_pw.password,
                                                );
                                                let _ = wv.evaluate_script(&js);
                                            }
                                            self.status_toast = format!(
                                                "🔑 Auto-filled credentials for {}",
                                                matched_pw.title
                                            );
                                            ui.close_menu();
                                        }
                                    }
                                }

                                ui.separator();

                                // --- RESTYLE, STARFIELD TOGGLE & CUSTOM HEADER PICTURE ---
                                if ui
                                    .button(
                                        RichText::new(i18n::tr("🎨 Restyle & Edit Colours…"))
                                            .color(Color32::from_rgb(232, 121, 249))
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    self.show_restyle_window = true;
                                    ui.close_menu();
                                }
                                let mut starfield_active = self.chrome_style.header_bg_image_path.is_none()
                                    && (self.chrome_style.show_starfield || self.chrome_style.show_nebula);
                                if ui
                                    .checkbox(
                                        &mut starfield_active,
                                        i18n::tr("✨ Menu Bar Starfield & Nebula"),
                                    )
                                    .on_hover_text(
                                        "Turn the menu bar cosmic starfield & nebula On or Off (solid colour bar)",
                                    )
                                    .changed()
                                {
                                    self.chrome_style.show_starfield = starfield_active;
                                    self.chrome_style.show_nebula = starfield_active;
                                    if starfield_active {
                                        self.chrome_style.header_bg_image_path = None;
                                        self.status_toast =
                                            "✨ Menu bar starfield & nebula enabled".into();
                                    } else {
                                        self.status_toast =
                                            "⬛ Menu bar starfield turned off".into();
                                    }
                                    self.maybe_persist_chrome_style();
                                }
                                if ui
                                    .add_enabled(
                                        !self.dialog_queue.is_busy(),
                                        egui::Button::new(i18n::tr("🖼 Set Menu Bar Background Picture…")),
                                    )
                                    .on_hover_text(
                                        "Replace the menu bar starfield with a picture of your choice (.png, .jpg, .webp, .svg)",
                                    )
                                    .clicked()
                                {
                                    self.open_pick_header_bg_image_dialog();
                                    ui.close_menu();
                                }
                                if self.chrome_style.header_bg_image_path.is_some()
                                    && ui.button(i18n::tr("✖ Clear Menu Bar Picture")).clicked()
                                {
                                    self.chrome_style.header_bg_image_path = None;
                                    self.maybe_persist_chrome_style();
                                    self.status_toast =
                                        "✖ Cleared custom menu bar background picture".into();
                                    ui.close_menu();
                                }
                                ui.menu_button(i18n::tr("🎨 Colour Presets & Load/Save"), |ui| {
                                    ui.set_min_width(235.0_f32);
                                    for preset in BrowserChromeStyle::all_presets() {
                                        let is_cur =
                                            self.chrome_style.preset_name == preset.preset_name;
                                        let label = if is_cur {
                                            format!("✔ {}", preset.preset_name)
                                        } else {
                                            preset.preset_name.clone()
                                        };
                                        if ui.button(label).clicked() {
                                            let keep_override =
                                                self.chrome_style.override_page_colours;
                                            self.chrome_style = preset;
                                            self.chrome_style.override_page_colours = keep_override;
                                            self.apply_chrome_page_theme_override_if_enabled();
                                            self.maybe_persist_chrome_style();
                                            self.status_toast = format!(
                                                "🎨 Applied colour preset: {}",
                                                self.chrome_style.preset_name
                                            );
                                            ui.close_menu();
                                        }
                                    }
                                    ui.separator();
                                    if ui
                                        .add_enabled(
                                            !self.dialog_queue.is_busy(),
                                            egui::Button::new(i18n::tr("🖼 Set Background Picture…")),
                                        )
                                        .clicked()
                                    {
                                        self.open_pick_header_bg_image_dialog();
                                        ui.close_menu();
                                    }
                                    if ui
                                        .add_enabled(
                                            !self.dialog_queue.is_busy(),
                                            egui::Button::new(i18n::tr("📂 Load Colour Theme (.json)…")),
                                        )
                                        .clicked()
                                    {
                                        self.open_load_chrome_theme_dialog();
                                        ui.close_menu();
                                    }
                                    if ui
                                        .add_enabled(
                                            !self.dialog_queue.is_busy(),
                                            egui::Button::new(i18n::tr("💾 Save Colour Theme (.json)…")),
                                        )
                                        .clicked()
                                    {
                                        self.open_save_chrome_theme_dialog();
                                        ui.close_menu();
                                    }
                                });

                                // --- LANGUAGES & LOCAL WEBSITES ---
                                ui.menu_button(
                                    format!("🌐 {}", i18n::tr("Languages")),
                                    |ui| {
                                        self.render_languages_menu_contents(ui);
                                    },
                                );

                                ui.separator();

                                // --- SPACEIDE & FILE OPERATIONS ---
                                if self.web_url_mode {
                                    if ui
                                        .button(
                                            RichText::new(format!(
                                                "⇄ {}",
                                                i18n::tr("Convert HTML Page to .space (in Browser)")
                                            ))
                                            .color(Color32::from_rgb(56, 189, 248))
                                            .strong(),
                                        )
                                        .clicked()
                                    {
                                        let _ = self.convert_active_html_to_space_in_browser();
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(format!(
                                            "⊞ {}",
                                            i18n::tr("Convert & Edit HTML Page in SpaceIDE")
                                        ))
                                        .clicked()
                                    {
                                        self.open_pending_html_in_ide();
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                }
                                if ui
                                    .button(format!(
                                        "⊞ {}",
                                        i18n::tr("Start Built-in SpaceIDE (Visual + Code)")
                                    ))
                                    .clicked()
                                {
                                    self.open_builtin_ide();
                                    ui.close_menu();
                                }
                                if ui
                                    .button(format!(
                                        "🪟 {}",
                                        i18n::tr("Launch Standalone SpaceIDE App (New Window)")
                                    ))
                                    .clicked()
                                {
                                    self.launch_standalone_ide_window();
                                    ui.close_menu();
                                }
                                if ui
                                    .button(
                                        RichText::new(format!(
                                            "🎨 {}",
                                            i18n::tr("Zen Picture Studio & Templates…")
                                        ))
                                        .color(Color32::from_rgb(245, 197, 66))
                                        .strong(),
                                    )
                                    .clicked()
                                {
                                    self.zen_studio.open = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        !self.dialog_queue.is_busy(),
                                        egui::Button::new(i18n::tr("📂 Open… (⌘O)")),
                                    )
                                    .clicked()
                                {
                                    self.open_local_file_dialog();
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("💾 Save (⌘S)")).clicked() {
                                    let _ = self.embedded_ide.save_file(false);
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("💾 Save As… (⇧⌘S)")).clicked() {
                                    self.save_current_page_as();
                                    ui.close_menu();
                                }
                                ui.checkbox(
                                    &mut self.embedded_ide.watch_file_on_disk,
                                    i18n::tr("🔄 Sync (Auto-Reload Disk Changes)"),
                                );
                                if ui.button(i18n::tr("⇄ Recode HTML…")).clicked() {
                                    self.open_builtin_ide();
                                    self.embedded_ide.html_recode_modal_open = true;
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("↗ Pop Out IDE (New Window)")).clicked() {
                                    self.launch_standalone_ide_window();
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("🖨 Print Current Page…")).clicked() {
                                    self.print_current_page();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::tr("🗄 SQL Database Studio…")).clicked() {
                                    self.sql_studio.open = !self.sql_studio.open;
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("⬇ File Downloader")).clicked() {
                                    self.show_downloads_panel = !self.show_downloads_panel;
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("</> Live SML Source Drawer")).clicked() {
                                    self.show_source_editor = !self.show_source_editor;
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("❓ Help…")).clicked() {
                                    self.help_guide.open = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                                ui.checkbox(
                                    &mut self.hide_author_override,
                                    i18n::tr("Hide 'By' Author Header"),
                                );
                                ui.checkbox(
                                    &mut self.hide_theme_icon_override,
                                    i18n::tr("Hide Right Light/Dark Theme Icon"),
                                );
                            },
                        );
                        if menu_resp.inner.is_some() {
                            chrome_dropdown_open = true;
                        }
                        ui.visuals_mut().widgets = old_menu_widgets;
                        ui.spacing_mut().button_padding = old_menu_pad;
                        paint_neon_halo(
                            ui.painter(),
                            menu_resp.response.rect,
                            7.0_f32,
                            style_snap.cyan_neon,
                            style_snap.glow_intensity,
                            menu_resp.response.hovered(),
                        );

                        // 2. Back / Forward / Reload Compact Cosmic Icon Pills
                        if chrome_neon_pill(
                            ui,
                            "←",
                            style_snap.pill_text,
                            Some(style_snap.pill_bg),
                            style_snap.nav_icon_border,
                            &style_snap,
                            self.history_pos > 0,
                            true,
                            true,
                        )
                        .on_hover_text("Back")
                        .clicked()
                        {
                            self.navigate_back();
                        }
                        if chrome_neon_pill(
                            ui,
                            "→",
                            style_snap.pill_text,
                            Some(style_snap.pill_bg),
                            style_snap.nav_icon_border,
                            &style_snap,
                            self.history_pos + 1 < self.history.len(),
                            true,
                            true,
                        )
                        .on_hover_text("Forward")
                        .clicked()
                        {
                            self.navigate_forward();
                        }
                        if chrome_neon_pill(
                            ui,
                            "⟳",
                            style_snap.pill_text,
                            Some(style_snap.pill_bg),
                            style_snap.nav_icon_border,
                            &style_snap,
                            true,
                            true,
                            true,
                        )
                        .on_hover_text("Reload Space")
                        .clicked()
                        {
                            let cur = self.address_bar.clone();
                            self.navigate_internal(&cur, false);
                        }

                        // 3. Home (Cyan Neon), SpacePages (Violet Neon), Open (Violet Neon)
                        let home_lbl = if ultra_tight_bar {
                            "🏠".to_string()
                        } else {
                            i18n::tr("🏠 Home")
                        };
                        let home_target = self.chrome_style.effective_home_url().to_string();
                        let home_btn_resp = chrome_neon_pill(
                            ui,
                            &home_lbl,
                            style_snap.pill_text,
                            None,
                            style_snap.cyan_neon,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text(format!(
                            "Home ({}) — Right-click or use ☰ Menu to change Home address",
                            home_target
                        ));
                        if home_btn_resp.clicked() {
                            self.navigate_to(&home_target);
                        }
                        if home_btn_resp
                            .context_menu(|ui| {
                                chrome_dropdown_open = true;
                                ui.label(RichText::new(i18n::tr("🏠 Home Button Settings")).strong());
                                if ui
                                    .text_edit_singleline(&mut self.chrome_style.custom_home_url)
                                    .changed()
                                {
                                    self.maybe_persist_chrome_style();
                                }
                                if ui.button(i18n::tr("📌 Set Current Page as Home")).clicked() {
                                    self.chrome_style.custom_home_url = self.address_bar.clone();
                                    self.maybe_persist_chrome_style();
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("🔍 Set Home to Google")).clicked() {
                                    self.chrome_style.custom_home_url =
                                        "https://www.google.com".to_string();
                                    self.maybe_persist_chrome_style();
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("🌌 Reset to space://home.space")).clicked() {
                                    self.chrome_style.custom_home_url =
                                        "space://home.space".to_string();
                                    self.maybe_persist_chrome_style();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::tr("⚙ Open Home & SpacePages Settings…")).clicked() {
                                    self.show_home_spacepages_window = true;
                                    ui.close_menu();
                                }
                            })
                            .is_some()
                        {
                            chrome_dropdown_open = true;
                        }

                        let pages_lbl = if ultra_tight_bar {
                            "📒"
                        } else if very_tight_bar {
                            "📒 Pages"
                        } else if self.chrome_style.use_custom_spacepages {
                            "📒 My Space"
                        } else {
                            "📒 SpacePages"
                        };
                        let spacepages_target =
                            self.chrome_style.effective_spacepages_url().to_string();
                        let spacepages_tip = if self.chrome_style.use_custom_spacepages {
                            format!(
                                "Open Your Custom .space Page ({}) — Right-click or use ☰ Menu to toggle SpacePages Directory",
                                spacepages_target
                            )
                        } else {
                            "Open SpacePages Decentralized Directory (space://spacelist.space) — Right-click or use ☰ Menu to toggle your own .space page".to_string()
                        };
                        let pages_btn_resp = chrome_neon_pill(
                            ui,
                            pages_lbl,
                            style_snap.pill_text,
                            None,
                            style_snap.violet_neon,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text(spacepages_tip);
                        if pages_btn_resp.clicked() {
                            self.navigate_to(&spacepages_target);
                        }
                        if pages_btn_resp
                            .context_menu(|ui| {
                                chrome_dropdown_open = true;
                                ui.label(RichText::new(i18n::tr("📒 SpacePages Button Mode")).strong());
                                if ui
                                    .checkbox(
                                        &mut self.chrome_style.use_custom_spacepages,
                                        i18n::tr("Toggle to My Own .space Page"),
                                    )
                                    .changed()
                                {
                                    self.maybe_persist_chrome_style();
                                }
                                if ui
                                    .text_edit_singleline(
                                        &mut self.chrome_style.custom_spacepages_url,
                                    )
                                    .changed()
                                {
                                    self.chrome_style.use_custom_spacepages = true;
                                    self.maybe_persist_chrome_style();
                                }
                                if ui
                                    .add_enabled(
                                        !self.dialog_queue.is_busy(),
                                        egui::Button::new(i18n::tr("📂 Pick Local .space File…")),
                                    )
                                    .clicked()
                                {
                                    self.open_pick_custom_spacepages_dialog();
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("📌 Use Current Page as My .space Page")).clicked() {
                                    self.chrome_style.custom_spacepages_url =
                                        self.address_bar.clone();
                                    self.chrome_style.use_custom_spacepages = true;
                                    self.maybe_persist_chrome_style();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::tr("⚙ Open Home & SpacePages Settings…")).clicked() {
                                    self.show_home_spacepages_window = true;
                                    ui.close_menu();
                                }
                            })
                            .is_some()
                        {
                            chrome_dropdown_open = true;
                        }
                        let open_lbl = if ultra_tight_bar {
                            "📂".to_string()
                        } else {
                            i18n::tr("📂 Open")
                        };
                        if chrome_neon_pill(
                            ui,
                            &open_lbl,
                            style_snap.pill_text,
                            None,
                            style_snap.violet_neon,
                            &style_snap,
                            !self.dialog_queue.is_busy(),
                            tight_bar,
                            true,
                        )
                        .on_hover_text("Open .space, .sml, .sml.md, or .html file")
                        .clicked()
                        {
                            self.open_local_file_dialog();
                        }

                        // 4. Luminous Electric-Cyan Address Bar Capsule (dynamically sized to exact right-bar width)
                        let enter_pressed_before = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let cur_mesh_st = self.current_mesh_status();
                        let pending_mesh_n = self.packet_queue.pending_count();
                        let (mesh_badge_lbl, mesh_badge_tip, mesh_badge_code) =
                            mesh_status_badge_spec(
                                &cur_mesh_st,
                                ultra_tight_bar,
                                very_tight_bar,
                                pending_mesh_n,
                            );
                        let right_key = egui::Id::new((
                            "space_browser_row1_right_w",
                            tight_bar,
                            very_tight_bar,
                            ultra_tight_bar,
                            self.downloader.active_count() > 0,
                            self.active_nav_url.is_some(),
                            self.show_source_editor,
                            mesh_badge_code,
                            pending_mesh_n > 0,
                        ));
                        let fallback_right_w = if ultra_tight_bar {
                            268.0_f32
                        } else if very_tight_bar {
                            524.0_f32
                        } else if tight_bar {
                            622.0_f32
                        } else {
                            702.0_f32
                        } + if self.active_nav_url.is_some() {
                            64.0_f32
                        } else {
                            0.0_f32
                        };
                        let cached_right_w: Option<f32> = ctx.data_mut(|d| d.get_temp(right_key));
                        let right_reserved_w = cached_right_w.unwrap_or(fallback_right_w);
                        let addr_desired_w =
                            (ui.available_width() - right_reserved_w - 8.0_f32).max(76.0_f32);

                        let addr_focused_pre = ctx.memory(|m| m.has_focus(addr_bar_id));
                        let pill_stroke_w = if addr_focused_pre { 2.0_f32 } else { 1.5_f32 };
                        let pill_pad_x = if ultra_tight_bar { 12.0_f32 } else { 16.0_f32 };
                        let pill_pad_y = 6.0_f32;
                        let pill_rounding = 16.0_f32;
                        let inner_edit_w = (addr_desired_w
                            - pill_pad_x * 2.0_f32
                            - pill_stroke_w * 2.0_f32
                            - 2.0_f32)
                            .max(36.0_f32);
                        let addr_font_px = if ultra_tight_bar { 14.0_f32 } else { 15.5_f32 };

                        let pill_frame_resp = egui::Frame::none()
                            .fill(style_snap.address_bg)
                            .rounding(Rounding::same(pill_rounding))
                            .inner_margin(egui::Margin::symmetric(pill_pad_x, pill_pad_y))
                            .stroke(Stroke::new(pill_stroke_w, style_snap.address_border))
                            .show(ui, |ui| {
                                ui.set_max_width(inner_edit_w);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.address_bar)
                                        .id(addr_bar_id)
                                        .frame(false)
                                        .font(egui::FontId::proportional(addr_font_px))
                                        .text_color(style_snap.address_text)
                                        .margin(egui::Margin::symmetric(1.0_f32, 1.0_f32))
                                        .vertical_align(egui::Align::Center)
                                        .hint_text("Enter space://, https://, or local path — press Enter or right-click to Paste…")
                                        .desired_width(inner_edit_w),
                                )
                            });
                        let addr_response = pill_frame_resp.inner;
                        let pill_outer_resp =
                            pill_frame_resp.response.interact(egui::Sense::click());
                        if pill_outer_resp.hovered() || addr_response.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::Text);
                        }
                        if pill_outer_resp.clicked() && !addr_response.has_focus() {
                            addr_response.request_focus();
                        }

                        let right_controls_start_x = ui.cursor().min.x;

                        if style_snap.is_chrome_dark() {
                            paint_neon_halo(
                                ui.painter(),
                                pill_outer_resp.rect,
                                pill_rounding,
                                style_snap.address_border,
                                (style_snap.glow_intensity * 1.15_f32).min(1.5_f32),
                                addr_response.has_focus()
                                    || addr_response.hovered()
                                    || pill_outer_resp.hovered(),
                            );
                        }

                        // Right-click mouse context menu on the Address Bar (both text & pill margin)!
                        let mut paste_and_go_target: Option<String> = None;
                        let mut ctx_menu_rendered = false;
                        let mut render_addr_ctx_menu = |ui: &mut egui::Ui| {
                            ctx_menu_rendered = true;
                            if ui.button(i18n::tr("🚀 Paste & Go")).clicked() {
                                if let Some(clip) = read_os_clipboard() {
                                    let url_line =
                                        clip.lines().next().unwrap_or("").trim().to_string();
                                    if !url_line.is_empty() {
                                        self.address_bar = url_line.clone();
                                        paste_and_go_target = Some(url_line);
                                    }
                                }
                                ui.close_menu();
                            }
                            if ui.button(i18n::tr("📋 Paste Link")).clicked() {
                                if let Some(clip) = read_os_clipboard() {
                                    let url_line =
                                        clip.lines().next().unwrap_or("").trim().to_string();
                                    if !url_line.is_empty() {
                                        self.address_bar = url_line;
                                        addr_response.request_focus();
                                    }
                                }
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button(i18n::tr("📄 Copy Address")).clicked() {
                                write_os_clipboard(ctx, &self.address_bar);
                                ui.close_menu();
                            }
                            if ui.button(i18n::tr("✂ Cut")).clicked() {
                                write_os_clipboard(ctx, &self.address_bar);
                                self.address_bar.clear();
                                addr_response.request_focus();
                                ui.close_menu();
                            }
                            if ui.button(i18n::tr("✖ Clear")).clicked() {
                                self.address_bar.clear();
                                addr_response.request_focus();
                                ui.close_menu();
                            }
                        };
                        let addr_ctx_a = addr_response
                            .context_menu(&mut render_addr_ctx_menu)
                            .is_some();
                        let addr_ctx_b = pill_outer_resp
                            .context_menu(&mut render_addr_ctx_menu)
                            .is_some();
                        if ctx_menu_rendered || addr_ctx_a || addr_ctx_b {
                            chrome_dropdown_open = true;
                        }

                        let enter_submitted =
                            (addr_response.lost_focus() || addr_response.has_focus())
                                && (enter_pressed_before
                                    || ui.input(|i| i.key_pressed(egui::Key::Enter)));

                        // Step 6: Mesh Status Badge right next to the URL Capsule Bar
                        let (mesh_fg, mesh_border) = match &cur_mesh_st {
                            MeshStatus::StandardWeb => {
                                (style_snap.pill_text, style_snap.nav_icon_border)
                            }
                            MeshStatus::VerifiedOnline(_) => {
                                if style_snap.is_chrome_dark() {
                                    (
                                        Color32::from_rgb(52, 211, 153),
                                        Color32::from_rgb(16, 185, 129),
                                    )
                                } else {
                                    (
                                        Color32::from_rgb(5, 150, 105),
                                        Color32::from_rgb(5, 150, 105),
                                    )
                                }
                            }
                            MeshStatus::ServingMirror => {
                                if style_snap.is_chrome_dark() {
                                    (
                                        Color32::from_rgb(251, 191, 36),
                                        Color32::from_rgb(245, 158, 11),
                                    )
                                } else {
                                    (
                                        Color32::from_rgb(180, 83, 9),
                                        Color32::from_rgb(217, 119, 6),
                                    )
                                }
                            }
                            MeshStatus::OfflineQueued => {
                                if style_snap.is_chrome_dark() {
                                    (
                                        Color32::from_rgb(251, 146, 60),
                                        Color32::from_rgb(249, 115, 22),
                                    )
                                } else {
                                    (
                                        Color32::from_rgb(194, 65, 12),
                                        Color32::from_rgb(234, 88, 12),
                                    )
                                }
                            }
                        };
                        let mesh_badge_tr = i18n::tr(&mesh_badge_lbl);
                        let mesh_badge_resp = chrome_neon_pill(
                            ui,
                            &mesh_badge_tr,
                            mesh_fg,
                            Some(style_snap.pill_bg),
                            mesh_border,
                            &style_snap,
                            true,
                            true,
                            true,
                        )
                        .on_hover_text(&mesh_badge_tip);
                        if mesh_badge_resp.clicked() {
                            if let MeshStatus::VerifiedOnline(pk) = &cur_mesh_st {
                                let pk_hex = pubkey_to_hex(pk);
                                write_os_clipboard(ctx, &pk_hex);
                                self.status_toast = format!(
                                    "🛡 Copied verified peer Ed25519 public key: {}",
                                    pk_hex
                                );
                            } else {
                                self.status_toast = mesh_badge_tip.replace('\n', " • ");
                            }
                        }

                        // 5. Warm Amber/Gold Filled 'Go' Pill Button
                        let go_lbl = i18n::tr("Go");
                        let go_clicked = chrome_neon_pill(
                            ui,
                            &go_lbl,
                            style_snap.go_text,
                            Some(style_snap.go_fill),
                            style_snap.go_border,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .clicked();

                        if let Some(go_url) = paste_and_go_target {
                            self.navigate_to(&go_url);
                        } else if enter_submitted || go_clicked {
                            let t = self.address_bar.clone();
                            self.navigate_to(&t);
                        }
                        if self.active_nav_url.is_some()
                            && chrome_neon_pill(
                                ui,
                                i18n::tr("✖ Stop"),
                                Color32::from_rgb(254, 202, 202),
                                None,
                                Color32::from_rgb(248, 113, 113),
                                &style_snap,
                                true,
                                true,
                                true,
                            )
                            .on_hover_text("Cancel loading remote page")
                            .clicked()
                        {
                            self.cancel_async_navigation();
                        }

                        // 6. Star Favorite Toggle (Left-click: Add/Remove Favorite | Right-click: Open All Favorites)
                        let is_bookmarked = self.favorites.is_favorited(&self.address_bar);
                        let star_resp = chrome_neon_pill(
                            ui,
                            if is_bookmarked { "★" } else { "☆" },
                            if is_bookmarked {
                                style_snap.ide_gold
                            } else {
                                style_snap.pill_text
                            },
                            Some(style_snap.pill_bg),
                            if is_bookmarked {
                                style_snap.ide_gold
                            } else {
                                style_snap.nav_icon_border
                            },
                            &style_snap,
                            true,
                            true,
                            true,
                        )
                        .on_hover_text(
                            "Click to add/remove Favorite • Right-click to open All Favorites & Import",
                        );
                        if star_resp.clicked() {
                            let label = self.current_page_title();
                            let added = self.favorites.toggle_favorite(&label, &self.address_bar);
                            self.maybe_persist_favorites();
                            self.status_toast = if added {
                                format!("★ Added '{}' to Favorites", label)
                            } else {
                                format!("☆ Removed '{}' from Favorites", self.address_bar)
                            };
                        }
                        if star_resp
                            .context_menu(|ui| {
                                chrome_dropdown_open = true;
                                if ui.button(i18n::tr("★ Open All Favorites & Import…")).clicked() {
                                    self.vault_ui.open = true;
                                    self.vault_ui.active_tab = VaultTab::Favorites;
                                    ui.close_menu();
                                }
                                if ui.button(i18n::tr("🔑 Open Passwords Manager…")).clicked() {
                                    self.vault_ui.open = true;
                                    self.vault_ui.active_tab = VaultTab::Passwords;
                                    ui.close_menu();
                                }
                            })
                            .is_some()
                        {
                            chrome_dropdown_open = true;
                        }

                        // 7. Second Dropdown Menu: '🛠 Editing Tools' (replaces '🔤 Font: @theme', keeping Font:@theme inside!)
                        if !ultra_tight_bar {
                            let old_et_widgets = ui.visuals().widgets.clone();
                            let old_et_pad = ui.spacing().button_padding;
                            {
                                let w = &mut ui.visuals_mut().widgets;
                                w.inactive.weak_bg_fill = style_snap.pill_bg;
                                w.inactive.bg_fill = style_snap.pill_bg;
                                w.inactive.rounding = Rounding::same(7.0_f32);
                                w.inactive.bg_stroke =
                                    Stroke::new(1.0_f32, style_snap.nav_icon_border);
                                w.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(
                                    style_snap.pill_bg.r().saturating_add(22),
                                    style_snap.pill_bg.g().saturating_add(24),
                                    style_snap.pill_bg.b().saturating_add(30),
                                    245,
                                );
                                w.hovered.bg_fill = w.hovered.weak_bg_fill;
                                w.hovered.rounding = Rounding::same(7.0_f32);
                                w.hovered.bg_stroke =
                                    Stroke::new(1.2_f32, style_snap.cyan_neon);
                                w.open = w.hovered;
                            }
                            ui.spacing_mut().button_padding = if tight_bar {
                                Vec2::new(7.0_f32, 3.5_f32)
                            } else {
                                Vec2::new(9.0_f32, 4.0_f32)
                            };
                            let tools_lbl = if very_tight_bar {
                                i18n::tr("🛠 Tools")
                            } else {
                                i18n::tr("🛠 Editing Tools")
                            };
                            let et_resp = ui.menu_button(
                                RichText::new(tools_lbl)
                                    .size(if tight_bar { 11.4_f32 } else { 12.0_f32 })
                                    .color(style_snap.pill_text)
                                    .strong(),
                                |ui| {
                                    chrome_dropdown_open = true;
                                    ui.set_min_width(245.0_f32);

                                    let cur_font_lbl = if self.font_override == "auto" {
                                        "🔤 Font: @theme".to_string()
                                    } else {
                                        format!("🔤 Font: {}", self.font_override)
                                    };
                                    ui.menu_button(cur_font_lbl, |ui| {
                                        chrome_dropdown_open = true;
                                        ui.set_min_width(210.0_f32);
                                        if ui
                                            .selectable_label(
                                                self.font_override == "auto",
                                                "Auto (@theme)",
                                            )
                                            .clicked()
                                        {
                                            self.font_override = "auto".to_string();
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        for spec in STANDARD_FONTS {
                                            if ui
                                                .selectable_label(
                                                    self.font_override == spec.canonical,
                                                    spec.display_label,
                                                )
                                                .on_hover_text(spec.description)
                                                .clicked()
                                            {
                                                self.font_override = spec.canonical.to_string();
                                                ui.close_menu();
                                            }
                                        }
                                    });

                                    ui.separator();
                                    if ui.button(i18n::tr("🖨 Print…")).clicked() {
                                        self.print_current_page();
                                        ui.close_menu();
                                    }
                                    if ui.button(i18n::tr("☑ Select All")).clicked() {
                                        self.select_all_current_page(ctx);
                                        ui.close_menu();
                                    }
                                    if ui.button(i18n::tr("✓ Spellchecker…")).clicked() {
                                        let scan_txt = if self.web_url_mode {
                                            self.pending_html_for_ide
                                                .as_ref()
                                                .map(|(h, _)| h.clone())
                                                .unwrap_or_else(|| self.raw_sml.clone())
                                        } else {
                                            self.raw_sml.clone()
                                        };
                                        self.spellchecker.scan_sml_or_text(&scan_txt);
                                        self.spellchecker.open = true;
                                        ui.close_menu();
                                    }
                                    if ui.button(i18n::tr("😀 Emoji & Symbols…")).clicked() {
                                        self.emoji_palette.open = true;
                                        ui.close_menu();
                                    }
                                    if ui.button(i18n::tr("🔍 Find…  (⌘F)")).clicked() {
                                        self.show_find_bar = true;
                                        ui.close_menu();
                                    }

                                    let hist_snap = self.history.clone();
                                    let hist_pos = self.history_pos;
                                    ui.menu_button(
                                        format!("🕘 {} ({})", i18n::tr("History"), hist_snap.len()),
                                        |ui| {
                                            chrome_dropdown_open = true;
                                            ui.set_min_width(260.0_f32);
                                            if ui.button(i18n::tr("🕘 Open Full History Window…")).clicked() {
                                                self.history_win.open = true;
                                                ui.close_menu();
                                            }
                                            if ui.button("🗑 Clear History").clicked() {
                                                let cur = self.address_bar.clone();
                                                self.history = vec![cur];
                                                self.history_pos = 0;
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            egui::ScrollArea::vertical()
                                                .max_height(260.0_f32)
                                                .show(ui, |ui| {
                                                    for (idx, h_url) in
                                                        hist_snap.iter().enumerate().rev()
                                                    {
                                                        let lbl = if idx == hist_pos {
                                                            format!("▶ {}", h_url)
                                                        } else {
                                                            format!("   {}", h_url)
                                                        };
                                                        if ui.button(lbl).clicked() {
                                                            self.history_pos = idx;
                                                            let target = h_url.clone();
                                                            self.navigate_internal(&target, false);
                                                            ui.close_menu();
                                                        }
                                                    }
                                                });
                                        },
                                    );

                                    if self.web_url_mode {
                                        ui.separator();
                                        if ui
                                            .button(
                                                RichText::new("⇄ Convert HTML Page to .space")
                                                    .color(Color32::from_rgb(56, 189, 248))
                                                    .strong(),
                                            )
                                            .clicked()
                                        {
                                            let _ = self.convert_active_html_to_space_in_browser();
                                            ui.close_menu();
                                        }
                                    }

                                    ui.separator();
                                    if ui
                                        .button(
                                            RichText::new("🎨 Zen Picture Studio…")
                                                .color(Color32::from_rgb(245, 197, 66))
                                                .strong(),
                                        )
                                        .clicked()
                                    {
                                        self.zen_studio.open = true;
                                        ui.close_menu();
                                    }
                                    if ui.button("❓ Help…").clicked() {
                                        self.help_guide.open = true;
                                        ui.close_menu();
                                    }
                                },
                            );
                            if et_resp.inner.is_some() {
                                chrome_dropdown_open = true;
                            }
                            ui.visuals_mut().widgets = old_et_widgets;
                            ui.spacing_mut().button_padding = old_et_pad;
                        }

                        // 8. Downloads (Violet Neon), Search, SQL (Cyan Neon), IDE (Gold Neon), Studio (Violet Neon)
                        let active_file_dls = self.downloader.active_count();
                        let dl_btn_label = if ultra_tight_bar {
                            if active_file_dls > 0 {
                                format!("⬇{}", active_file_dls)
                            } else {
                                "⬇".to_string()
                            }
                        } else if very_tight_bar {
                            if active_file_dls > 0 {
                                format!("⬇ ({})", active_file_dls)
                            } else {
                                i18n::tr("⬇ Files")
                            }
                        } else if active_file_dls > 0 {
                            format!("⬇ {} ({})", i18n::tr("Downloads"), active_file_dls)
                        } else {
                            i18n::tr("⬇ Downloads")
                        };
                        if chrome_neon_pill(
                            ui,
                            dl_btn_label,
                            style_snap.pill_text,
                            None,
                            style_snap.violet_neon,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text(
                            "File Downloader — Save to ~/Downloads or pick any folder",
                        )
                        .clicked()
                        {
                            self.show_downloads_panel = !self.show_downloads_panel;
                        }

                        if chrome_neon_pill(
                            ui,
                            "🔍",
                            style_snap.pill_text,
                            Some(style_snap.pill_bg),
                            style_snap.nav_icon_border,
                            &style_snap,
                            true,
                            true,
                            false,
                        )
                        .on_hover_text("Find in Space (⌘F)")
                        .clicked()
                        {
                            self.show_find_bar = !self.show_find_bar;
                        }

                        let sql_lbl = if ultra_tight_bar { "🗄" } else { "🗄 SQL" };
                        if chrome_neon_pill(
                            ui,
                            sql_lbl,
                            style_snap.sql_neon,
                            None,
                            style_snap.sql_neon,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text(
                            "Connect to SQLite, PostgreSQL, MySQL, or HTTP JSON SQL Database",
                        )
                        .clicked()
                        {
                            self.sql_studio.open = !self.sql_studio.open;
                        }

                        let ide_lbl = if ultra_tight_bar { "⊞" } else { "⊞ IDE" };
                        let ide_btn_resp = chrome_neon_pill(
                            ui,
                            ide_lbl,
                            style_snap.ide_gold,
                            None,
                            style_snap.ide_gold,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text(
                            "Click to open SpaceIDE (Visual + Live Code) • Right-click to launch Standalone SpaceIDE window",
                        );
                        if ide_btn_resp.clicked() {
                            self.open_builtin_ide();
                        }
                        if ide_btn_resp
                            .context_menu(|ui| {
                                chrome_dropdown_open = true;
                                if ui
                                    .button(i18n::tr("⊞ Open Built-in SpaceIDE (Split View)"))
                                    .clicked()
                                {
                                    self.open_builtin_ide();
                                    ui.close_menu();
                                }
                                if ui
                                    .button(i18n::tr("🪟 Launch Standalone SpaceIDE Window"))
                                    .clicked()
                                {
                                    self.launch_standalone_ide_window();
                                    ui.close_menu();
                                }
                            })
                            .is_some()
                        {
                            chrome_dropdown_open = true;
                        }

                        let studio_lbl = if ultra_tight_bar {
                            if self.show_source_editor {
                                "✖".to_string()
                            } else {
                                "</>".to_string()
                            }
                        } else if self.show_source_editor {
                            i18n::tr("✖ Studio")
                        } else {
                            i18n::tr("</> Studio")
                        };
                        if chrome_neon_pill(
                            ui,
                            studio_lbl,
                            style_snap.pill_text,
                            None,
                            style_snap.studio_neon,
                            &style_snap,
                            true,
                            tight_bar,
                            true,
                        )
                        .on_hover_text("Quick Live SML Source Drawer")
                        .clicked()
                        {
                            self.show_source_editor = !self.show_source_editor;
                        }

                        let measured_right_w =
                            (ui.min_rect().right() - right_controls_start_x).max(160.0_f32);
                        if cached_right_w
                            .map(|prev| (prev - measured_right_w).abs() > 2.0_f32)
                            .unwrap_or(true)
                        {
                            ctx.data_mut(|d| d.insert_temp(right_key, measured_right_w));
                            ctx.request_repaint();
                        }
                    });

                    // Row 2: Pinned Favorites Neon Pills + Right Zoom Capsule Group
                    ui.add_space(4.5_f32);
                    ui.horizontal(|ui| {
                        ui.set_max_width(header_inner_w);
                        ui.set_max_height(30.0_f32);
                        ui.spacing_mut().item_spacing.x = 6.0_f32;
                        let zoom_reserve_w = if self.show_find_bar {
                            285.0_f32
                        } else {
                            138.0_f32
                        };
                        let pinned_snapshot: Vec<_> =
                            self.favorites.pinned_entries().cloned().collect();
                        for fav in pinned_snapshot {
                            if ui.available_width() < zoom_reserve_w + 96.0_f32 {
                                break;
                            }
                            let pill_resp = chrome_neon_pill(
                                ui,
                                &fav.title,
                                style_snap.pill_text,
                                None,
                                style_snap.fav_pill_neon,
                                &style_snap,
                                true,
                                true,
                                false,
                            )
                            .on_hover_text(format!(
                                "{} — Right-click to Unpin, Remove, or Open All Favorites",
                                fav.url
                            ));
                            if pill_resp.clicked() {
                                self.navigate_to(&fav.url);
                            }
                            if pill_resp
                                .context_menu(|ui| {
                                    chrome_dropdown_open = true;
                                    if ui.button("➕ Open in New Tab").clicked() {
                                        self.open_link_in_new_tab(&fav.url);
                                        ui.close_menu();
                                    }
                                    if ui.button("🚀 Open").clicked() {
                                        self.navigate_to(&fav.url);
                                        ui.close_menu();
                                    }
                                    if ui.button("📌 Unpin from Top Bar").clicked() {
                                        self.favorites.set_pinned(fav.id, false);
                                        self.maybe_persist_favorites();
                                        ui.close_menu();
                                    }
                                    if ui.button("🗑 Remove Favorite").clicked() {
                                        self.favorites.remove_by_id(fav.id);
                                        self.maybe_persist_favorites();
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button("★ All Favorites & Import…").clicked() {
                                        self.vault_ui.open = true;
                                        self.vault_ui.active_tab = VaultTab::Favorites;
                                        ui.close_menu();
                                    }
                                })
                                .is_some()
                            {
                                chrome_dropdown_open = true;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0_f32;
                            if chrome_neon_pill(
                                ui,
                                "+",
                                style_snap.pill_text,
                                Some(style_snap.pill_bg),
                                style_snap.nav_icon_border,
                                &style_snap,
                                true,
                                true,
                                false,
                            )
                            .on_hover_text("Zoom In (+10%)")
                            .clicked()
                            {
                                let z = self.zoom + 0.10_f32;
                                self.set_zoom(ctx, z);
                            }
                            if chrome_neon_pill(
                                ui,
                                format!("{:.0}%", self.zoom * 100.0_f32),
                                style_snap.pill_text,
                                Some(style_snap.pill_bg),
                                style_snap.nav_icon_border,
                                &style_snap,
                                true,
                                true,
                                false,
                            )
                            .on_hover_text("Reset Zoom to 100%")
                            .clicked()
                            {
                                self.set_zoom(ctx, 1.0_f32);
                            }
                            if chrome_neon_pill(
                                ui,
                                "−",
                                style_snap.pill_text,
                                Some(style_snap.pill_bg),
                                style_snap.nav_icon_border,
                                &style_snap,
                                true,
                                true,
                                false,
                            )
                            .on_hover_text("Zoom Out (−10%)")
                            .clicked()
                            {
                                let z = self.zoom - 0.10_f32;
                                self.set_zoom(ctx, z);
                            }
                            if self.show_find_bar {
                                let enter_find = ui.input(|i| i.key_pressed(egui::Key::Enter));
                                let can_back = self.history_pos > 0;
                                let can_fwd = self.history_pos + 1 < self.history.len();
                                let find_resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.find_query)
                                        .hint_text("Find text…")
                                        .desired_width(140.0_f32),
                                );
                                Self::attach_text_context_menu(
                                    ctx,
                                    &find_resp,
                                    &mut self.find_query,
                                    true,
                                    can_back,
                                    can_fwd,
                                    &mut self.pending_page_ctx_action,
                                );
                                if self.web_url_mode
                                    && !self.find_query.trim().is_empty()
                                    && (find_resp.changed() || enter_find)
                                {
                                    if let Some(wv) = &self.active_webview {
                                        let safe_q = self
                                            .find_query
                                            .trim()
                                            .replace('\\', "\\\\")
                                            .replace('\'', "\\'");
                                        let _ = wv.evaluate_script(&format!(
                                            "try {{ window.find('{}', false, false, true); }} catch(e) {{}}",
                                            safe_q
                                        ));
                                    }
                                }
                            }
                        });
                    });
                });

                // Paint exact cosmic nebula + starlight OR solid colour OR custom picture backdrop behind both rows!
                let full_header_rect = Rect::from_min_max(
                    Pos2::new(0.0_f32, 0.0_f32),
                    Pos2::new(ctx.screen_rect().right(), ui.min_rect().bottom() + 7.0_f32),
                );
                let custom_header_tex = style_snap
                    .header_bg_image_path
                    .as_deref()
                    .and_then(|p| {
                        let resolved_banner = self.resolve_chrome_banner_src(p);
                        self.request_or_get_texture_with_mode(ctx, &resolved_banner, false)
                    })
                    .map(|t| (t.id(), t.size_vec2()));
                ui.painter().set(
                    header_bg_idx,
                    build_cosmic_backdrop_shape_with_texture(
                        full_header_rect,
                        0.0_f32,
                        &style_snap,
                        custom_header_tex,
                        true,
                    ),
                );
            });

        egui::TopBottomPanel::bottom("browser_floating_dock")
            .frame(
                egui::Frame::none()
                    .fill(self.chrome_style.dock_bg)
                    .inner_margin(egui::Margin::symmetric(20.0_f32, 8.0_f32)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.web_url_mode {
                        ui.label(
                            RichText::new(format!("🌐 WebView: {}", self.current_page_title()))
                                .font(resolve_font_id(&self.theme.font_body, 12.5_f32))
                                .color(self.chrome_style.dock_accent)
                                .strong(),
                        );
                    } else {
                        if ui
                            .button(if self.is_playing { "⏸" } else { "▶" })
                            .clicked()
                        {
                            let title = self.active_track_title.clone();
                            let src = self.active_track_src.clone();
                            self.toggle_track(&title, &src);
                        }
                        ui.label(
                            RichText::new(&self.active_track_title)
                                .font(resolve_font_id(&self.theme.font_body, 13.0_f32))
                                .color(self.chrome_style.dock_accent)
                                .strong(),
                        );
                        ui.separator();
                        if ui
                            .small_button(if self.ambient_active {
                                "🔊 Ambient On"
                            } else {
                                "🔇 Ambient Off"
                            })
                            .clicked()
                        {
                            self.ambient_active = !self.ambient_active;
                            self.play_ambient();
                        }
                    }

                    let active_img_loads = self.in_flight_images.load(Ordering::Relaxed);
                    let active_file_dls = self.downloader.active_count();
                    if active_img_loads > 0 || active_file_dls > 0 {
                        ui.separator();
                        ui.spinner();
                        let msg = if active_file_dls > 0 {
                            format!("Downloading {} file(s)…", active_file_dls)
                        } else {
                            format!("Loading {} image(s)…", active_img_loads)
                        };
                        ui.label(
                            RichText::new(msg)
                                .font(resolve_font_id(&self.theme.font_body, 11.5_f32))
                                .color(self.chrome_style.dock_accent),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(&self.status_toast)
                                .font(resolve_font_id(&self.theme.font_body, 11.5_f32))
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                });
            });

        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::T)) {
            self.show_left_tab_bar = true;
            self.open_new_tab(None, true);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::P)) {
            self.print_current_page();
        }
        self.render_left_tab_bar(ctx);
        self.render_studio_drawer(ctx);
        self.render_downloads_drawer(ctx);
        self.render_home_and_spacepages_window(ctx);
        match self.print_studio.render_window(ctx) {
            PrintStudioAction::None => {}
            PrintStudioAction::PrintedToast(msg) => {
                self.status_toast = msg;
            }
            PrintStudioAction::TriggerInAppNativePrintSheet(html_path) => {
                if self.web_url_mode {
                    if let Some(wv) = &self.active_webview {
                        if wv.print().is_err() {
                            let _ = wv.evaluate_script("window.print();");
                        }
                    }
                    self.print_studio.open = false;
                    self.status_toast =
                        "🪟 Opened native OS Print sheet inside SpaceBrowser".into();
                } else {
                    self.pending_in_app_print_sheet = Some(html_path);
                    self.print_studio.open = false;
                    self.status_toast =
                        "🪟 Opening native OS Print sheet inside SpaceBrowser…".into();
                }
            }
        }
        let _ = self
            .sql_studio
            .show_window(ctx, false, Some(&self.current_base_dir));

        // Interactive Restyle & Colour Studio Window
        match render_restyle_window(
            ctx,
            &mut self.show_restyle_window,
            &mut self.chrome_style,
            self.dialog_queue.is_busy(),
        ) {
            RestyleAction::None => {}
            RestyleAction::Changed => {
                self.apply_chrome_page_theme_override_if_enabled();
                self.maybe_persist_chrome_style();
            }
            RestyleAction::RequestLoadJsonDialog => {
                self.open_load_chrome_theme_dialog();
            }
            RestyleAction::RequestSaveJsonDialog => {
                self.open_save_chrome_theme_dialog();
            }
            RestyleAction::RequestPickBgImageDialog => {
                self.open_pick_header_bg_image_dialog();
            }
            RestyleAction::StampIntoPageSml => {
                self.stamp_chrome_page_colours_into_sml();
            }
        }

        // Editing Tools Floating Windows (Spellchecker, Emoji & Symbols, History, Help, Zen Picture Studio)
        if self.spellchecker.render_window(ctx, &mut self.raw_sml) {
            self.reparse();
            self.status_toast = "✓ Updated spelling in .space SML document".into();
        }
        if let Some(sym) = self.emoji_palette.render_window(ctx) {
            if self.show_source_editor && !self.web_url_mode {
                self.raw_sml.push_str(&sym);
            } else if self.show_find_bar {
                self.find_query.push_str(&sym);
            }
            self.status_toast = format!("😀 Copied '{}' to clipboard", sym);
        }
        let hist_clone = self.history.clone();
        let hist_pos_cur = self.history_pos;
        if let Some(h_act) = self.history_win.render_window(ctx, &hist_clone, hist_pos_cur) {
            match h_act {
                HistoryWindowAction::JumpToIndex(idx) => {
                    if let Some(target) = self.history.get(idx).cloned() {
                        self.history_pos = idx;
                        self.navigate_internal(&target, false);
                    }
                }
                HistoryWindowAction::ClearHistory => {
                    let cur = self.address_bar.clone();
                    self.history = vec![cur];
                    self.history_pos = 0;
                    self.status_toast = "🗑 Cleared browsing history".into();
                }
            }
        }
        self.help_guide.render_window(ctx);
        match self.zen_studio.render_window(ctx) {
            ZenStudioAction::None => {}
            ZenStudioAction::LoadTemplateSml { name, sml } => {
                self.web_url_mode = false;
                if let Some(wv) = &self.active_webview {
                    let _ = wv.set_visible(false);
                }
                self.address_bar = format!(
                    "space://zen_template_{}.space",
                    name.to_ascii_lowercase().replace(' ', "_")
                );
                self.raw_sml = sml;
                self.reparse();
                self.zen_studio.open = false;
                self.open_builtin_ide();
                self.status_toast =
                    format!("🎨 Loaded '{}' in SpaceIDE — edit pictures & text!", name);
            }
            ZenStudioAction::InsertNode(new_node) => {
                self.open_builtin_ide();
                self.embedded_ide.insert_visual_node_from_zen(new_node);
                self.zen_studio.open = false;
            }
        }

        // Interactive All Favorites & Passwords Manager Window
        let cur_title = self.current_page_title();
        let cur_url = self.address_bar.clone();
        match render_favorites_and_passwords_window(
            ctx,
            &mut self.vault_ui,
            &mut self.favorites,
            &mut self.passwords,
            &cur_title,
            &cur_url,
            self.dialog_queue.is_busy(),
        ) {
            VaultUiAction::None => {}
            VaultUiAction::Navigate(target) => {
                self.navigate_to(&target);
            }
            VaultUiAction::NavigateAndAutofill {
                url,
                username,
                password,
            } => {
                self.pending_autofill = Some((username.clone(), password.clone()));
                self.navigate_to(&url);
                autofill_sml_state(&mut self.state, &username, &password);
                if let Some(wv) = &self.active_webview {
                    let _ = wv.evaluate_script(&build_webview_autofill_script(&username, &password));
                }
                self.status_toast = format!("🚀 Opened {} & queued credential autofill", url);
            }
            VaultUiAction::CopyText(text, msg) => {
                write_os_clipboard(ctx, &text);
                self.status_toast = msg;
            }
            VaultUiAction::RequestImportBookmarksDialog => {
                self.open_import_bookmarks_dialog();
            }
            VaultUiAction::RequestExportBookmarksDialog => {
                self.open_export_bookmarks_dialog();
            }
            VaultUiAction::RequestImportPasswordsDialog => {
                self.open_import_passwords_dialog();
            }
            VaultUiAction::RequestExportPasswordsDialog => {
                self.open_export_passwords_dialog();
            }
            VaultUiAction::FavoritesChanged(msg) => {
                self.maybe_persist_favorites();
                self.status_toast = msg;
            }
            VaultUiAction::PasswordsChanged(msg) => {
                self.maybe_persist_passwords();
                self.status_toast = msg;
            }
            VaultUiAction::Toast(msg) => {
                self.status_toast = msg;
            }
        }

        let is_web_layout = self
            .ast
            .as_ref()
            .ok()
            .and_then(|r| r.children.iter().find(|c| c.kind == "@meta"))
            .and_then(|m| m.raw_prop_clean("layout"))
            .map(|l| l.eq_ignore_ascii_case("web"))
            .unwrap_or(false);

        let first_visible_is_top_bar = self
            .ast
            .as_ref()
            .ok()
            .and_then(|r| r.children.iter().find(|c| !c.kind.starts_with('@')))
            .map(|c| {
                matches!(
                    c.kind.as_str(),
                    "navbar" | "nav" | "banner" | "header" | "web_stage"
                )
            })
            .unwrap_or(false);

        let inner_page_margin = if let Some(pm) = self.theme.page_margin {
            egui::Margin::same(pm)
        } else if is_web_layout {
            egui::Margin {
                left: 12.0_f32,
                right: 12.0_f32,
                top: 0.0_f32,
                bottom: 0.0_f32,
            }
        } else if first_visible_is_top_bar {
            egui::Margin {
                left: 16.0_f32,
                right: 16.0_f32,
                top: 0.0_f32,
                bottom: 20.0_f32,
            }
        } else {
            egui::Margin::same(20.0_f32)
        };

        // Hide native child WKWebView whenever ANY egui dropdown menu, context menu, popup, or floating window is open so it never occludes them!
        let modal_or_popup_open = chrome_dropdown_open
            || self.show_restyle_window
            || self.show_home_spacepages_window
            || self.print_studio.open
            || self.vault_ui.open
            || self.show_downloads_panel
            || self.sql_studio.open
            || self.spellchecker.open
            || self.emoji_palette.open
            || self.history_win.open
            || self.help_guide.open
            || self.zen_studio.open
            || self.page_bg_context_menu_pos.is_some()
            || ctx.memory(|m| m.any_popup_open());
        self.last_webview_paused_for_overlay = self.web_url_mode && modal_or_popup_open;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(self.theme.background)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.style_mut().visuals = if self.theme.is_dark {
                    egui::Visuals::dark()
                } else {
                    egui::Visuals::light()
                };

                if self.web_url_mode {
                    let rect = ui.available_rect_before_wrap();
                    self.last_webview_central_rect = Some(rect);
                    let (bx, by, bw, bh) =
                        Self::compute_webview_logical_rect(ctx.screen_rect(), rect);
                    let bounds = wry::Rect {
                        position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(
                            bx, by,
                        )),
                        size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(bw, bh)),
                    };

                    let target_wv_url = self
                        .webview_override_url
                        .clone()
                        .unwrap_or_else(|| self.address_bar.clone());

                    if modal_or_popup_open {
                        if let Some(wv) = &self.active_webview {
                            let _ = wv.set_visible(false);
                        }
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new("🌐 WebView paused behind open SpaceBrowser menu / window")
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                        });
                    } else if self.active_webview.is_none() {
                        if let Some(f) = frame {
                            let nav_ev = Arc::clone(&self.wv_live_events);
                            let new_tab_ev = Arc::clone(&self.wv_new_tab_events);
                            let nav_ctx = ctx.clone();
                            let title_ev = Arc::clone(&self.wv_live_events);
                            let title_ctx = ctx.clone();
                            let wv_init_js = r#"
(function() {
  var menuEl = null;
  function removeMenu() {
    if (menuEl && menuEl.parentNode) { menuEl.parentNode.removeChild(menuEl); }
    menuEl = null;
  }
  window.addEventListener('click', removeMenu, true);
  window.addEventListener('scroll', removeMenu, true);
  window.addEventListener('auxclick', function(e) {
    if (e.button === 1) {
      var a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
      if (a && a.href) {
        e.preventDefault();
        window.location.href = 'https://spacebrowser.newtab/?u=' + encodeURIComponent(a.href);
      }
    }
  }, true);
  window.addEventListener('contextmenu', function(e) {
    var a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!a || !a.href) { removeMenu(); return; }
    e.preventDefault();
    removeMenu();
    var href = a.href;
    menuEl = document.createElement('div');
    menuEl.style.cssText = 'position:fixed;z-index:2147483647;background:#0f172a;color:#f8fafc;border:1px solid #38bdf8;border-radius:8px;padding:4px;font:13px -apple-system,BlinkMacSystemFont,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,0.65);min-width:190px;';
    var x = Math.min(e.clientX, window.innerWidth - 210);
    var y = Math.min(e.clientY, window.innerHeight - 110);
    menuEl.style.left = Math.max(4, x) + 'px';
    menuEl.style.top = Math.max(4, y) + 'px';
    function addItem(label, fn) {
      var btn = document.createElement('div');
      btn.textContent = label;
      btn.style.cssText = 'padding:6px 10px;border-radius:5px;cursor:pointer;user-select:none;';
      btn.onmouseenter = function() { btn.style.background = '#1e293b'; };
      btn.onmouseleave = function() { btn.style.background = 'transparent'; };
      btn.onclick = function(ev) { ev.stopPropagation(); removeMenu(); fn(); };
      menuEl.appendChild(btn);
    }
    addItem('➕ Open Link in New Tab', function() {
      window.location.href = 'https://spacebrowser.newtab/?u=' + encodeURIComponent(href);
    });
    addItem('🔗 Open Link', function() {
      window.location.href = href;
    });
    addItem('📋 Copy Link Address', function() {
      if (navigator.clipboard && navigator.clipboard.writeText) { navigator.clipboard.writeText(href); }
    });
    document.body.appendChild(menuEl);
  }, true);
})();
"#;
                            if let Ok(wv) = wry::WebViewBuilder::new()
                                .with_url(&target_wv_url)
                                .with_bounds(bounds)
                                .with_initialization_script(wv_init_js)
                                .with_navigation_handler(move |new_url| {
                                    if let Some(encoded) =
                                        new_url.strip_prefix("https://spacebrowser.newtab/?u=")
                                    {
                                        let decoded = url::form_urlencoded::parse(
                                            format!("u={}", encoded).as_bytes(),
                                        )
                                        .find(|(k, _)| k == "u")
                                        .map(|(_, v)| v.into_owned())
                                        .unwrap_or_else(|| encoded.to_string());
                                        if !decoded.trim().is_empty() {
                                            if let Ok(mut g) = new_tab_ev.lock() {
                                                g.push(decoded);
                                            }
                                            nav_ctx.request_repaint();
                                        }
                                        return false;
                                    }
                                    if new_url.starts_with("http://")
                                        || new_url.starts_with("https://")
                                        || new_url.starts_with("file://")
                                    {
                                        if let Ok(mut g) = nav_ev.lock() {
                                            g.0 = Some(new_url);
                                        }
                                        nav_ctx.request_repaint();
                                    }
                                    true
                                })
                                .with_document_title_changed_handler(move |new_title| {
                                    if !new_title.trim().is_empty() {
                                        if let Ok(mut g) = title_ev.lock() {
                                            g.1 = Some(new_title);
                                        }
                                        title_ctx.request_repaint();
                                    }
                                })
                                .build_as_child(f)
                            {
                                self.webview_loaded_url = target_wv_url;
                                if (self.zoom - 1.0_f32).abs() > 0.001_f32 {
                                    let _ = wv.zoom(self.zoom as f64);
                                }
                                if let Some((u, p)) = self.pending_autofill.take() {
                                    let _ = wv.evaluate_script(&build_webview_autofill_script(&u, &p));
                                }
                                self.active_webview = Some(wv);
                            }
                        }
                    } else if let Some(wv) = &self.active_webview {
                        let _ = wv.set_visible(true);
                        let _ = wv.set_bounds(bounds);
                        if self.webview_loaded_url != target_wv_url {
                            let _ = wv.load_url(&target_wv_url);
                            self.webview_loaded_url = target_wv_url;
                        }
                        if let Some((u, p)) = self.pending_autofill.take() {
                            let _ = wv.evaluate_script(&build_webview_autofill_script(&u, &p));
                        }
                    }
                } else {
                    self.last_webview_central_rect = None;
                    if let Some(print_sheet_path) = self.pending_in_app_print_sheet.take() {
                        if let Ok(html) = std::fs::read_to_string(&print_sheet_path) {
                            // Use full A4/Letter logical page width (820x1120) while hidden so WKWebView
                            // lays out columns, grids, and images at true page width (never 1x1px skinny columns!),
                            // then invoke native `wv.print()` after 450ms once layout & images settle.
                            let print_bounds = wry::Rect {
                                position: wry::dpi::Position::Logical(
                                    wry::dpi::LogicalPosition::new(0.0, 0.0),
                                ),
                                size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(
                                    820.0, 1120.0,
                                )),
                            };
                            let mut loaded_ok = false;
                            if self.active_webview.is_none() {
                                if let Some(f) = frame {
                                    if let Ok(wv) = wry::WebViewBuilder::new()
                                        .with_html(&html)
                                        .with_bounds(print_bounds)
                                        .with_visible(false)
                                        .build_as_child(f)
                                    {
                                        self.active_webview = Some(wv);
                                        loaded_ok = true;
                                    }
                                }
                            } else if let Some(wv) = &self.active_webview {
                                let _ = wv.set_bounds(print_bounds);
                                let _ = wv.set_visible(false);
                                let _ = wv.load_html(&html);
                                loaded_ok = true;
                            }
                            if loaded_ok {
                                self.pending_print_trigger_at =
                                    Some(std::time::Instant::now() + Duration::from_millis(450));
                                ctx.request_repaint_after(Duration::from_millis(460));
                            }
                        }
                    } else if let Some(due) = self.pending_print_trigger_at {
                        if std::time::Instant::now() >= due {
                            self.pending_print_trigger_at = None;
                            if let Some(wv) = &self.active_webview {
                                let _ = wv.print();
                            }
                        } else {
                            ctx.request_repaint_after(Duration::from_millis(50));
                        }
                    } else if let Some(wv) = &self.active_webview {
                        let _ = wv.set_visible(false);
                    }

                    let copy_requested_this_frame =
                        self.pending_copy_selection || self.pending_cut_selection;
                    if self.is_preserving_page_text_selection(ctx) || copy_requested_this_frame {
                        let cur = egui::text_selection::LabelSelectionState::load(ctx);
                        if !cur.has_selection() {
                            if let Some(saved) = &self.saved_label_selection {
                                if saved.has_selection() {
                                    saved.clone().store(ctx);
                                }
                            }
                        }
                    }
                    let kb_copy = ctx.input(|i| {
                        (i.modifiers.command || i.modifiers.ctrl)
                            && i.key_pressed(egui::Key::C)
                            && !i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                    });
                    if copy_requested_this_frame || kb_copy {
                        ctx.input_mut(|i| i.events.push(egui::Event::Copy));
                    }

                    if let Some(ref bg_img_src) = self.theme.bg_image.clone() {
                        if let Some(bg_tex) =
                            self.request_or_get_texture_with_mode(ctx, bg_img_src, false)
                        {
                            let bg_rect = ui.max_rect();
                            for shape in crate::theme::build_wallpaper_shapes_clipped(
                                bg_rect,
                                ui.clip_rect(),
                                &bg_tex,
                                &self.theme.bg_mode,
                                255,
                            ) {
                                ui.painter().add(shape);
                            }
                        }
                    }
                    // Place outer margin ZERO on CentralPanel so the vertical scrollbar sits flush on the very right edge!
                    ui.spacing_mut().scroll.bar_outer_margin = 0.0_f32;
                    let mut main_scroll = egui::ScrollArea::vertical()
                        .id_salt("space_central_vertical_scroll")
                        .drag_to_scroll(false)
                        .auto_shrink([false, false]);
                    if let Some(target_off_y) = self.desired_scroll_offset_y.take() {
                        main_scroll = main_scroll.vertical_scroll_offset(target_off_y.max(0.0_f32));
                    }
                    main_scroll.show(ui, |ui| {
                        let page_frame_resp = egui::Frame::none()
                            .inner_margin(inner_page_margin)
                            .show(ui, |ui| {
                                self.scroll_content_origin_y = ui.cursor().min.y;
                                let inner_scroll_w = ui.available_width().max(160.0_f32);
                                ui.set_max_width(inner_scroll_w);

                                self.anchor_scrolled_this_frame = false;
                                self.inside_filter_header_depth = 0;
                                if let Some(anc) = self.pending_anchor_scroll.as_deref() {
                                    if matches!(
                                        anc.trim().to_ascii_lowercase().as_str(),
                                        "top" | "home"
                                    ) {
                                        self.desired_scroll_offset_y = Some(0.0_f32);
                                        self.anchor_scrolled_this_frame = true;
                                        ctx.request_repaint();
                                    }
                                }

                                ui.allocate_ui_with_layout(
                                    Vec2::new(inner_scroll_w, 0.0_f32),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.set_width(inner_scroll_w);
                                        ui.set_max_width(inner_scroll_w);
                                        let mut toggle_theme_clicked_after = false;
                                        let taken_ast = std::mem::replace(
                                            &mut self.ast,
                                            Err(String::new()),
                                        );
                                        match &taken_ast {
                                            Ok(root) => {
                                                let hide_banner =
                                                    root.bool_prop("hide_title_banner", false);
                                                let hide_author = self.hide_author_override
                                                    || root.bool_prop("hide_author", false);
                                                let hide_theme_icon = self.hide_theme_icon_override
                                                    || root.bool_prop("hide_theme_icon", false);

                                                if !is_web_layout && !hide_banner {
                                                    let hf = self.resolve_node_font(
                                                        &root,
                                                        &self.theme.font_heading,
                                                    );
                                                    let bf = self.resolve_node_font(
                                                        &root,
                                                        &self.theme.font_body,
                                                    );
                                                    let mut toggle_theme_clicked = false;
                                                    ui.horizontal_top(|ui| {
                                                        ui.set_width(inner_scroll_w);
                                                        ui.set_max_width(inner_scroll_w);
                                                        let theme_btn_reserve = if hide_theme_icon {
                                                            0.0_f32
                                                        } else {
                                                            84.0_f32
                                                        };
                                                        let title_col_w = (inner_scroll_w
                                                            - theme_btn_reserve)
                                                            .max(100.0_f32);
                                                        ui.allocate_ui_with_layout(
                                                            Vec2::new(title_col_w, 0.0_f32),
                                                            egui::Layout::left_to_right(
                                                                egui::Align::Center,
                                                            )
                                                            .with_main_wrap(true),
                                                            |ui| {
                                                                ui.set_max_width(title_col_w);
                                                                if let Some(title) =
                                                                    root.title.as_deref()
                                                                {
                                                                    if !title.trim().is_empty() {
                                                                        self.render_selectable_label(
                                                                            ctx,
                                                                            ui,
                                                                            egui::Label::new(
                                                                                self.styled_text(
                                                                                    title,
                                                                                    &hf,
                                                                                    self.theme
                                                                                        .heading_size,
                                                                                    self.theme
                                                                                        .text_primary,
                                                                                )
                                                                                .strong(),
                                                                            )
                                                                            .wrap_mode(
                                                                                egui::TextWrapMode::Wrap,
                                                                            ),
                                                                            title,
                                                                        );
                                                                        ui.add_space(10.0_f32);
                                                                    }
                                                                }
                                                                if !hide_author {
                                                                    if let Some(author) =
                                                                        root.raw_prop_clean("author")
                                                                    {
                                                                        if !author.trim().is_empty() {
                                                                            let by_lbl = format!(
                                                                                "by {}",
                                                                                author
                                                                            );
                                                                            self.render_selectable_label(
                                                                                ctx,
                                                                                ui,
                                                                                egui::Label::new(
                                                                                    self.styled_text(
                                                                                        &by_lbl,
                                                                                        &bf,
                                                                                        self.theme
                                                                                            .font_size,
                                                                                        self.theme
                                                                                            .accent,
                                                                                    ),
                                                                                )
                                                                                .wrap_mode(
                                                                                    egui::TextWrapMode::Wrap,
                                                                                ),
                                                                                &by_lbl,
                                                                            );
                                                                        }
                                                                    }
                                                                }
                                                            },
                                                        );
                                                        if !hide_theme_icon {
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::TOP,
                                                                ),
                                                                |ui| {
                                                                    let lbl = if self.theme.is_dark {
                                                                        "🌙 Dark"
                                                                    } else {
                                                                        "☀ Light"
                                                                    };
                                                                    if self
                                                                        .render_rollover_button(
                                                                            ctx,
                                                                            ui,
                                                                            None,
                                                                            lbl,
                                                                            &bf,
                                                                            12.0_f32,
                                                                            false,
                                                                            self.theme.surface,
                                                                            self.theme.text_primary,
                                                                            1.0_f32,
                                                                            self.theme.border,
                                                                            6.0_f32,
                                                                            Vec2::new(
                                                                                72.0_f32, 26.0_f32,
                                                                            ),
                                                                        )
                                                                        .on_hover_text(
                                                                            "Switch Light / Dark Theme (hideable via hide_theme_icon)",
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        toggle_theme_clicked = true;
                                                                    }
                                                                },
                                                            );
                                                        }
                                                    });
                                                    if toggle_theme_clicked {
                                                        toggle_theme_clicked_after = true;
                                                    }
                                                    ui.add_space(14.0_f32);
                                                }
                                                let state_before_doc = self.state.clone();
                                                let had_anchor_before =
                                                    self.pending_anchor_scroll.is_some();
                                                self.render_span_aware_blocks(
                                                    ctx,
                                                    ui,
                                                    &root.children,
                                                    16.0_f32,
                                                    false,
                                                    time,
                                                );
                                                if self.state != state_before_doc {
                                                    ctx.request_repaint();
                                                }
                                                if self.anchor_scrolled_this_frame {
                                                    ctx.request_repaint();
                                                    if self.pending_anchor_passes > 1 {
                                                        self.pending_anchor_passes -= 1;
                                                    } else {
                                                        self.pending_anchor_scroll = None;
                                                        self.pending_anchor_passes = 0;
                                                    }
                                                } else if had_anchor_before
                                                    && self.state == state_before_doc
                                                {
                                                    self.pending_anchor_scroll = None;
                                                    self.pending_anchor_passes = 0;
                                                }
                                                if self.pending_anchor_scroll.is_some() {
                                                    ctx.request_repaint();
                                                }
                                            }
                                            Err(err) => {
                                                ui.colored_label(
                                                    Color32::from_rgb(248, 113, 113),
                                                    format!("SML Parse Error: {}", err),
                                                );
                                            }
                                        }
                                        if matches!(&self.ast, Err(e) if e.is_empty()) {
                                            self.ast = taken_ast;
                                        }
                                        if toggle_theme_clicked_after {
                                            self.toggle_page_theme_mode();
                                        }
                                    },
                                );
                            });

                        // Preserve active `LabelSelectionState` across right-clicks and context menu clicks!
                        if self.is_preserving_page_text_selection(ctx) {
                            let cur = egui::text_selection::LabelSelectionState::load(ctx);
                            if !cur.has_selection() {
                                if let Some(saved) = &self.saved_label_selection {
                                    if saved.has_selection() {
                                        saved.clone().store(ctx);
                                    }
                                }
                            }
                        } else {
                            let cur = egui::text_selection::LabelSelectionState::load(ctx);
                            if cur.has_selection() {
                                self.saved_label_selection = Some(cur);
                            } else if ctx.input(|i| i.pointer.primary_pressed()) {
                                self.saved_label_selection = None;
                            }
                        }

                        // Page-wide right-click context menu fallback (Copy, Cut, Paste, Select All, Print, Save As, Back, Forward, Reload)
                        // Triggered ONLY on right-click (`secondary_clicked`) when no widget context menu (`__egui::context_menu`) or popup opened!
                        let any_widget_ctx_menu = egui::menu::BarState::load(
                            ctx,
                            egui::Id::new("__egui::context_menu"),
                        )
                        .is_some()
                            || ctx.memory(|m| m.any_popup_open());
                        if any_widget_ctx_menu {
                            self.page_bg_context_menu_pos = None;
                        } else if ctx.input(|i| i.pointer.secondary_clicked()) {
                            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                                if page_frame_resp.response.rect.contains(pos) {
                                    self.page_bg_context_menu_pos = Some(pos);
                                }
                            }
                        }

                        // 60 FPS GPU Book Page-Turn Transition (`modules/pageturn.scm`)
                        self.paint_page_turn_overlay(ctx, ui, page_frame_resp.response.rect, time);
                    });

                    if copy_requested_this_frame {
                        #[allow(deprecated)]
                        let copied_from_egui: Option<String> = ctx.output(|o| {
                            if !o.copied_text.is_empty() {
                                Some(o.copied_text.clone())
                            } else {
                                None
                            }
                        });
                        if let Some(sel_txt) = copied_from_egui {
                            write_os_clipboard(ctx, &sel_txt);
                        } else if !self.context_menu_fallback_text.trim().is_empty() {
                            write_os_clipboard(ctx, &self.context_menu_fallback_text);
                        }
                        self.pending_copy_selection = false;
                        self.pending_cut_selection = false;
                    }
                }
            });

        let bg_act = render_floating_page_context_menu(
            ctx,
            &mut self.page_bg_context_menu_pos,
            self.history_pos > 0,
            self.history_pos + 1 < self.history.len(),
        );
        if bg_act != PageContextAction::None {
            self.pending_page_ctx_action = bg_act;
        }

        self.flush_page_ctx_action(ctx);
        self.flush_deferred_actions(ctx);
    }
}

impl eframe::App for SpaceBrowserApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.render_ui(ctx, Some(frame));
    }
}

#[cfg(test)]
mod perf_tests {
    use super::*;

    #[test]
    fn test_resize_perf_zengarden_148() {
        let dir = std::path::Path::new("/tmp/zengarden_pg5");
        if !dir.exists() {
            return;
        }
        let html = std::fs::read_to_string(dir.join("148.html")).unwrap();
        let css = std::fs::read_to_string(dir.join("148.css")).unwrap();
        let combined = html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
        let sml = crate::html_converter::convert_html_to_sml_with_base(
            &combined,
            Some("https://csszengarden.com/148/"),
        );

        let ctx = egui::Context::default();
        crate::fonts::install_standard_fonts(&ctx);
        let mut app = SpaceBrowserApp::default();
        app.raw_sml = sml;
        app.ast = SmlParser::new(&app.raw_sml).parse_document();

        // Pre-populate dummy 64x64 GPU textures so no network is hit during perf bench
        let dummy_img = egui::ColorImage::new([64, 64], Color32::from_rgb(180, 180, 180));
        let dummy_tex = ctx.load_texture("dummy_148", dummy_img, egui::TextureOptions::LINEAR);
        if let Ok(root) = &app.ast {
            fn collect_urls(n: &SmlNode, out: &mut Vec<String>) {
                for k in ["src", "bg_image"] {
                    if let Some(u) = n.raw_prop_clean(k) {
                        out.push(u);
                    }
                }
                for c in &n.children {
                    collect_urls(c, out);
                }
            }
            let mut urls = Vec::new();
            collect_urls(root, &mut urls);
            for u in urls {
                app.texture_cache
                    .insert(u, CachedTexture::Ready(dummy_tex.clone()));
            }
        }

        // Warmup 2 frames
        for _ in 0..2 {
            let inp = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
                ..Default::default()
            };
            let _ = ctx.run(inp, |ctx| app.render_ui(ctx, None));
        }

        // Benchmark 10 resize frames
        let mut total_ui_us = 0u128;
        let mut total_tess_us = 0u128;
        let mut max_verts = 0usize;
        let mut repaints = 0usize;
        for step in 0..10 {
            let w = 1400.0 - (step as f32) * 35.0;
            let h = 900.0 - (step as f32) * 15.0;
            let inp = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
                ..Default::default()
            };
            let t0 = std::time::Instant::now();
            let out = ctx.run(inp, |ctx| app.render_ui(ctx, None));
            let ui_us = t0.elapsed().as_micros();
            let t1 = std::time::Instant::now();
            let prims = ctx.tessellate(out.shapes, 2.0);
            let tess_us = t1.elapsed().as_micros();
            let verts: usize = prims
                .iter()
                .map(|p| match &p.primitive {
                    egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                    _ => 0,
                })
                .sum();
            let wants_repaint = out
                .viewport_output
                .values()
                .any(|v| v.repaint_delay.is_zero());
            if wants_repaint {
                repaints += 1;
            }
            total_ui_us += ui_us;
            total_tess_us += tess_us;
            max_verts = max_verts.max(verts);
            println!(
                "resize {:4.0}x{:3.0}: ui={:5}us tess={:5}us prims={:4} verts={:6} immediate_repaint={}",
                w,
                h,
                ui_us,
                tess_us,
                prims.len(),
                verts,
                wants_repaint
            );
        }
        println!(
            "AVG: ui={:.2}ms tess={:.2}ms max_verts={} immediate_repaints={}/10",
            (total_ui_us as f64) / 10_000.0,
            (total_tess_us as f64) / 10_000.0,
            max_verts,
            repaints
        );
    }
}
