# Space Markup Language (SML)
**Complete Coding & Authoring Guide for .space Pages, SpaceBrowser & SpaceIDE**  
*Specification v0.9  •  SpaceBrowser & SpaceIDE Engine — October 2026*

---

## 1. Introduction & Quick Start

Space Markup Language (SML) is the declarative spatial document language that powers `.space` (and `.sml`) pages in SpaceBrowser and SpaceIDE. Designed to replace verbose nested HTML angle brackets, fragile CSS floats, and heavy JavaScript bundles, SML expresses complete interactive studio pages, concept-album listening rooms, photography exhibitions, and decentralized webrings using clean curly-brace blocks.

- **Zero Closing-Tag Clutter:** Every element uses clean `tag "Title" (attributes) { ... }` blocks instead of repetitive `<div class="...">...</div>` markup.
- **Native 12-Column Spatial Grid:** Built-in responsive 12-column layout (`span: 1` through `span: 12`) with automatic row wrapping and visual drag-to-stretch support in SpaceIDE.
- **Reactive State Without JavaScript:** Declare variables in `@state { ... }`, bind forms directly by `name`, toggle views with `visible_if`, and mutate state from buttons via `set:` or `action:`.
- **Studio-Grade Audio & GPU Media:** Native multi-track FLAC/WAV/Ogg/MP3 `deck` players, background `@ambient` soundscapes, GPU-cached HTTPS/local photography, Before/After restoration sliders (`split_compare`), and stereoscopic `vr180` viewports.
- **Seamless Web Hosting:** Upload any `.space` file to any standard web host, CDN, or cloud folder and open its URL directly in SpaceBrowser.

### 1.1 File Naming, Encoding & Comments

- **File Extensions:** Save documents as `.space` (recommended for pages) or `.sml`. Both `.space` and `.sml` are treated identically by SpaceBrowser and SpaceIDE.
- **Text Encoding:** Save files as UTF-8 (with or without BOM; UTF-16 LE/BE with BOM is also automatically decoded when fetched over HTTP).
- **Comments:** Use `//` for single-line comments and `/* ... */` for multi-line block comments anywhere outside quoted strings.

### 1.2 Your First .space Page (Hello Space)

Create a plain text file named `hello.space`, paste the code below, and open it in SpaceBrowser (`File` / Address Bar) or SpaceIDE (`cargo run --bin space_ide`):

**hello.space — Minimal Complete Space Page**
```sml
// My first .space document
space "The River Studio" (version: "0.9.0", author: "Anne & Michael") {

    @theme {
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.88)
        accent: #d4af37
        font_heading: "helvetica"
        font_body: "georgia"
    }

    grid (columns: 12, gap: 16px) {
        panel "Welcome to Space" (span: 8, align: left, wrap: true) {
            headline: "Declarative Spatial Publishing"
            status: "Live in SpaceBrowser v0.9"

            p {
                "Welcome to a cleaner web. No closing tags, no CSS resets, and instant native rendering."
            }

            row (gap: 12px) {
                link "Explore SML Reference" (href: "space://sml.docs/reference.space", variant: "button")
                link "Visit Act II" (href: "act2.space")
            }
        }

        panel "Quick Notes" (span: 4) {
            ul {
                li { "12-column responsive layout" }
                li { "10 cross-platform fonts" }
                li { "FLAC & Ogg audio engine" }
            }
        }
    }
}
```

> [!TIP]
> **Instant Live Preview:** In SpaceBrowser, click the '</> Studio' button in the top bar to edit raw SML live next to the page, or click 'SpaceIDE' to visually drag, stretch, align, and inspect boxes on the canvas.

## 2. Core Syntax & Grammar Rules

Every `.space` document has a single root `space` block containing optional `@` directives (`@theme`, `@state`, `@ambient`) followed by layout containers and content nodes. Every node in SML follows one consistent pattern:

**Universal SML Node Anatomy**
```sml
tag_name "Optional Title String" (attr1: value1, attr2: "value2") {
    property_key: "property value"
    "Plain text paragraph or inline copy"

    child_tag "Child Title" (span: 6) {
        "Nested child content"
    }
}
```

### 2.1 The Four Optional Parts of Any Node

| Part | Syntax | Required? | Purpose & Examples |
| --- | --- | --- | --- |
| 1. Tag Name | `panel`, `h1`, `deck`, `@theme` | Yes | Identifies the element or directive type (case-insensitive for standard tags; lowercase by convention). |
| 2. Title | `"Songs of the Seasons"` | Optional | Primary heading, button label, link text, or track title placed right after the tag name. |
| 3. Attributes | `(span: 6, align: center)` | Optional | Comma- or space-separated `key: value` pairs inside parentheses `(...)` before the body block. |
| 4. Body Block | `{ ... }` | Optional | Holds `key: value` properties, quoted text strings, and nested child nodes. Leaf tags like `divider` or `h3 "Title"` can omit `{}`. |

### 2.2 Attributes (...) vs. Block Properties { key: value }

SML intentionally allows configuration either inline inside parentheses `(key: value)` or as lines inside curly braces `{ key: value }`. At runtime, `node.attr_or_prop(key)` checks inline attributes first and block properties second, so both styles work interchangeably.

**Equivalent Inline Attribute and Block Property Styles**
```sml
// Style A: Compact leaf node (no braces needed)
image (src: "art/cover.jpg", alt: "Album Cover", width: 480px)

// Style B: Structured block properties (ideal for multi-property media items)
item "Coastal Study" {
    src: "art/coastal.jpg"
    caption: "Morning tide photographed on 35mm film."
}
```

> [!IMPORTANT]
> **Quoting Values with Colons or Spaces:** Always wrap URLs (`"https://..."`, `"space://..."`), multi-word phrases, state expressions (`"active_tab == stage"`), and hex colors inside `@state` in double quotes `"..."` so colons and spaces are parsed as a single value.

### 2.3 Data Types, Units & Color Formats

| Value Type | Supported Syntax | Examples | Notes |
| --- | --- | --- | --- |
| Strings | `"double"` or `'single'` | `"Act I\nScene 2"` | Supports `\"`, `\'`, `\\`, `\n`, and `\t` escapes. |
| Numbers & Sizes | Plain, `px`, `pt`, `rem`, `em`, `%` | `16px`, `1.25rem`, `80%`, `108` | `1rem` / `1em` resolves to `16px`. |
| Booleans | `true`, `false`, `yes`, `no`, `1`, `0` | `wrap: true`, `open: true` | Used on `wrap`, `open`, `checked`, and `hidden`. |
| Hex Colors | `#RRGGBB` or `#RGB` | `#d4af37`, `#090b10`, `#fff` | 3-digit hex `#abc` expands automatically to `#aabbcc`. |
| RGB / RGBA | `rgb(r,g,b)` / `rgba(r,g,b,a)` | `rgba(18, 22, 32, 0.85)` | Alpha `a` accepts `0.0–1.0` float or `0–255` integer. |
| Named Colors | Built-in palette names | `gold`, `amber`, `crimson`, `teal`, `cream` | Also supports `white`, `black`, `red`, `green`, `blue`, `cyan`, `purple`, `violet`, `orange`, `coral`, `yellow`, `gray`, `silver`, `ivory`, `beige`. |

## 3. Document Directives (@theme, @state, @ambient)

Directives start with `@` and live directly inside the root `space "..." { ... }` block above your layout containers. They configure page-wide visuals, reactive state variables, and background audio.

### 3.1 @theme — Visual Palette & Typography Defaults

**Complete @theme Directive Example**
```sml
@theme {
    mode: dark                              // `dark` (default) or `light`
    background: #090b10                     // Canvas page background color
    surface: rgba(18, 22, 32, 0.85)         // Card & panel fill color
    accent: #d4af37                         // Links, active highlights, sliders & waveforms
    border: rgba(212, 175, 55, 0.28)        // 1px subtle frame border on cards/tables
    text_primary: #f0f4f8                   // Primary body & heading text color
    text_muted: #94a3b8                     // Subtitles, captions & status labels
    font_heading: "helvetica"               // Default font for panel titles & h2–h5
    font_body: "system-ui"                  // Default font for paragraphs, lists & inputs
    font_mono: "consolas / menlo"           // Default font for `code`, `pre`, `kbd`, `samp`
    font_display: "impact"                  // Default font for `h1` banners
    heading_size: 24px                      // Base h1/heading scale (clamped 12–72px)
    subheading_size: 16px                   // Secondary heading scale (clamped 10–56px)
    font_size: 14px                         // Base body copy size (clamped 9–48px)
}
```

> [!NOTE]
> **Light Mode Preset:** Setting `mode: light` inside `@theme` automatically switches all default surfaces to crisp daylight tones (`background: #f0f2f5`, `surface: #ffffff`, dark charcoal ink `#181b20`), which you can then customize property-by-property.

### 3.2 @state — Reactive Variables & Live Interpolation

The `@state` block defines named reactive variables stored in memory for the page session. Any form control (`input`, `select`, `textarea`), button (`set:` / `action:`), or state hash link (`#key=value`) reads and updates `@state` automatically—re-rendering dependent UI on the next frame.

**Declaring and Referencing @state Variables**
```sml
@state {
    active_tab: "stage"
    preferred_font: "georgia"
    studio_gain: "80"
    modal_open: "false"
}

// Reference a @state variable dynamically on a font property with `@state.<key>`:
p (font: "@state.preferred_font", size: 16px) {
    "This paragraph switches fonts live whenever preferred_font changes!"
}
```

### 3.3 @ambient — Background Soundscape Loop

The optional `@ambient` directive pairs your visual space with an atmospheric audio stem (local relative path) that the visitor can toggle on/off using the `🌊 Ambient` button in the SpaceBrowser toolbar.

**@ambient Directive**
```sml
@ambient {
    src: "audio/choral_drone_110hz.flac"
    volume: 0.15    // 0.0 (silent) to 1.0 (full gain)
}
```

## 4. Spatial Layout & The 12-Column Grid

SML uses a deterministic 12-column spatial grid so multi-column studio layouts never suffer from collapsed CSS floats or overlapping boxes.

### 4.1 How grid and span: 1..12 Work

- `grid (columns: 12, gap: 16px) { ... }` divides available viewport width into 12 proportional columns separated by `gap` pixels.
- Each direct child of `grid` specifies `(span: N)` from `1` to `12` (defaults to `12` full width if omitted).
- SpaceBrowser accumulates children left-to-right into a horizontal row until `sum(span) > 12`, at which point it automatically wraps to a new row.
- Common column splits: `span: 12` (full banner), `span: 6` + `span: 6` (50/50 split), `span: 4` + `span: 8` (sidebar + main stage), `span: 4` + `span: 4` + `span: 4` (three feature cards).

**12-Column Grid Row Wrapping Example**
```sml
grid (columns: 12, gap: 16px) {
    // Row 1: 12 columns (full width header)
    panel "Header Banner" (span: 12, align: center) {
        headline: "Full 12-Column Stage"
    }

    // Row 2: 4 + 8 = 12 columns (left sidebar + wide main deck)
    panel "Artist Bio" (span: 4) {
        "Left 1/3 column."
    }
    panel "Main Studio Console" (span: 8) {
        "Right 2/3 column."
    }

    // Row 3: 4 + 4 + 4 = 12 columns (three equal cards)
    card "Act I" (span: 4, badge: "Scene 1", href: "act1.space") { "Opening overture." }
    card "Act II" (span: 4, badge: "Scene 2", href: "act2.space") { "The river crossing." }
    card "Act III" (span: 4, badge: "Finale", href: "act3.space") { "Winter resolution." }
}
```

### 4.2 Complete Layout & Container Tag Reference

| Tag(s) | Key Attributes / Properties | Behavior & Best Use |
| --- | --- | --- |
| `grid` | `columns: 12`, `gap: 16px` | Primary 12-column responsive layout container. |
| `panel` | `span`, `align`, `wrap`, `height`, `avatar`, `headline`, `status`, `background` | Framed surface card with built-in optional circular avatar, bold headline, accent status line, and body children. |
| `card` | `span`, `badge`, `href`, `background`, `color` | Interactive feature card with rounded surface fill; becomes a clickable navigation card when `href` is set. |
| `row` / `nav` | `gap: 12px`, `align: left|center|right` | Horizontal wrapping toolbar/flex row for side-by-side buttons, links, inputs, or badges. |
| `hero` / `header` / `section` / `article` / `main` / `aside` / `footer` | `span`, `align`, `background`, `padding` | Semantic document sections with subtle framing or custom background tint. |
| `div` / `box` / `container` | `align`, `gap`, `background` | Lightweight borderless grouping container for vertical or inline flow children. |
| `navbar` + `nav_link` | `brand`, `href` | Top site navigation bar (`navbar "Brand" { nav_link "Home" (href: "...") }`). |
| `divider` / `hr` | *(none)* | Draws a 1px horizontal theme separator rule. |
| `spacer` | `height: 24px` | Adds explicit vertical breathing room (`default: 16px`; `br` adds compact line break). |

### 4.3 Alignment, Word Wrap & Canvas Coordinates

Any container or text block accepts these universal layout attributes (which are also the exact attributes written by SpaceIDE's visual toolbar):

- `align: left | center | right` — Controls horizontal alignment of headings, paragraphs, and inline button/link rows inside the container.
- `wrap: true | false` — Enables word wrapping (`true`, default) or single-line extended clipping (`false`).
- `height: 220px` — Sets a minimum vertical height in pixels on a `panel` or `card`.
- `x: 12, y: -8` — Fine-grained pixel offset nudges when freeform positioning is enabled in SpaceIDE.

## 5. Typography & The 10 Standard Fonts

SpaceBrowser ships with a curated 10-font cross-platform typography engine (including native macOS `.ttc` TrueType Collection unpacking). Every `.space` page can rely on these 10 canonical font names rendering cleanly across macOS, Windows, and Linux.

### 5.1 The 10 Canonical SML Fonts

| # | SML Font Name | Category | Accepted Aliases | Host OS Font Mapping & Role |
| --- | --- | --- | --- | --- |
| 1 | `system-ui` | Sans-Serif | `sans-serif`, `sf-pro`, `segoe-ui`, `roboto` | SF Pro (macOS), Segoe UI (Windows), Roboto/DejaVu (Linux). Clean UI controls. |
| 2 | `arial` | Sans-Serif | `arial-mt` | Arial / Liberation Sans. Neutral high-compatibility body copy. |
| 3 | `helvetica` | Sans-Serif | `helvetica-neue` | Helvetica / Helvetica Neue. Crisp neo-grotesque headings & cards. |
| 4 | `verdana` | Sans-Serif | `verdana` | Verdana. Wide letterforms engineered for small screen labels. |
| 5 | `georgia` | Serif | `serif`, `ui-serif` | Georgia. Warm editorial serif for lyrics, essays, and long-form reading. |
| 6 | `times` | Serif | `times new roman` | Times / Times New Roman. Formal academic & classical book layout. |
| 7 | `courier` | Monospace | `courier new` | Courier / Courier New. Typewriter manuscripts & fixed-width tables. |
| 8 | `consolas` | Monospace | `consolas / menlo`, `menlo`, `monospace`, `mono` | Menlo / SF Mono (macOS), Consolas (Windows). Source code & technical blocks. |
| 9 | `trebuchet` | Sans-Serif | `trebuchet ms` | Trebuchet MS. Expressive humanist sans-serif for headers & badges. |
| 10 | `impact` | Display | `display` | Impact / Arial Black. Condensed high-impact posters & callout banners. |

### 5.2 Headings, Paragraphs & Inline Text Formatting

**Typography & Rich Inline Spans**
```sml
panel "Editorial Typography" (span: 12) {
    h1 "ACT I: THE AMBER CONSERVATORY" (font: "impact", size: 30px, color: #d4af37)
    h2 "Scene 1 — Morning Rehearsal" (font: "helvetica")
    h3 "Libretto & Stage Directions" (font: "trebuchet")

    p (font: "georgia", size: 15.5px) {
        "Inline child tags flow naturally on the same line:"
        strong "Bold emphasis"
        em "Italic nuance"
        u "Underlined phrase"
        del "Struck-through draft"
        mark "Highlighted cue"
        code "render_sml_node()"
        kbd "Cmd + S"
        samp "200 OK"
        abbr "SML" (title: "Space Markup Language")
        sup "[1]"
        sub "H2O"
    }

    blockquote (cite: "Production Notebook, p. 14", font: "georgia") {
        "Let the fretless bass carry the counter-melody before the choir enters."
    }

    pre (font: "consolas / menlo") {
        "Tempo: 108 BPM  |  Time Signature: 7/8\nKey: D Dorian   |  Master Bus: -14 LUFS"
    }

    ruby {
        "空間"
        rt { "kūkan (Space)" }
    }

    address { "Recorded in Hoole, Chester • space://saxon.studio" }
    time (datetime: "2026-10-30") { "October 30, 2026" }
}
```

## 6. Links, Portals & File Downloads

### 6.1 Links (link / a) & URL Resolution Rules

The `link` tag navigates to local `.space` files, remote `.space` pages over HTTPS, standard HTML websites (automatically converted to SML on the fly), built-in `space://` portals, or `#key=value` in-page state hashes.

**Link Variants & Target Schemes**
```sml
row (gap: 12px) {
    // 1. Standard underlined text link to a relative .space page on the same website/folder
    link "Read Act II →" (href: "act2.space")

    // 2. Filled CTA button-styled link (`variant: "button"`)
    link "Launch Studio Page" (
        href: "https://yoursite.com/spaces/conservatory.space",
        variant: "button",
        background: #d4af37,
        color: #090b10
    )

    // 3. Root-relative link (resolves against remote domain root when hosted online)
    link "Main Index" (href: "/index.space")

    // 4. In-page reactive @state mutation via `#key=value`
    link "Switch to Gallery Tab" (href: "#active_tab=gallery")

    // 5. Clickable image link (wrap an `image` or `svg` inside `link`)
    link (href: "https://yoursite.com/album.space") {
        image (src: "art/album_thumb.jpg", width: 120px, alt: "Open Album Space")
    }
}
```

> [!IMPORTANT]
> **Remote .space Pages Render Directly (Never Forced to Download):** When you host a `.space` or `.sml` file on the internet, web servers often send `Content-Type: application/octet-stream` or `Content-Disposition: attachment`. SpaceBrowser automatically detects `.space`/`.sml` URLs and SML content headers and renders the page directly on screen instead of downloading it. Users who want the raw file can right-click any link and choose 'Download Link As…'.

### 6.2 Decentralized Webring Portals (portals & portal)

Use `portals` to display a multi-column grid of peer space cards linking collaborating artists, chapters, or related `.space` domains:

**Webring Portals Grid**
```sml
portals "Connected Spaces" (span: 8, columns: 3) {
    portal "Anne's Lyric Study" {
        target: "https://yoursite.com/anne/index.space"
        badge: "Poet & Lyricist"
    }
    portal "Prog Opera Ring" {
        target: "space://prog.ring/hub.space"
        badge: "Theatrical Guild"
    }
    portal "SML Specification" {
        target: "space://sml.docs/reference.space"
        badge: "Tag & Font Docs"
    }
}
```

### 6.3 Explicit File Download Cards (download)

When you want visitors to download binary assets—such as lossless `.flac` stems, `.zip` press kits, sheet-music `.pdf` scores, or installers—use the dedicated `download` widget, which provides both one-click save to `~/Downloads` and a `Save As…` folder picker:

**Explicit File Download Card**
```sml
download "Autumn's Approach — Lossless Master Stem (.flac)" {
    src: "https://yoursite.com/audio/autumns_approach_24bit.flac"
    filename: "01_Autumns_Approach_24bit.flac"
    size: "42.8 MB"
}
```

## 7. Rich Media: Galleries, Audio Decks, SVG & Canvas

### 7.1 Standalone Images (image) & Captioned Figures (figure)

**Images & Figures**
```sml
figure {
    image (
        src: "https://yoursite.com/art/studio_panorama.jpg",
        alt: "Mixing console at dusk",
        width: 680px
    )
    figcaption { "Figure 1 — Analog outboard rack and spatial monitoring setup." }
}
```

### 7.2 Multi-Column Visual Galleries & Interactive Modes (gallery)

The `gallery` widget arranges `item` plates in `columns: N` (default `3`) with asynchronous background HTTP/disk fetching and GPU texture caching. Each `item` supports three visual modes:

| Item Mode | Syntax | Required Properties | Interactive Behavior |
| --- | --- | --- | --- |
| Standard Plate | `item "Title" { ... }` | `src`, optional `caption` | Renders crisp aspect-preserved GPU texture plate with caption. |
| Before / After Slider | `item "Title" (mode: split_compare)` | `before`, `after`, optional `caption` | Interactive horizontal split-comparison slider for photo restorations or mix/visual A-B checks. |
| VR180 Stereoscopic | `item "Title" (mode: vr180)` | `src`, optional `caption` | Stereoscopic Side-by-Side 3D viewport framing. |

**Gallery Combining Standard, Before/After Split Slider & VR180**
```sml
gallery "Visual Works & Restorations" (span: 12, columns: 3) {
    item "Coastal Study" {
        src: "art/coastal_study.jpg"
        caption: "Fetched into GPU texture cache."
    }
    item "Victorian Portrait Restoration" (mode: split_compare) {
        before: "art/portrait_damaged.jpg"
        after: "art/portrait_restored.jpg"
        caption: "Drag the split slider to inspect restoration detail."
    }
    item "Stage Lighting Study" (mode: vr180) {
        src: "art/stage_sbs.jpg"
        caption: "Stereoscopic 180-degree stage capture."
    }
}
```

### 7.3 Multi-Track Audio Decks (deck & track)

SpaceBrowser includes a dual-sink native Rust audio engine (`rodio`) capable of playing local lossless `.flac`, `.wav`, `.ogg`, and `.mp3` tracks with real-time animated spectrum bars.

**Multi-Track Audio Deck**
```sml
deck "Songs of the Seasons" (span: 8) {
    visualizer: waveform_glow   // `waveform_glow` or `spectrum_master`

    track "01. Autumn's Approach" (duration: "04:32", bpm: 108) {
        src: "audio/autumns_approach.flac"
        notes: "Fretless bass, woodwinds & 4-part vocal harmonies"
    }
    track "02. Winter Solstice (Choral)" (duration: "06:15", bpm: 84) {
        src: "audio/winter_solstice.flac"
        notes: "Recorded with ambient rainfall & chamber choir"
    }
}

// Compact single-file player is also available via `audio`:
audio "Demo Cue (Rough Mix)" (src: "audio/demo_cue.mp3")
```

### 7.4 Inline Vector Icons (svg), Procedural Canvas & Guestbook

**Inline SVG Vector Graphics, Procedural Canvas & Guestbook**
```sml
// Crisp resolution-independent vector icon using SVG path commands (M, L, H, V, C, Z)
svg (viewBox: "0 0 24 24", width: 24px, height: 24px, fill: "#d4af37") {
    path (d: "M12 2 L15 9 L22 9 L16.5 14 L18.5 21 L12 17 L5.5 21 L7.5 14 L2 9 L9 9 Z")
}

// Animated procedural harmonic wave canvas
canvas "Live Harmonic Oscilloscope" (height: 96px) {
    mode: "sine_grid"
}

// Interactive visitor guestbook card
guestbook "Visitor Register" (span: 4) {
    moderation: owner_approval
}
```

## 8. Lists, Data Tables, Disclosures & Gauges

### 8.1 Unordered, Ordered & Description Lists (ul, ol, dl)

**List Structures**
```sml
ul {
    li { "Unordered bullet item one" }
    li { "Unordered bullet item two" }
}

ol (start: 1) {
    li { "First numbered step" }
    li { "Second numbered step" }
}

dl {
    dt "SML"
    dd { "Space Markup Language — declarative spatial web format." }
    dt "SpaceIDE"
    dd { "Visual drag-and-stretch + live SML code authoring environment." }
}
```

### 8.2 Data Tables & Proportional Layout Tables (table)

Tables support `caption`, `thead`, `tbody`, `tfoot`, rows (`tr`), header cells (`th`), and data cells (`td`). Adding `border: "0"` switches the table into a clean borderless proportional multi-column layout (supporting `width: "25%"` and `align: "center"` on `td`).

**Structured Data Table**
```sml
table {
    caption "Album Master Tracklist"
    thead {
        tr {
            th "#"
            th "Track Title"
            th "Key"
            th "Duration"
        }
    }
    tbody {
        tr {
            td { "01" }
            td { "Autumn's Approach" }
            td { "D Dorian" }
            td { "04:32" }
        }
        tr {
            td { "02" }
            td { "Winter Solstice" }
            td { "G Minor" }
            td { "06:15" }
        }
    }
}
```

### 8.3 Collapsible Accordions (details) & Gauges (progress, meter)

**Zero-JS Accordion & Telemetry Bars**
```sml
details (open: true) {
    summary "Liner Notes & Recording Credits (Click to Expand / Collapse)"
    p {
        "Engineered and mixed on native Rust DSP pipelines with zero external scripts."
    }
}

label "Album Mastering Progress"
progress (value: 85, max: 100)

label "Headroom Level"
meter (value: 0.82, min: 0.0, max: 1.0, low: 0.25, high: 0.85, optimum: 0.75)
```

## 9. Reactive State, Conditional Views, Forms & Modals

SML eliminates the need for DOM scripting by connecting `@state`, `visible_if`, buttons, forms, and modal `dialog` windows into one declarative loop.

### 9.1 Conditional Visibility (visible_if) & State Buttons (set:)

- **Equality Check:** `visible_if: active_tab == "music"` renders the node only when `@state.active_tab` equals `"music"`.
- **Inequality Check:** `visible_if: active_tab != "hidden"` renders the node whenever `@state.active_tab` is anything else.
- **Multi-Variable Mutation:** `button "Open" (set: "active_tab=music; modal_info=false")` updates multiple `@state` keys in one click (separated by `;`).
- **Action Shorthand:** `action: "key=value"` inside a button also mutates `@state` directly.

**Multi-Tab Switching Pattern Using @state + visible_if + set:**
```sml
@state {
    view: "overview"
}

row (gap: 10px) {
    button "Overview" (set: "view=overview")
    button "Lyrics" (set: "view=lyrics")
    button "Credits" (set: "view=credits")
}

panel "Overview Panel" (span: 12, visible_if: view == "overview") {
    "Shown when view == overview."
}
panel "Lyrics Panel" (span: 12, visible_if: view == "lyrics") {
    "Shown when view == lyrics."
}
panel "Credits Panel" (span: 12, visible_if: view == "credits") {
    "Shown when view == credits."
}
```

### 9.2 Reactive Forms, Inputs & Live Outputs

Every form control binds two-way to `@state` via its `name` attribute. If `form (action: "https://...")` specifies an HTTP URL, clicking a `type: "submit"` button or pressing `Enter` in a text/search box automatically serializes all named fields inside that `form` as URL query parameters and navigates to the result.

| Control Syntax | Attributes | Bound @state Value |
| --- | --- | --- |
| `input (type: "text")` | `name`, `placeholder`, `value`, `width`, `size` | Live single-line string (`email`, `search`, `password` also supported). |
| `input (type: "number")` | `name`, `value` | Draggable numeric field. |
| `input (type: "range")` | `name`, `min`, `max` | Interactive slider writing integer string (`"0"`–`"100"`). |
| `input (type: "checkbox")` | `name`, `label`, `checked` | Writes `"true"` or `"false"`. |
| `input (type: "radio")` | `name`, `value`, `label` | Sets `@state[name]` to the chosen radio's `value`. |
| `input (type: "color")` | `name` | Native RGBA swatch picker writing `#rrggbb` hex string. |
| `input (type: "file")` | `name` | Opens native OS file dialog and stores selected file path. |
| `input (type: "hidden")` | `name`, `value` | Invisible parameter included automatically on form submit. |
| `textarea` | `name` | Multi-line text editor bound to `@state[name]`. |
| `select { option ... }` | `name` on `select`; `value` on `option` | Dropdown menu updating `@state[name]`. |
| `output` | `name`, `label` | Displays live read-only value of `@state[name]`. |

### 9.3 Native Modal Dialogs (dialog / modal)

**Declarative Modal Dialog Window**
```sml
@state {
    show_about: "false"
}

button "Open Studio Credits" (set: "show_about=true")

dialog "About The Recording" (open_if: "show_about == true") {
    p { "Recorded in 24-bit / 96kHz stereo and authored natively in Space Markup Language." }
    button "Close" (set: "show_about=false")
}
```

## 10. Visual Authoring in SpaceIDE & Publishing Online

### 10.1 SpaceIDE Visual + Live Code Workflow

SpaceIDE can be launched directly inside SpaceBrowser (via the `🎨 SpaceIDE` toolbar button or `Tools ▾` menu) or as a standalone desktop app (`cargo run --bin space_ide`). Changes on the visual canvas rewrite clean, human-readable SML in the right-hand code editor in real time—and typing in the SML editor updates the visual canvas on every keystroke.

| SpaceIDE Action | How to Perform It | Generated SML Mutation |
| --- | --- | --- |
| Select & Inspect | Click any box/paragraph (double-click to open Property Inspector) | Highlights node and exposes title, `span`, `align`, `wrap`, `font`, and colors. |
| Reorder Cards | Click and drag any card across a sibling card | Swaps node order cleanly inside the parent `grid` or container. |
| Stretch Columns | Drag the **right edge** resize handle horizontally | Snaps `span: 1` through `span: 12` dynamically on the 12-column grid. |
| Stretch Height | Drag the **bottom edge** resize handle vertically | Updates `height: <px>` on the selected box. |
| Align & Word-Wrap | Click `Left`, `Center`, `Right`, or `Wrap` in top toolbar | Injects `align: left|center|right` and `wrap: true|false`. |
| Add Picture (`🖼️`) | Click `Add Pic` in top toolbar and choose an image file | Loads GPU texture immediately and appends an `item` or `image` block into SML. |
| Undo / Redo | Click Undo/Redo icons or press `Cmd+Z` / `Cmd+Shift+Z` | Restores full SML document snapshot stack. |

### 10.2 Publishing .space Pages to the Internet

Because `.space` files are lightweight UTF-8 text documents with standard relative asset paths, you can host them on **any** web server, static host, CDN, or cloud storage bucket—no special backend server is required.

- **1. Organize Your Folder Cleanly:** Place `index.space` alongside relative asset folders such as `art/` (JPG/PNG/WebP images) and `audio/` (`.flac`, `.ogg`, `.mp3` files), plus any linked pages (`act2.space`, `lyrics.space`).
- **2. Use Relative Paths for Portability:** Write `src: "art/cover.jpg"` and `href: "act2.space"` so the exact same folder works locally on your Mac AND after uploading to `https://yourdomain.com/spaces/`.
- **3. Upload Anywhere:** Upload via SFTP/cPanel, GitHub Pages / Cloudflare Pages / Netlify / Vercel, Amazon S3, Neocities, or WordPress/Wix media uploads. Even if your host serves `.space` with `application/octet-stream` or `Content-Disposition: attachment`, SpaceBrowser will render the page directly.
- **4. Share Your Link:** Visitors can paste `yourdomain.com/index.space`, `https://yourdomain.com/index.space`, or `space://yourdomain.com/index.space` straight into the SpaceBrowser Address Bar.
- **5. Optional MIME Header (Nice-to-Have):** If you control `.htaccess` or Nginx, adding `AddType text/space .space .sml` (Apache) lets traditional browsers also preview the plain SML source cleanly.

## 11. Complete Copy-Paste Studio Template

Below is a complete, production-ready `.space` template demonstrating `@theme`, `@state`, `@ambient`, a 12-column `grid`, tab navigation, an audio `deck`, a `gallery` with a Before/After restoration slider, a reactive `form`, a modal `dialog`, and `portals`:

**studio_template.space — Complete Multi-View Space Page**
```sml
space "The Amber Studio" (version: "0.9.0", author: "Your Name") {

    @theme {
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.88)
        accent: #d4af37
        border: rgba(212, 175, 55, 0.28)
        font_heading: "helvetica"
        font_body: "system-ui"
        font_mono: "consolas / menlo"
        font_display: "impact"
    }

    @state {
        tab: "home"
        listener_name: ""
        favorite_mix: "studio"
        credits_open: "false"
    }

    @ambient {
        src: "audio/room_tone.flac"
        volume: 0.12
    }

    grid (columns: 12, gap: 16px) {

        // Top Navigation Banner (12 columns)
        panel "The Amber Studio" (span: 12, align: center) {
            headline: "Spatial Music, Photography & Interactive Liner Notes"
            row (gap: 10px, align: center) {
                button "Home Stage" (set: "tab=home")
                button "Visual Gallery" (set: "tab=gallery")
                button "Listener Notes" (set: "tab=feedback")
                button "Credits" (set: "credits_open=true")
            }
        }

        // --- TAB 1: HOME STAGE (4 + 8 = 12 columns) ---
        panel "Artist Introduction" (span: 4, visible_if: tab == "home") {
            avatar: "art/portrait.jpg"
            headline: "Composer & Visual Author"
            status: "New release online in .space format"
            p (font: "georgia", size: 15px) {
                "Crafted natively in Space Markup Language with lossless audio and GPU-cached plates."
            }
            link "Download Press Kit (.zip)" (href: "files/press_kit.zip", variant: "button")
        }

        deck "Featured Album Selections" (span: 8, visible_if: tab == "home") {
            visualizer: waveform_glow
            track "01. Overture at Dawn" (duration: "03:48", bpm: 96) {
                src: "audio/01_overture.flac"
                notes: "12-string acoustic guitar, oboe & string quartet"
            }
            track "02. Lanterns on the Water" (duration: "05:20", bpm: 112) {
                src: "audio/02_lanterns.flac"
                notes: "Fretless bass, analog synth brass & choir"
            }
        }

        // --- TAB 2: GALLERY (12 columns) ---
        gallery "Studio Plates & Restorations" (span: 12, columns: 2, visible_if: tab == "gallery") {
            item "Session Panorama" {
                src: "art/session_wide.jpg"
                caption: "Live ensemble tracking room."
            }
            item "Cover Sleeve Restoration" (mode: split_compare) {
                before: "art/sleeve_original.jpg"
                after: "art/sleeve_restored.jpg"
                caption: "Drag slider to compare original scan vs. restored plate."
            }
        }

        // --- TAB 3: REACTIVE FORM (7 + 5 = 12 columns) ---
        panel "Listener Register" (span: 7, visible_if: tab == "feedback") {
            form {
                fieldset {
                    legend "Share Your Listening Setup"
                    label "Your Name"
                    input (type: "text", name: "listener_name", placeholder: "Enter your name...")

                    label "Preferred Mix"
                    select (name: "favorite_mix") {
                        option "Studio Master (24-bit)" (value: "studio")
                        option "Binaural Headphone Mix" (value: "binaural")
                        option "Instrumental Stem Mix" (value: "instrumental")
                    }
                    button "Reset" (type: "reset")
                }
            }
        }

        panel "Live State Preview" (span: 5, visible_if: tab == "feedback") {
            h3 "Bound @state Values"
            output (name: "listener_name", label: "Listener")
            output (name: "favorite_mix", label: "Selected Mix")
        }

        // --- FOOTER PORTALS ---
        portals "Explore Related Spaces" (span: 12, columns: 3) {
            portal "Act II Space" {
                target: "act2.space"
                badge: "Next Chapter"
            }
            portal "SML Reference" {
                target: "space://sml.docs/reference.space"
                badge: "Built-In Spec"
            }
            portal "Main Website" {
                target: "https://example.com"
                badge: "HTML Auto-Convert"
            }
        }

        // --- MODAL DIALOG ---
        dialog "Album & Space Credits" (open_if: "credits_open == true") {
            p (font: "georgia") {
                "Written, recorded, and published directly as a .space document for SpaceBrowser v0.9."
            }
            button "Close Window" (set: "credits_open=false")
        }
    }
}
```
