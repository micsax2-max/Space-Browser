use crate::dialog_worker::AsyncDialogQueue;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlDriver {
    Sqlite,
    Postgres,
    Mysql,
    HttpJson,
}

impl SqlDriver {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sqlite => "sqlite",
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::HttpJson => "http",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "postgres" | "postgresql" | "pg" => Self::Postgres,
            "mysql" | "mariadb" => Self::Mysql,
            "http" | "https" | "rest" | "json" => Self::HttpJson,
            _ => Self::Sqlite,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Sqlite => "SQLite (.db / .sqlite)",
            Self::Postgres => "PostgreSQL (psql / URI)",
            Self::Mysql => "MySQL / MariaDB",
            Self::HttpJson => "HTTP JSON SQL API",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SqlConnectionConfig {
    pub driver: SqlDriver,
    pub connection_target: String,
    pub auth_token_or_user: String,
    pub password: String,
}

impl Default for SqlConnectionConfig {
    fn default() -> Self {
        let default_db = std::env::temp_dir()
            .join("space_studio_demo.sqlite")
            .display()
            .to_string();
        Self {
            driver: SqlDriver::Sqlite,
            connection_target: default_db,
            auth_token_or_user: String::new(),
            password: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SqlQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub status_note: String,
    pub elapsed_ms: u128,
}

#[derive(Debug, Clone)]
pub enum SqlStudioAction {
    None,
    InsertLiveSqlNode {
        driver: String,
        database: String,
        query: String,
        title: String,
    },
    InsertStaticTable {
        title: String,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    InsertServerRepeat {
        database: String,
        query: String,
        title: String,
        columns: Vec<String>,
    },
}

pub struct SqlStudioState {
    pub open: bool,
    pub config: SqlConnectionConfig,
    pub table_title: String,
    pub query_input: String,
    pub discovered_tables: Vec<String>,
    pub last_result: Option<Result<SqlQueryResult, String>>,
    pub connected_banner: String,
    pub dialog_queue: AsyncDialogQueue<PathBuf>,
}

impl Default for SqlStudioState {
    fn default() -> Self {
        Self {
            open: false,
            config: SqlConnectionConfig::default(),
            table_title: "Database Records".to_string(),
            query_input: "SELECT id, name, category, price, stock FROM studio_catalog ORDER BY id LIMIT 25;"
                .to_string(),
            discovered_tables: Vec::new(),
            last_result: None,
            connected_banner: "Not connected yet — click 'Create & Connect Demo SQLite DB' or pick a database."
                .to_string(),
            dialog_queue: AsyncDialogQueue::default(),
        }
    }
}

impl SqlStudioState {
    pub fn ensure_demo_database_and_connect(&mut self) {
        let path = PathBuf::from(&self.config.connection_target);
        let target_path = if self.config.connection_target.trim().is_empty()
            || self.config.driver != SqlDriver::Sqlite
        {
            let p = std::env::temp_dir().join("space_studio_demo.sqlite");
            self.config.driver = SqlDriver::Sqlite;
            self.config.connection_target = p.display().to_string();
            p
        } else {
            path
        };

        match create_or_seed_demo_sqlite(&target_path) {
            Ok(()) => {
                self.refresh_tables();
                let res = execute_sql_query(&self.config, &self.query_input, None);
                self.connected_banner = format!(
                    "✔ Connected to SQLite: {}",
                    target_path.display()
                );
                self.last_result = Some(res);
            }
            Err(e) => {
                self.connected_banner = format!("✖ SQLite init error: {}", e);
                self.last_result = Some(Err(e));
            }
        }
    }

    pub fn refresh_tables(&mut self) {
        let list_sql = match self.config.driver {
            SqlDriver::Sqlite => {
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name;"
            }
            SqlDriver::Postgres => {
                "SELECT tablename FROM pg_catalog.pg_tables WHERE schemaname = 'public' ORDER BY tablename;"
            }
            SqlDriver::Mysql => "SHOW TABLES;",
            SqlDriver::HttpJson => return,
        };
        if let Ok(res) = execute_sql_query(&self.config, list_sql, None) {
            self.discovered_tables = res
                .rows
                .into_iter()
                .filter_map(|r| r.into_iter().next())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }

    pub fn run_current_query(&mut self, base_dir: Option<&Path>) {
        let res = execute_sql_query(&self.config, &self.query_input, base_dir);
        if res.is_ok() {
            self.connected_banner = format!(
                "✔ Connected ({}) — {}",
                self.config.driver.label(),
                self.config.connection_target
            );
            self.refresh_tables();
        }
        self.last_result = Some(res);
    }

    pub fn show_window(
        &mut self,
        ctx: &egui::Context,
        allow_insert_into_sml: bool,
        base_dir: Option<&Path>,
    ) -> SqlStudioAction {
        for picked in self.dialog_queue.drain() {
            self.config.connection_target = picked.display().to_string();
            self.refresh_tables();
            self.run_current_query(base_dir);
        }
        let mut action = SqlStudioAction::None;
        if !self.open {
            return action;
        }

        let mut is_open = self.open;
        egui::Window::new("🗄 SQL Database Connection & Query Studio")
            .open(&mut is_open)
            .default_width(680.0)
            .default_height(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Driver:").strong());
                    for drv in [
                        SqlDriver::Sqlite,
                        SqlDriver::Postgres,
                        SqlDriver::Mysql,
                        SqlDriver::HttpJson,
                    ] {
                        if ui
                            .selectable_label(self.config.driver == drv, drv.label())
                            .clicked()
                        {
                            self.config.driver = drv.clone();
                            match self.config.driver {
                                SqlDriver::Sqlite => {
                                    if self.config.connection_target.starts_with("http")
                                        || self.config.connection_target.starts_with("postgres")
                                        || self.config.connection_target.starts_with("mysql")
                                    {
                                        self.config.connection_target = std::env::temp_dir()
                                            .join("space_studio_demo.sqlite")
                                            .display()
                                            .to_string();
                                    }
                                }
                                SqlDriver::Postgres => {
                                    if !self.config.connection_target.starts_with("postgres") {
                                        self.config.connection_target =
                                            "postgresql://localhost:5432/postgres".into();
                                    }
                                }
                                SqlDriver::Mysql => {
                                    if !self.config.connection_target.starts_with("mysql") {
                                        self.config.connection_target =
                                            "mysql://root@127.0.0.1:3306/test".into();
                                    }
                                }
                                SqlDriver::HttpJson => {
                                    if !self.config.connection_target.starts_with("http") {
                                        self.config.connection_target =
                                            "https://example.com/api/sql".into();
                                    }
                                }
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let target_lbl = match self.config.driver {
                        SqlDriver::Sqlite => "DB File:",
                        SqlDriver::HttpJson => "API URL:",
                        _ => "Conn URI:",
                    };
                    ui.label(RichText::new(target_lbl).size(12.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.config.connection_target)
                            .desired_width(340.0)
                            .hint_text("Path to .sqlite/.db file or connection URI…"),
                    );
                    if self.config.driver == SqlDriver::Sqlite {
                        if ui
                            .add_enabled(
                                !self.dialog_queue.is_busy(),
                                egui::Button::new("📂 Browse DB…"),
                            )
                            .on_hover_text("Open an existing local .sqlite / .db file")
                            .clicked()
                        {
                            let start_dir = base_dir.map(|d| d.to_path_buf());
                            self.dialog_queue.spawn_dialog(Some(ctx.clone()), move || {
                                let mut dlg = rfd::FileDialog::new().add_filter(
                                    "SQLite Database",
                                    &["sqlite", "sqlite3", "db", "s3db"],
                                );
                                if let Some(dir) = start_dir {
                                    dlg = dlg.set_directory(&dir);
                                }
                                dlg.pick_file()
                            });
                        }
                        if ui
                            .button("✨ Demo DB")
                            .on_hover_text("Create & seed a ready-to-query local SQLite database")
                            .clicked()
                        {
                            self.ensure_demo_database_and_connect();
                        }
                    }
                    if ui.button("🔌 Connect & Test").clicked() {
                        self.refresh_tables();
                        self.run_current_query(base_dir);
                    }
                });

                if self.config.driver != SqlDriver::Sqlite {
                    ui.horizontal(|ui| {
                        let user_lbl = if self.config.driver == SqlDriver::HttpJson {
                            "Bearer Token:"
                        } else {
                            "User (optional):"
                        };
                        ui.label(RichText::new(user_lbl).size(11.5));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.config.auth_token_or_user)
                                .desired_width(180.0),
                        );
                        if self.config.driver != SqlDriver::HttpJson {
                            ui.label(RichText::new("Password:").size(11.5));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.password)
                                    .password(true)
                                    .desired_width(150.0),
                            );
                        }
                    });
                }

                ui.label(
                    RichText::new(&self.connected_banner)
                        .size(11.5)
                        .color(Color32::from_rgb(212, 175, 55)),
                );

                if !self.discovered_tables.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Tables:")
                                .size(11.5)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                        let tables = self.discovered_tables.clone();
                        for tbl in tables {
                            if ui
                                .small_button(format!("📋 {}", tbl))
                                .on_hover_text("Click to preview rows from this table")
                                .clicked()
                            {
                                let safe_tbl = tbl.replace('"', "\"\"");
                                self.query_input =
                                    format!("SELECT * FROM \"{}\" LIMIT 50;", safe_tbl);
                                self.table_title = tbl.clone();
                                self.run_current_query(base_dir);
                            }
                        }
                    });
                }

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SQL Query:").strong());
                    if ui
                        .button(
                            RichText::new("▶ Run SQL")
                                .color(Color32::from_rgb(34, 197, 94))
                                .strong(),
                        )
                        .clicked()
                    {
                        self.run_current_query(base_dir);
                    }

                    if allow_insert_into_sml {
                        ui.separator();
                        ui.label(RichText::new("Title:").size(11.5));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.table_title).desired_width(130.0),
                        );
                        if ui
                            .button("➕ Bind Live <sql_table> to Page")
                            .on_hover_text(
                                "Inserts a live <sql_table> SML component that queries this database dynamically!",
                            )
                            .clicked()
                        {
                            action = SqlStudioAction::InsertLiveSqlNode {
                                driver: self.config.driver.as_str().to_string(),
                                database: self.config.connection_target.clone(),
                                query: self.query_input.trim().to_string(),
                                title: self.table_title.clone(),
                            };
                        }
                        if ui
                            .button("➕ Insert @server + sql_repeat")
                            .on_hover_text(
                                "Inserts a v1.1 @server query block + sql_repeat card template ready for space_host or cPanel Web Host export!",
                            )
                            .clicked()
                        {
                            let cols = match &self.last_result {
                                Some(Ok(r)) => r.columns.clone(),
                                _ => Vec::new(),
                            };
                            action = SqlStudioAction::InsertServerRepeat {
                                database: self.config.connection_target.clone(),
                                query: self.query_input.trim().to_string(),
                                title: self.table_title.clone(),
                                columns: cols,
                            };
                        }
                        if let Some(Ok(res)) = &self.last_result {
                            if !res.columns.is_empty()
                                && ui
                                    .button("➕ Insert Snapshot <table>")
                                    .on_hover_text(
                                        "Embeds current query results directly as a standard SML <table>",
                                    )
                                    .clicked()
                            {
                                action = SqlStudioAction::InsertStaticTable {
                                    title: self.table_title.clone(),
                                    columns: res.columns.clone(),
                                    rows: res.rows.clone(),
                                };
                            }
                        }
                    }
                });

                ui.add(
                    egui::TextEdit::multiline(&mut self.query_input)
                        .code_editor()
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(6.0);
                match &self.last_result {
                    Some(Ok(res)) => {
                        ui.label(
                            RichText::new(format!(
                                "{} • {} column(s), {} row(s) in {} ms",
                                res.status_note,
                                res.columns.len(),
                                res.rows.len(),
                                res.elapsed_ms
                            ))
                            .size(11.5)
                            .color(Color32::from_rgb(56, 189, 248)),
                        );
                        egui::ScrollArea::both()
                            .id_salt("sql_studio_results_grid")
                            .max_height(220.0)
                            .show(ui, |ui| {
                                render_sql_result_grid(ui, res, true);
                            });
                    }
                    Some(Err(err)) => {
                        egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(127, 29, 29, 90))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(248, 113, 113)))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.colored_label(
                                    Color32::from_rgb(252, 165, 165),
                                    format!("SQL Error: {}", err),
                                );
                            });
                    }
                    None => {}
                }
            });

        self.open = is_open;
        action
    }
}

pub fn render_sql_result_grid(ui: &mut egui::Ui, res: &SqlQueryResult, dark_mode: bool) {
    if res.columns.is_empty() {
        ui.label(RichText::new("Statement executed (no result columns returned).").italics());
        return;
    }
    let header_bg = if dark_mode {
        Color32::from_rgb(30, 41, 59)
    } else {
        Color32::from_rgb(4, 170, 109)
    };
    let header_fg = Color32::WHITE;
    let stripe_bg = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 8)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 10)
    };

    let raw_avail = ui.available_width();
    let max_rect_w = ui.max_rect().width();
    let avail_w = if raw_avail.is_finite() && raw_avail < 8000.0 {
        raw_avail.max(120.0)
    } else if max_rect_w.is_finite() && max_rect_w < 8000.0 {
        max_rect_w.max(120.0)
    } else {
        480.0
    };
    let is_compact = avail_w < 420.0;
    let col_gap = if is_compact { 4.0 } else { 8.0 };
    let pad_x = if is_compact { 3.0 } else { 6.0 };
    let font_sz = if is_compact { 11.0 } else { 12.0 };
    let num_cols = res.columns.len().max(1);
    let total_gaps = (num_cols.saturating_sub(1) as f32) * col_gap;
    let usable_cols_w = (avail_w - total_gaps - 2.0).max(80.0);

    let mut max_col_chars: Vec<usize> = res
        .columns
        .iter()
        .map(|c| c.chars().count().clamp(2, 34))
        .collect();
    for row in &res.rows {
        for (c_idx, cell) in row.iter().enumerate() {
            if c_idx < num_cols {
                let len = cell.chars().count().clamp(2, 34);
                if len > max_col_chars[c_idx] {
                    max_col_chars[c_idx] = len;
                }
            }
        }
    }
    let weights: Vec<f32> = max_col_chars
        .iter()
        .map(|&ch| (ch as f32).powf(0.68).max(1.5))
        .collect();
    let weight_sum: f32 = weights.iter().sum::<f32>().max(1.0);
    let mut col_widths: Vec<f32> = weights
        .iter()
        .zip(max_col_chars.iter())
        .map(|(w, &ch)| {
            let min_cw = if ch <= 3 { 22.0 } else { 48.0 };
            ((usable_cols_w * (*w / weight_sum)).floor()).max(min_cw)
        })
        .collect();
    let sum_cw: f32 = col_widths.iter().sum();
    if sum_cw > usable_cols_w && sum_cw > 1.0 {
        let scale = usable_cols_w / sum_cw;
        for cw in &mut col_widths {
            *cw = (*cw * scale).floor().max(18.0);
        }
    }

    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    egui::Grid::new(ui.next_auto_id().with("sql_query_result_table"))
        .striped(false)
        .min_col_width(18.0)
        .spacing(Vec2::new(col_gap, 4.0))
        .show(ui, |ui| {
            for (c_idx, col) in res.columns.iter().enumerate() {
                let outer_cw = col_widths.get(c_idx).copied().unwrap_or(64.0);
                let inner_cw = (outer_cw - pad_x * 2.0).max(12.0);
                egui::Frame::none()
                    .fill(header_bg)
                    .rounding(Rounding::same(3.0))
                    .inner_margin(egui::Margin::symmetric(pad_x, 4.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_cw, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(inner_cw);
                                ui.set_max_width(inner_cw);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(col)
                                            .strong()
                                            .color(header_fg)
                                            .size(font_sz),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Wrap),
                                );
                            },
                        );
                    });
            }
            ui.end_row();

            for (r_idx, row) in res.rows.iter().enumerate() {
                let row_bg = if r_idx % 2 == 1 {
                    stripe_bg
                } else {
                    Color32::TRANSPARENT
                };
                for col_idx in 0..res.columns.len() {
                    let cell = row.get(col_idx).map(|s| s.as_str()).unwrap_or("");
                    let outer_cw = col_widths.get(col_idx).copied().unwrap_or(64.0);
                    let inner_cw = (outer_cw - pad_x * 2.0).max(12.0);
                    egui::Frame::none()
                        .fill(row_bg)
                        .inner_margin(egui::Margin::symmetric(pad_x, 3.0))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_cw, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(inner_cw);
                                    ui.set_max_width(inner_cw);
                                    ui.add(
                                        egui::Label::new(RichText::new(cell).size(font_sz))
                                            .wrap_mode(egui::TextWrapMode::Wrap),
                                    );
                                },
                            );
                        });
                }
                ui.end_row();
            }
        });
}

pub fn create_or_seed_demo_sqlite(db_path: &Path) -> Result<(), String> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let seed_sql = r#"
CREATE TABLE IF NOT EXISTS studio_catalog (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    price TEXT NOT NULL,
    stock INTEGER NOT NULL
);
DELETE FROM studio_catalog;
INSERT INTO studio_catalog (id, name, category, price, stock) VALUES
    (1, 'Amber Synthesizer MkII', 'Hardware', '$1,290.00', 12),
    (2, 'Spatial Reverb Suite', 'DSP Plugin', '$149.00', 999),
    (3, 'prog-opera Vinyl Boxset', 'Release', '$68.00', 44),
    (4, 'Studio Ribbon Mic R84', 'Microphones', '$899.00', 7),
    (5, 'SpaceBrowser Pro Guide', 'Documentation', '$29.00', 250);

CREATE TABLE IF NOT EXISTS tour_schedule (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    city TEXT NOT NULL,
    venue TEXT NOT NULL,
    concert_date TEXT NOT NULL,
    tickets_status TEXT NOT NULL
);
DELETE FROM tour_schedule;
INSERT INTO tour_schedule (id, city, venue, concert_date, tickets_status) VALUES
    (1, 'London', 'Royal Albert Hall', '2026-11-14', 'Available'),
    (2, 'Edinburgh', 'Usher Hall', '2026-11-18', 'Low Stock'),
    (3, 'Berlin', 'Tempodrom', '2026-11-24', 'Sold Out');
"#;
    let sqlite_bin = if Path::new("/usr/bin/sqlite3").exists() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };
    let output = Command::new(sqlite_bin)
        .arg(db_path)
        .arg(seed_sql)
        .output()
        .map_err(|e| format!("Failed to invoke sqlite3: {}", e))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

pub fn execute_sql_query(
    config: &SqlConnectionConfig,
    sql: &str,
    base_dir: Option<&Path>,
) -> Result<SqlQueryResult, String> {
    let trimmed_sql = sql.trim();
    if trimmed_sql.is_empty() {
        return Err("SQL query is empty".into());
    }
    let started = Instant::now();
    let mut res = match config.driver {
        SqlDriver::Sqlite => execute_sqlite_cli(&config.connection_target, trimmed_sql, base_dir)?,
        SqlDriver::Postgres => execute_postgres_cli(config, trimmed_sql)?,
        SqlDriver::Mysql => execute_mysql_cli(config, trimmed_sql)?,
        SqlDriver::HttpJson => execute_http_json_sql(config, trimmed_sql)?,
    };
    res.elapsed_ms = started.elapsed().as_millis();
    Ok(res)
}

pub fn create_or_seed_zen_cms_sqlite(db_path: &Path) -> Result<(), String> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let sqlite_bin = if Path::new("/usr/bin/sqlite3").exists() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };
    let seed_sql = r#"
CREATE TABLE IF NOT EXISTS zen_pages (
    slug TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    subtitle TEXT NOT NULL,
    body TEXT NOT NULL,
    accent TEXT NOT NULL DEFAULT '#38bdf8',
    status TEXT NOT NULL DEFAULT 'Published',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS zen_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    page_slug TEXT NOT NULL,
    author TEXT NOT NULL,
    headline TEXT NOT NULL,
    message TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'General',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
INSERT OR IGNORE INTO zen_pages (slug, title, subtitle, body, accent, status) VALUES
    ('bulletin', 'Kyoto Spatial Bulletin', 'Live Community Dispatches', 'Welcome to our live SQLite-powered bulletin board. Edit this page from the CMS Editor to publish instant updates.', '#38bdf8', 'Live'),
    ('gallery_exhibit', 'Autumn Light Exhibition', 'Curated Spatial Photography', 'A rotating exhibition of high-resolution coastal and cosmic plates curated directly through SQLite.', '#d4af37', 'Open'),
    ('menu_board', 'Roastery & Tea Bar', 'Today''s Freshly Brewed Specials', 'Single-origin pour-overs, ceremonial matcha, and warm sourdough pastries updated live from the counter.', '#f59e0b', 'Serving'),
    ('release_notes', 'Starship OS — Mission Log', 'Live Engineering Telemetry', 'Real-time deployment notes and mission status updates shared directly between the ops console and public board.', '#22c55e', 'Nominal');
INSERT INTO zen_entries (page_slug, author, headline, message, category)
SELECT 'bulletin', 'Editorial Desk', 'Welcome to SpaceBrowser SQLite CMS', 'Any edit you submit in the Zen CMS Editor writes to zen_cms_demo.sqlite and updates this second page live!', 'Notice'
WHERE NOT EXISTS (SELECT 1 FROM zen_entries WHERE page_slug = 'bulletin');
INSERT INTO zen_entries (page_slug, author, headline, message, category)
SELECT 'gallery_exhibit', 'Curator', 'Plate 01 — Coastal Horizon', 'Large-format panoramic exposure captured at dusk along the northern sea wall.', 'Photography'
WHERE NOT EXISTS (SELECT 1 FROM zen_entries WHERE page_slug = 'gallery_exhibit');
INSERT INTO zen_entries (page_slug, author, headline, message, category)
SELECT 'menu_board', 'Head Barista', 'Yuzu Honey Matcha — $5.50', 'Stone-ground Uji matcha whisked over chilled oat milk with a bright yuzu glaze.', 'Special'
WHERE NOT EXISTS (SELECT 1 FROM zen_entries WHERE page_slug = 'menu_board');
INSERT INTO zen_entries (page_slug, author, headline, message, category)
SELECT 'release_notes', 'Flight Ops', 'v0.9.5 — Live SQLite Actions', 'Declarative sql: button mutations now sync multiple .space pages without JavaScript.', 'Release'
WHERE NOT EXISTS (SELECT 1 FROM zen_entries WHERE page_slug = 'release_notes');
"#;
    let out = Command::new(sqlite_bin)
        .arg(db_path)
        .arg(seed_sql)
        .output()
        .map_err(|e| format!("Could not seed zen_cms_demo.sqlite: {}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

fn resolve_sqlite_path(raw_target: &str, base_dir: Option<&Path>) -> PathBuf {
    let clean = raw_target.trim().trim_matches('"').trim_matches('\'');
    if clean == ":memory:" || clean.is_empty() {
        return std::env::temp_dir().join("space_studio_demo.sqlite");
    }
    if clean == "zen_cms_demo.sqlite" {
        return std::env::temp_dir().join("zen_cms_demo.sqlite");
    }
    if clean == "space_studio_demo.sqlite" {
        return std::env::temp_dir().join("space_studio_demo.sqlite");
    }
    if let Some(stripped) = clean.strip_prefix("sqlite://") {
        return PathBuf::from(stripped);
    }
    let p = Path::new(clean);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    if let Some(base) = base_dir {
        let joined = base.join(p);
        if joined.exists() {
            return joined;
        }
        return joined;
    }
    p.to_path_buf()
}

fn execute_sqlite_cli(
    raw_target: &str,
    sql: &str,
    base_dir: Option<&Path>,
) -> Result<SqlQueryResult, String> {
    let db_path = resolve_sqlite_path(raw_target, base_dir);
    if raw_target.contains("space_studio_demo.sqlite") && !db_path.exists() {
        let _ = create_or_seed_demo_sqlite(&db_path);
    }
    if raw_target.contains("zen_cms_demo.sqlite")
        && (!db_path.exists() || db_path.metadata().map(|m| m.len() == 0).unwrap_or(true))
    {
        let _ = create_or_seed_zen_cms_sqlite(&db_path);
    }

    // Use unit-separator (0x1F) and record-separator (0x1E) with `-header` so multi-word & comma values parse 100% losslessly!
    let sqlite_bin = if Path::new("/usr/bin/sqlite3").exists() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };

    let output = match Command::new(sqlite_bin)
        .arg("-header")
        .arg("-separator")
        .arg("\x1F")
        .arg("-newline")
        .arg("\x1E")
        .arg(&db_path)
        .arg(sql)
        .output()
    {
        Ok(out) => out,
        Err(e) => {
            if raw_target.contains("space_studio_demo.sqlite") {
                return Ok(fallback_demo_catalog_result(sql));
            }
            return Err(format!("Could not launch sqlite3: {}", e));
        }
    };

    if !output.status.success() {
        if raw_target.contains("space_studio_demo.sqlite") && !db_path.exists() {
            return Ok(fallback_demo_catalog_result(sql));
        }
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_delimited_records(
        &stdout,
        '\x1F',
        '\x1E',
        &format!("SQLite ({})", db_path.file_name().and_then(|n| n.to_str()).unwrap_or("db")),
    ))
}

fn fallback_demo_catalog_result(sql: &str) -> SqlQueryResult {
    let lower = sql.to_ascii_lowercase();
    if lower.contains("tour_schedule") {
        SqlQueryResult {
            columns: vec![
                "id".into(),
                "city".into(),
                "venue".into(),
                "concert_date".into(),
                "tickets_status".into(),
            ],
            rows: vec![
                vec!["1".into(), "London".into(), "Royal Albert Hall".into(), "2026-11-14".into(), "Available".into()],
                vec!["2".into(), "Edinburgh".into(), "Usher Hall".into(), "2026-11-18".into(), "Low Stock".into()],
                vec!["3".into(), "Berlin".into(), "Tempodrom".into(), "2026-11-24".into(), "Sold Out".into()],
            ],
            status_note: "✔ Built-in SQLite Demo Fallback".into(),
            elapsed_ms: 1,
        }
    } else if lower.contains("stock") {
        SqlQueryResult {
            columns: vec![
                "id".into(),
                "name".into(),
                "category".into(),
                "price".into(),
                "stock".into(),
            ],
            rows: vec![
                vec!["1".into(), "Amber Synthesizer MkII".into(), "Hardware".into(), "$1,290.00".into(), "12".into()],
                vec!["2".into(), "Spatial Reverb Suite".into(), "DSP Plugin".into(), "$149.00".into(), "999".into()],
                vec!["3".into(), "prog-opera Vinyl Boxset".into(), "Release".into(), "$68.00".into(), "44".into()],
                vec!["4".into(), "Studio Ribbon Mic R84".into(), "Microphones".into(), "$899.00".into(), "7".into()],
                vec!["5".into(), "SpaceBrowser Pro Guide".into(), "Documentation".into(), "$29.00".into(), "250".into()],
            ],
            status_note: "✔ Built-in SQLite Demo Fallback".into(),
            elapsed_ms: 1,
        }
    } else {
        SqlQueryResult {
            columns: vec![
                "id".into(),
                "name".into(),
                "category".into(),
                "price".into(),
            ],
            rows: vec![
                vec!["1".into(), "Amber Synthesizer MkII".into(), "Hardware".into(), "$1,290.00".into()],
                vec!["2".into(), "Spatial Reverb Suite".into(), "DSP Plugin".into(), "$149.00".into()],
                vec!["3".into(), "prog-opera Vinyl Boxset".into(), "Release".into(), "$68.00".into()],
                vec!["4".into(), "Studio Ribbon Mic R84".into(), "Microphones".into(), "$899.00".into()],
                vec!["5".into(), "SpaceBrowser Pro Guide".into(), "Documentation".into(), "$29.00".into()],
            ],
            status_note: "✔ Built-in SQLite Demo Fallback".into(),
            elapsed_ms: 1,
        }
    }
}

fn execute_postgres_cli(
    config: &SqlConnectionConfig,
    sql: &str,
) -> Result<SqlQueryResult, String> {
    let mut cmd = Command::new("psql");
    cmd.arg(&config.connection_target)
        .arg("--no-align")
        .arg("--field-separator=\x1F")
        .arg("--record-separator=\x1E")
        .arg("--pset=footer=off")
        .arg("-c")
        .arg(sql);
    if !config.password.is_empty() {
        cmd.env("PGPASSWORD", &config.password);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("PostgreSQL client (`psql`) not found or failed: {}", e))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_delimited_records(&stdout, '\x1F', '\x1E', "PostgreSQL"))
}

fn execute_mysql_cli(config: &SqlConnectionConfig, sql: &str) -> Result<SqlQueryResult, String> {
    let mut cmd = Command::new("mysql");
    cmd.arg("--batch").arg("-e").arg(sql);
    if config.connection_target.starts_with("mysql://") {
        cmd.arg(&config.connection_target);
    } else if !config.connection_target.is_empty() {
        cmd.arg(&config.connection_target);
    }
    if !config.auth_token_or_user.is_empty() {
        cmd.arg(format!("-u{}", config.auth_token_or_user));
    }
    if !config.password.is_empty() {
        cmd.env("MYSQL_PWD", &config.password);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("MySQL client (`mysql`) not found or failed: {}", e))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_delimited_records(&stdout, '\t', '\n', "MySQL"))
}

fn url_encode_query_param(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn execute_http_json_sql(
    config: &SqlConnectionConfig,
    sql: &str,
) -> Result<SqlQueryResult, String> {
    let target = config.connection_target.trim();
    let ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) SpaceBrowser/1.0";
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(10))
        .build();
    let escaped_q = sql
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ");
    let payload = format!("{{\"query\":\"{}\"}}", escaped_q);
    let mut req = agent
        .post(target)
        .set("User-Agent", ua)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json, text/tab-separated-values, text/csv");
    if !config.auth_token_or_user.trim().is_empty() {
        req = req.set(
            "Authorization",
            &format!("Bearer {}", config.auth_token_or_user.trim()),
        );
    }

    let resp = match req.send_string(&payload) {
        Ok(r) => r,
        Err(post_err) => {
            // Fallback to GET `?query=...&format=flat` when cPanel ModSecurity/WAF blocks POST
            let sep = if target.contains('?') { '&' } else { '?' };
            let get_url = format!(
                "{}{}query={}&format=flat",
                target,
                sep,
                url_encode_query_param(sql.trim())
            );
            let mut get_req = agent
                .get(&get_url)
                .set("User-Agent", ua)
                .set("Accept", "application/json, text/tab-separated-values, text/csv");
            if !config.auth_token_or_user.trim().is_empty() {
                get_req = get_req.set(
                    "Authorization",
                    &format!("Bearer {}", config.auth_token_or_user.trim()),
                );
            }
            get_req
                .call()
                .map_err(|get_err| format!("HTTP SQL request failed (POST: {}; GET: {})", post_err, get_err))?
        }
    };

    let body = resp
        .into_string()
        .map_err(|e| format!("Failed reading HTTP SQL response: {}", e))?;

    // Support TSV/CSV fallback or lightweight JSON row extraction
    let trimmed = body.trim();
    if !trimmed.starts_with('{') && !trimmed.starts_with('[') {
        let sep = if trimmed.contains('\t') { '\t' } else { ',' };
        return Ok(parse_delimited_records(trimmed, sep, '\n', "HTTP SQL API"));
    }
    parse_simple_json_rows(trimmed)
}

fn parse_delimited_records(
    raw: &str,
    field_sep: char,
    record_sep: char,
    source_label: &str,
) -> SqlQueryResult {
    let mut records: Vec<&str> = raw
        .split(record_sep)
        .map(|r| r.trim_matches('\r'))
        .filter(|r| !r.is_empty())
        .collect();

    if records.is_empty() {
        return SqlQueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            status_note: format!("✔ {} statement completed", source_label),
            elapsed_ms: 0,
        };
    }

    let first = records.remove(0);
    let columns: Vec<String> = first.split(field_sep).map(|s| s.trim().to_string()).collect();
    let rows: Vec<Vec<String>> = records
        .into_iter()
        .map(|rec| rec.split(field_sep).map(|c| c.to_string()).collect())
        .collect();

    SqlQueryResult {
        columns,
        rows,
        status_note: format!("✔ {} query OK", source_label),
        elapsed_ms: 0,
    }
}

fn parse_simple_json_rows(json: &str) -> Result<SqlQueryResult, String> {
    // Lightweight flat JSON array-of-objects (`[{"id":1,"name":"A"}, ...]`) extractor without extra crates
    let mut columns: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut obj_start: Option<usize> = None;

    for (i, ch) in json.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                depth += 1;
                if depth == 1 || (json.starts_with('[') && depth == 1) {
                    obj_start = Some(i);
                }
            }
            '}' => {
                if depth == 1 {
                    if let Some(st) = obj_start.take() {
                        let pairs = extract_flat_json_object(&json[st + 1..i]);
                        if !pairs.is_empty() {
                            for (k, _) in &pairs {
                                if !columns.contains(k) {
                                    columns.push(k.clone());
                                }
                            }
                            let mut row = vec![String::new(); columns.len()];
                            for (k, v) in pairs {
                                if let Some(pos) = columns.iter().position(|c| c == &k) {
                                    row[pos] = v;
                                }
                            }
                            rows.push(row);
                        }
                    }
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    Ok(SqlQueryResult {
        columns,
        rows,
        status_note: "✔ HTTP JSON SQL OK".into(),
        elapsed_ms: 0,
    })
}

fn extract_flat_json_object(slice: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut esc = false;
    let mut last = 0usize;
    for (i, ch) in slice.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch == '"' {
            in_str = true;
        } else if ch == ',' {
            parts.push(&slice[last..i]);
            last = i + 1;
        }
    }
    if last < slice.len() {
        parts.push(&slice[last..]);
    }
    for part in parts {
        if let Some((k, v)) = part.split_once(':') {
            let clean_k = k.trim().trim_matches('"').to_string();
            let clean_v = v.trim().trim_matches('"').to_string();
            if !clean_k.is_empty() {
                out.push((clean_k, clean_v));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sqlite_demo_seed_and_live_query_execution() {
        let tmp_db = std::env::temp_dir().join("space_browser_sql_unit_test.sqlite");
        let _ = std::fs::remove_file(&tmp_db);
        create_or_seed_demo_sqlite(&tmp_db).expect("Failed to create demo sqlite db");

        let cfg = SqlConnectionConfig {
            driver: SqlDriver::Sqlite,
            connection_target: tmp_db.display().to_string(),
            auth_token_or_user: String::new(),
            password: String::new(),
        };
        let res = execute_sql_query(
            &cfg,
            "SELECT name, price, stock FROM studio_catalog WHERE stock > 10 ORDER BY id;",
            None,
        )
        .expect("Expected SQLite SELECT to succeed");

        assert_eq!(res.columns, vec!["name", "price", "stock"]);
        assert!(res.rows.len() >= 3);
        assert_eq!(res.rows[0][0], "Amber Synthesizer MkII");
        assert_eq!(res.rows[0][1], "$1,290.00");
        let _ = std::fs::remove_file(&tmp_db);
    }
}
