# 🌌 Space Browser v1.0.0 — The Decentralized `.space` Browser, SpaceIDE & Studio Suite

Welcome to **Space Browser v1.0.0** a fast, native Rust browser and visual web-creation suite built for **SML (`.space`)** documents, zero-JavaScript interactive modules (`.scm`), decentralized mesh networking, and modern web compatibility.

---
![SpaceBrowser Screen Shot](SpaceBrowser.png)

## ✨ What's New & Highlights

### 📦 Zero-JS `.scm` Space Code Module System
Bring rich interactivity, animations, and native apps to `.space` pages without a single line of JavaScript:
- **`motion.scm` & `gsap.scm`** — Scroll-reveal cards, bounce/elastic/back easing, staggered entrances, floating cards, parallax, shimmer, count-up KPIs, marquees, and scroll progress bars.
- **`bootstrap.scm` & `jquery.scm`** — Native accordions, interactive tabs, dismissible toasts, modals, fade/slide toggles, click-to-copy, and back-to-top buttons.
- **`moment.scm`** Live digital clocks, dates, launch countdown timers, and relative timestamps (`fromNow`).
- **`pageturn.scm`** 60 FPS GPU-accelerated book page-turn transitions.
- **`hotspots.scm`** Shaped interactive `<image_map>` hotspots (circle, radar, triangle, diamond, hexagon, and free-form polygons with ray-casting hit-testing).
- **`colorful.scm` & `heading_shadow.scm`** Live HSV/Hex color picker and selective static, 3D, neon, and mouse-light heading shadows.
- **`studio_ui.scm`** VST-inspired brushed-metal navigation bars, backlit LED hardware switches, and 7 console color themes.
- **`universe.scm`** Embeds the full native Rust **Space Universe** N-body gravitational simulator directly inside any `.space` webpage.

---

### 🛰 The Bridge — Interactive Home Deck & Media Engine
**Looping 1080p MP4 Video Backgrounds**: Powered by a native GPU video pipeline supporting seamless looping backgrounds inside `<image_map>` stages (`home.space`).
**8 Interactive Cockpit Hotspots**: Shaped clickable zones with live hover telemetry linking to the full Bridge suite (`cinema.space`, `stardust.space`, `code.space`, `ide-guide.space`, `webring.space`).
**Over 130+ Reworked CSS Zen Garden & `.scm` Demo Sites**: Bundled under `media/` with fitted `web_stage` layouts and an upgraded HTML to `.space` converter.

---

![SpaceIDE Screen Shot](SpaceIDE.png)

### ⊞ SpaceIDE Visual + Live Code Studio
Build, restyle, or convert websites visually with real-time SML source synchronization:
**Interactive `<image_map>` & `<hotspot>` Editor**: See your background image or video live in SpaceIDE, resize/position map panels, pick hotspot shapes, and drag polygon vertices directly on screen.
**Element & Inline Text Inspector**: Per-paragraph rich text isolation (Bold, Italic, Underline, Font, Bullets, Color), persistent text highlights while using right-click menus or color swatches, and definable button `W:`/`H:` sizing.
**Built-in Creative Tools**: **Zen Picture Studio & Templates**, **AI Website Builder**, **SQL Database Studio** (SQLite / PostgreSQL / MySQL / HTTP), and **HTML-to-`.space` Recoder**.
**Standalone or Split-View**: Run SpaceIDE seamlessly inside SpaceBrowser or pop it out into its own native window (`space-ide`).

---

### 🌐 68 World Languages & Regional Websites
**17 Built-in Languages**: English, Spanish, French, German, Portuguese, Italian, Dutch, Polish, Russian, Chinese (Simplified), Japanese, Korean, Hindi, Modern Standard Arabic, Bengali, Indonesian, and Urdu.
**51 External Importable Language Packs** (`languages/external/`): Covering the remaining top world languages (Vietnamese, Turkish, Swahili, Hausa, Marathi, Telugu, Tamil, Cantonese, Wu, Tagalog, Persian, Javanese, Gujarati, Thai, Punjabi, Ukrainian, Malayalam, Kannada, Pashto, Nigerian Pidgin, Egyptian Arabic), all major European languages (Nordic, Central/Eastern Europe, Baltic, Mediterranean/Balkans), and Celtic/regional languages (**Welsh, Irish, Scottish Gaelic, Scots, Cornish, Breton, Catalan, Basque, Galician**).
**Live Switching & Community Packs**: Switch languages live across SpaceBrowser & SpaceIDE (menus, top bars, right-click menus, and Inspector), jump to curated **Local Websites** per language, auto-load localized `.space` siblings (`home.<lang>.space`), and import/export JSON language packs in one click.
**Automatic International Font Fallbacks**: Built-in OS fallback chains for CJK, Cyrillic, Devanagari, Bengali, Arabic/Urdu, Telugu, Gujarati, Kannada, Gurmukhi, Thai, Tamil, and Malayalam.

---

### 🌌 Space Universe (Bundled App & Embedded Applet)
Included both as an embedded `.scm` module (`universe.scm`) and as a standalone native executable (**`space_universe`**) for exploring real-time N-body gravitational simulations.

---

### 🧭 Browser Experience & Quality of Life
**Right-Click Context Menus Everywhere**: Open links in a new tab from any inline link, image, standard `<button>`, hardware `studio_switch`, or `studio_nav` navbar switch.
**Chrome-Style Left Tab Bar**, **Bookmarks & Encrypted Password Vault**, **File Downloader**, **Print Studio**, and **Customizable Cosmic Chrome Themes** (with custom menu bar background images).

---

## 📦 What's Included in Each Release Package

| Component | Description |
| --- | --- |
| `space_browser` | Main Space Browser application (`.space` / SML + WebView + Mesh Router) |
| `space-ide` | Standalone SpaceIDE Visual + Live SML Code Editor |
| `space-directory` | Decentralized SpacePages directory server & registry tool |
| `space_universe` | Standalone Space-Mint Desktop Universe N-body simulator |
| `home.space` & Bridge sites | Interactive Bridge home deck (`home.space`, `cinema.space`, `stardust.space`, `code.space`, `ide-guide.space`, `webring.space`, `spacelist.space`, `yellowpages.space`) |
| `media/` | All `.scm` modules (`media/modules/`), Zen Garden & `.scm` demo sites, images, GIFs, and 1080p cockpit MP4 |
| `languages/` | 17 built-in language packs + 51 external packs in `languages/external/` |
| `directory/` & `docs/` | Local directory registry and the complete **Space Coding Guide** (`.md`, `.pdf`, `.docx`) |

---

## 💻 Downloads & Installation

Download the latest version from the [Releases page]([https://github.com](https://github.com/micsax2-max/Space-Browser/releases/tag/SpaceBrowser)).

- **macOS (Apple Silicon)**: `Space Browser_1.0.0_aarch64.dmg` / `.app`
- **macOS (Intel)**: `Space Browser_1.0.0_x64.dmg` / `.app`
- **Linux (Debian / Ubuntu / Linux Mint)**: `space_browser_1.0.0_amd64.deb` & `.AppImage`
  - *Linux dependencies*: `sqlite3`, `ffmpeg`, `libgtk-3-0`, `libwebkit2gtk-4.1-0` (or `4.0`), `libasound2`
- **Windows (x64)**: `Space Browser_1.0.0_x64-setup.exe` (NSIS installer)

---

## 🛠 Building & Packaging from Source

```bash
# Build all 4 release binaries (space_browser, space-ide, space-directory, space_universe)
cargo build --release

# Create platform installers (choose packager.toml, packagerIntel.toml, packagerLinux.toml, or packagerWindows.toml)
cargo packager --release --config packager.toml
```

---

*Built by Michael Saxon — [space-sml.com](https://space-sml.com)*
