pub const DEFAULT_SML: &str = include_str!("../home.space");
pub const INTERNET2_CINEMA_SML: &str = include_str!("../cinema.space");
pub const INTERNET2_STARDUST_SML: &str = include_str!("../stardust.space");
pub const INTERNET2_CODE_SML: &str = include_str!("../code.space");
pub const INTERNET2_IDE_GUIDE_SML: &str = include_str!("../ide-guide.space");
pub const INTERNET2_WEBRING_SML: &str = include_str!("../webring.space");

pub const PORTAL_CONSERVATORY_SML: &str = r##"space "The Amber Conservatory" (version: "0.9.0", author: "Michael Saxon", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {

    @theme {
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.85)
        accent: #d4af37
        border: rgba(212, 175, 55, 0.28)
        font_heading: "helvetica"
        font_body: "system-ui"
        font_mono: "consolas / menlo"
        font_display: "impact"
        heading_size: 24.0px
        subheading_size: 16.0px
        font_size: 14.0px
    }

    @state {
        active_tab: "stage"
    }

    @ambient {
        src: "audio/choral_drone_110hz.flac"
        volume: 0.15
    }

    navbar "THE AMBER CONSERVATORY" (href: "#active_tab=stage") {
        nav_link "Studio Stage" (set: "active_tab=stage", href: "#stage")
        nav_link "Listening Room" (set: "active_tab=music", href: "#music")
        nav_link "Restorations" (set: "active_tab=gallery", href: "#gallery")
        nav_link "Anne's Lyric Study" (href: "space://anne.local/index.space")
        nav_link "SML Spec" (href: "space://sml.docs/reference.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }

    banner "THE AMBER CONSERVATORY — STUDIO & RESTORATION EXHIBITION" (
        src: "media/an_architect_58252142.jpg",
        images: "media/an_architect_58252142.jpg, media/high-res-coastal-study.jpeg, media/Spatial_design_drawing_equipment_b06568f0.jpg",
        interval: 4s,
        height: 220px,
        radius: 12px,
        dim: 0.35,
        full_resolution: true,
        subtitle: "Multi-Image Slideshow Banner (4s Timer) • Lossless FLAC Audio • GPU Split-Compare Restorations"
    ) {}

    grid (columns: 12, gap: 16px) {

        panel "Spatial Stage & Control Center" (span: 12) {
            headline: "Modular SpaceBrowser Engine v0.8.0 — Faithful Web Renderer & File Downloader"
            status: "CSS-aware HTML → SML conversion, 10 Standard Fonts, and Downloads Manager active"

            row (gap: 12px) {
                button "🎭 Full Studio Stage (Split View)" {
                    action: set_stage
                }
                button "🎵 Expanded Audio Deck (12-Col)" {
                    action: set_music
                }
                button "🖼 Restoration Gallery (12-Col)" {
                    action: set_gallery
                }
                link "📖 Open SML Tag & Font Reference →" (href: "space://sml.docs/reference.space")
            }
        }

        panel "The Composer's Desk" (span: 4, visible_if: active_tab == "stage") {
            avatar: "media/an_architect_58252142.jpg"
            headline: "Songwriter & Architect"
            status: "Mixing Act II in the studio"

            image (
                src: "media/an_architect_58252142.jpg",
                alt: "Songwriter & Architect at Studio Desk",
                radius: 8px
            )

            p (font: "georgia", size: 14px) {
                "Modular SML architecture with native typography, reactive forms, tables, semantic blocks, and live HTML-to-SML conversion."
            }

            blockquote (cite: "Conservatory Notes") {
                "Every legacy HTML element now has a clean, declarative home in Space Markup Language."
            }
        }

        deck "Songs of the Seasons" (span: 8, visible_if: active_tab == "stage") {
            visualizer: waveform_glow
            track "01. Autumn's Approach" (duration: "04:32", bpm: 108) {
                src: "audio/autumns_approach.flac"
                notes: "Fretless bass, woodwinds & multi-part vocal harmonies"
            }
            track "02. Winter Solstice (Choral)" (duration: "06:15", bpm: 84) {
                src: "audio/winter_solstice.flac"
                notes: "Recorded with ambient rainfall & 4-part choir"
            }
        }

        gallery "Visual Works & Restorations" (span: 12, columns: 3, visible_if: active_tab == "stage") {
            item "High-Res Coastal Study" {
                src: "media/high-res-coastal-study.jpeg"
                caption: "High-resolution coastal study loaded into GPU texture cache."
            }
            item "Victorian Portrait Restoration" (mode: split_compare) {
                before: "media/Damaged_Victorian_portrait_oil_p…_0705f152.jpg"
                after: "media/Damaged_Victorian_portrait_oil_p…_be8a78cd.jpg"
                caption: "Interactive Before / After Victorian portrait split slider."
            }
            item "Stereoscopic VR180 Stage" (mode: vr180) {
                src: "media/People_playing_beach_volleyball_29d5eca1_2K.jpg"
                caption: "Equirectangular Side-by-Side 3D stereoscopic viewport."
            }
        }

        deck "Master Listening Room (Full 12-Column Span)" (span: 12, visible_if: active_tab == "music") {
            visualizer: spectrum_master
            track "01. Autumn's Approach" (duration: "04:32", bpm: 108) {
                src: "audio/autumns_approach.flac"
                notes: "Full-width master waveform view clamped cleanly"
            }
            track "02. Winter Solstice (Choral)" (duration: "06:15", bpm: 84) {
                src: "audio/winter_solstice.flac"
                notes: "4-part choir master bus"
            }
        }

        gallery "Exhibition View (2 Large Columns)" (span: 12, columns: 2, visible_if: active_tab == "gallery") {
            item "High-Res Coastal Study" {
                src: "media/high-res-coastal-study.jpeg"
                caption: "Large exhibition plate clamped cleanly inside viewport."
            }
            item "Victorian Portrait Restoration" (mode: split_compare) {
                before: "media/Damaged_Victorian_portrait_oil_p…_0705f152.jpg"
                after: "media/Damaged_Victorian_portrait_oil_p…_be8a78cd.jpg"
                caption: "Drag slider to compare restoration."
            }
        }

        portals "Connected Spaces (Webring)" (span: 8, columns: 4) {
            portal "SpacePages Directory" {
                target: "space://spacelist.space"
                badge: "Yellow Pages & Search"
            }
            portal "Anne's Way" {
                target: "space://anne.local/index.space"
                badge: "Lyricist & Collaborator"
            }
            portal "Prog Opera Ring" {
                target: "space://prog.ring/hub.space"
                badge: "Theatrical Guild"
            }
            portal "Rust Audio Lab" {
                target: "space://dsp.rust/main.space"
                badge: "DSP & Synths"
            }
        }

        guestbook "Visitor Register" (span: 4) {
            moderation: owner_approval
        }
    }
}"##;

pub const PORTAL_ANNE_SML: &str = r##"space "Anne's Lyric Study" (version: "0.9.0", author: "Anne Saxon", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {
    @theme {
        mode: dark
        background: #100c14
        surface: rgba(32, 22, 42, 0.84)
        accent: #c084fc
        border: rgba(192, 132, 252, 0.28)
        font_heading: "trebuchet"
        font_body: "georgia"
        font_mono: "consolas"
    }
    @state {
        current_verse: "Verse I"
    }
    navbar "ANNE'S LYRIC STUDY" (href: "#top") {
        nav_link "Verse I — River Dee" (set: "current_verse=Verse I")
        nav_link "Verse II — Solstice" (set: "current_verse=Verse II")
        nav_link "Amber Conservatory" (href: "space://conservatory.space")
        nav_link "SML Spec" (href: "space://sml.docs/reference.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }
    banner "SEASONAL LIBRETTI & MANUSCRIPT FOLIOS" (
        src: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg",
        images: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg, media/space-code-on-paper.jpeg, media/Spatial_design_drawing_equipment_b06568f0.jpg",
        interval: 4s,
        height: 210px,
        radius: 12px,
        dim: 0.32,
        full_resolution: true,
        subtitle: "Timed Multi-Image Banner (4s Interval) • Top Navigation Bar Without Legacy Header Chrome"
    ) {}
    grid (columns: 12, gap: 16px) {
        panel "The Lyricist's Sanctuary" (span: 5) {
            headline: "Poet, Lyricist & Storyteller"
            status: "Drafting verses in Georgia & Trebuchet"
            image (
                src: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg",
                alt: "Anne Writing Lyrics on Paper",
                radius: 10px
            )
            p {
                "Words shaped for theatrical melodies and seasonal reflections."
            }
            row (gap: 10px) {
                button "Verse I" {
                    action: set_verse1
                }
                button "Verse II" {
                    action: set_verse2
                }
            }
        }
        panel "Active Libretto Manuscript" (span: 7, visible_if: current_verse == "Verse I") {
            headline: "Act I — The River Dee at Dawn"
            blockquote (font: "georgia") {
                "The river flows through Hoole at dawn,\nWhispering words when all is gone."
            }
            image (
                src: "media/space-code-on-paper.jpeg",
                alt: "Manuscript Parchment & Wax Seal",
                radius: 8px
            )
        }
        panel "Active Libretto Manuscript" (span: 7, visible_if: current_verse == "Verse II") {
            headline: "Act II — Winter Solstice"
            blockquote (font: "georgia") {
                "Seasons turn and shadows fade,\nCounterpoint in quiet shade."
            }
            image (
                src: "media/space-code-on-paper.jpeg",
                alt: "Manuscript Parchment & Wax Seal",
                radius: 8px
            )
        }
        portals "Navigation" (span: 12, columns: 3) {
            portal "Return to Saxon Studio" {
                target: "space://saxon.studio/index.space"
                badge: "Composer's Desk"
            }
            portal "SML Tag & Font Reference" {
                target: "space://sml.docs/reference.space"
                badge: "Specification"
            }
        }
    }
}"##;

pub const SML_REFERENCE_SML: &str = r##"space "SML Standard Elements & Font Suite" (version: "0.7.0", author: "SpaceBrowser Spec") {
    @theme {
        mode: dark
        background: #080b11
        surface: rgba(17, 23, 35, 0.90)
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.28)
        font_heading: "helvetica"
        font_body: "system-ui"
        font_mono: "consolas / menlo"
        font_display: "impact"
    }

    @state {
        ref_section: "fonts"
        visitor_name: "Anne Saxon"
        visitor_email: "anne@saxon.studio"
        preferred_font: "georgia"
        studio_gain: "78"
        theme_tint: "#d4af37"
        newsletter_opt: "true"
        edition_tier: "studio"
        notes_draft: "Testing native SML forms and typography!"
        modal_info: "false"
    }

    grid (columns: 12, gap: 16px) {
        panel "W3Schools HTML → SML Complete Specification" (span: 12, align: center) {
            image (
                src: "media/Web_banner_displaying_font_suite_66157c3a.jpg",
                alt: "SML Standard Elements & Font Suite",
                radius: 10px
            )
            nav (gap: 10px) {
                button "🔤 10 Standard Fonts" (set: "ref_section=fonts")
                button "</> Typography & Inline Tags" (set: "ref_section=typography")
                button "📊 Lists, Tables & Media" (set: "ref_section=structures")
                button "🎛 Interactive Forms & Modals" (set: "ref_section=forms")
                link "⬅ Back to Conservatory" (href: "space://saxon.studio/index.space")
            }
        }

        // --- SECTION 1: 10 STANDARD FONTS ---
        panel "1. system-ui — Native OS Interface" (span: 6, visible_if: ref_section == "fonts") {
            h3 "system-ui" (font: "system-ui")
            p (font: "system-ui", size: 15px) {
                "Maps to the native host OS font (SF Pro on Apple, Segoe UI on Windows, Roboto on Android) for seamless app interfaces."
            }
            code { "font: \"system-ui\"" }
        }

        panel "2. arial — Neutral Sans-Serif Workhorse" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Arial Standard Body" (font: "arial")
            p (font: "arial", size: 15px) {
                "The ultimate high-compatibility, neutral sans-serif workhorse for standard body text."
            }
            code { "font: \"arial\"" }
        }

        panel "3. helvetica — Neo-Grotesque Heading Standard" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Helvetica Modern Grid" (font: "helvetica")
            p (font: "helvetica", size: 15px) {
                "The premium, clean neo-grotesque standard for modern layout design and crisp headings."
            }
            code { "font: \"helvetica\"" }
        }

        panel "4. verdana — High-Legibility Screen Sans" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Verdana Crisp Small Text" (font: "verdana")
            p (font: "verdana", size: 14px) {
                "A wide, highly legible sans-serif engineered specifically for reading small text on low-resolution screens."
            }
            code { "font: \"verdana\"" }
        }

        panel "5. georgia — Editorial & Long-Form Serif" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Georgia Literary Review" (font: "georgia")
            p (font: "georgia", size: 15.5px) {
                "A beautiful, highly legible screen-optimized serif for long-form reading, blogs, and articles."
            }
            code { "font: \"georgia\"" }
        }

        panel "6. times — Classic Academic Serif" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Times Academic & Formal" (font: "times")
            p (font: "times", size: 16px) {
                "The traditional, compact serif standard for academic, formal, or editorial text layout."
            }
            code { "font: \"times\"" }
        }

        panel "7. courier — Fixed-Width Data & Typewriter" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Courier Tabular Ledger" (font: "courier")
            p (font: "courier", size: 14px) {
                "The universal fixed-width monospace font for code blocks, plain text data, and tabular layouts."
            }
            code { "font: \"courier\"" }
        }

        panel "8. consolas / menlo — Developer Code Monospace" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Consolas / Menlo IDE" (font: "consolas / menlo")
            p (font: "consolas / menlo", size: 13.5px) {
                "A modernized, highly legible monospace family mapped together to give developers clean, readable code formatting on Windows and Mac respectively."
            }
            code { "font: \"consolas / menlo\"  // or \"menlo\" / \"consolas\"" }
        }

        panel "9. trebuchet — Geometric UI Accents" (span: 6, visible_if: ref_section == "fonts") {
            h3 "Trebuchet Expressive Header" (font: "trebuchet")
            p (font: "trebuchet", size: 15px) {
                "A vibrant sans-serif with distinct geometric personalities, perfect for UI headers and accents."
            }
            code { "font: \"trebuchet\"" }
        }

        panel "10. impact — Condensed Callout Display" (span: 6, visible_if: ref_section == "fonts") {
            h2 "IMPACT CALLOUT BANNER" (font: "impact")
            p (font: "system-ui", size: 14px) {
                "An ultra-bold, condensed display font ideal for high-impact banners, headers, or callouts."
            }
            code { "font: \"impact\"" }
        }

        // --- SECTION 2: TYPOGRAPHY & INLINE TAGS ---
        panel "Headings h1 – h6 & Semantic Text" (span: 6, visible_if: ref_section == "typography") {
            h1 "Heading 1 (h1 — Display)" (font: "impact")
            h2 "Heading 2 (h2 — Helvetica)" (font: "helvetica")
            h3 "Heading 3 (h3 — Trebuchet)" (font: "trebuchet")
            h4 "Heading 4 (h4 — Georgia)" (font: "georgia")
            h5 "Heading 5 (h5 — Verdana)" (font: "verdana")
            h6 "Heading 6 (h6 — Muted Uppercase)"
            divider
            p {
                "Inline SML spans replace legacy HTML tags:"
                strong "Bold (strong)"
                em "Italic (em)"
                u "Underlined (u)"
                del "Deleted (del)"
                mark "Highlighted (mark)"
                code "inline_code()"
                kbd "⌘ + K"
                samp "200 OK"
                abbr "SML" (title: "Space Markup Language — Spatial Web Specification v0.7")
                sup "[1]"
                sub "H2O"
            }
            ruby {
                "空間"
                rt { "kūkan (Space)" }
            }
        }

        panel "Quotations, Preformatted Code & Address" (span: 6, visible_if: ref_section == "typography") {
            blockquote (cite: "https://www.w3schools.com/tags/default.asp") {
                "SML replaces verbose nested angle-brackets with clean structured blocks while preserving every semantic capability of HTML5."
            }
            pre (font: "consolas / menlo") {
                "space \"Hello World\" {\n    h1 \"Clean Typography\" (font: \"helvetica\")\n    p (font: \"georgia\") {\n        \"Zero closing-tag clutter.\"\n    }\n}"
            }
            divider
            address {
                "The Amber Conservatory • Hoole, Chester • space://saxon.studio"
            }
            time (datetime: "2026-10-29") {
                "Published October 29, 2026"
            }
        }

        // --- SECTION 3: LISTS, TABLES, DETAILS & CANVAS ---
        panel "Lists (ul, ol, dl)" (span: 5, visible_if: ref_section == "structures") {
            h3 "Unordered & Ordered Lists"
            ul {
                li { "Native GPU texture caching" }
                li { "FLAC & Ogg dual-sink audio engine" }
                li { "Automatic legacy HTML → SML translation" }
            }
            divider
            ol (start: 1) {
                li { "Parse SML or convert legacy HTML" }
                li { "Resolve @theme & 10 standard fonts" }
                li { "Render responsive 12-column spatial grid" }
            }
            divider
            dl {
                dt "SML"
                dd { "Space Markup Language — declarative spatial document format." }
                dt "Portal"
                dd { "Decentralized peer-to-peer space link." }
            }
        }

        panel "Data Tables, Gauges & Disclosure" (span: 7, visible_if: ref_section == "structures") {
            table {
                caption "Standard SML Font Matrix"
                thead {
                    tr {
                        th "SML Font Name"
                        th "Category"
                        th "Primary Role"
                    }
                }
                tbody {
                    tr {
                        td { "system-ui" }
                        td { "Sans-Serif" }
                        td { "Host OS UI (SF Pro / Segoe UI / Roboto)" }
                    }
                    tr {
                        td { "georgia / times" }
                        td { "Serif" }
                        td { "Editorial & academic reading" }
                    }
                    tr {
                        td { "consolas / menlo / courier" }
                        td { "Monospace" }
                        td { "Source code & tabular ledgers" }
                    }
                    tr {
                        td { "helvetica / arial / verdana / trebuchet" }
                        td { "Sans-Serif" }
                        td { "Clean headings & crisp body copy" }
                    }
                    tr {
                        td { "impact" }
                        td { "Display" }
                        td { "High-impact callouts & banners" }
                    }
                }
            }
            divider
            label "Audio Buffer Health (meter) & Asset Sync (progress)"
            meter (value: 0.88, min: 0.0, max: 1.0, low: 0.25, high: 0.75, optimum: 0.9)
            progress (value: 74, max: 100)
            divider
            details (open: true) {
                summary "Collapsible Accordion (details + summary)"
                p {
                    "Replaces HTML <details> and <summary> with zero JavaScript required."
                }
            }
            canvas "Procedural Vector Canvas" (height: 90) {
                mode: "sine_grid"
            }
        }

        gallery "SML Native GPU Media & Restoration Modes" (span: 12, columns: 3, visible_if: ref_section == "structures") {
            item "HTML → Space Code Animation" {
                src: "media/html-to-space-code-animation.gif"
                caption: "Multi-frame GIF animation showing legacy HTML transforming into Space Code."
            }
            item "Victorian Portrait Restoration" (mode: split_compare) {
                before: "media/Damaged_Victorian_portrait_oil_p…_0705f152.jpg"
                after: "media/Damaged_Victorian_portrait_oil_p…_be8a78cd.jpg"
                caption: "mode: split_compare — Interactive horizontal Before / After restoration slider."
            }
            item "Stereoscopic VR180 Capture" (mode: vr180) {
                src: "media/People_playing_beach_volleyball_29d5eca1_2K.jpg"
                caption: "mode: vr180 — Side-by-Side 3D stereoscopic viewport."
            }
        }

        // --- SECTION 4: INTERACTIVE FORMS & DIALOG ---
        panel "Reactive SML Form Controls" (span: 7, visible_if: ref_section == "forms") {
            form (action: "studio_register") {
                fieldset {
                    legend "Collaborator Profile (Bound to @state)"

                    label "Full Name (text input)"
                    input (type: "text", name: "visitor_name", placeholder: "Enter your name...")

                    label "Studio Email (email input)"
                    input (type: "email", name: "visitor_email", placeholder: "name@domain.space")

                    label "Preferred Editorial Font (select + option)"
                    select (name: "preferred_font") {
                        option "system-ui" (value: "system-ui")
                        option "arial" (value: "arial")
                        option "helvetica" (value: "helvetica")
                        option "verdana" (value: "verdana")
                        option "georgia" (value: "georgia")
                        option "times" (value: "times")
                        option "courier" (value: "courier")
                        option "consolas / menlo" (value: "consolas")
                        option "trebuchet" (value: "trebuchet")
                        option "impact" (value: "impact")
                    }

                    label "Master Monitor Gain (range slider)"
                    input (type: "range", name: "studio_gain", min: 0, max: 100)

                    label "Accent Swatch (color input)"
                    input (type: "color", name: "theme_tint")

                    input (type: "checkbox", name: "newsletter_opt", label: "Subscribe to Webring Releases")

                    label "Session Notes (textarea)"
                    textarea (name: "notes_draft")

                    row (gap: 10px) {
                        button "✔ Submit Form" (type: "submit")
                        button "↺ Reset Defaults" (type: "reset")
                        button "🗔 Open Modal Dialog" (set: "modal_info=true")
                    }
                }
            }
        }

        panel "Live @state Output Inspector" (span: 5, visible_if: ref_section == "forms") {
            h3 "Reactive State Binding"
            p {
                "Every SML form control binds directly to @state:"
            }
            output (name: "visitor_name", label: "Collaborator")
            output (name: "visitor_email", label: "Address")
            output (name: "preferred_font", label: "Selected Font")
            output (name: "studio_gain", label: "Monitor Gain %")
            output (name: "theme_tint", label: "Picked Color")
            divider
            p (font: "@state.preferred_font", size: 16px) {
                "Live Font Preview: The quick brown fox jumps over the lazy dog — 0123456789."
            }
            dialog "SML Native Modal Dialog" (open_if: "modal_info == true") {
                p {
                    "This floating window is rendered from a declarative SML `dialog` block!"
                }
                button "Close Dialog" (set: "modal_info=false")
            }
        }
    }
}"##;

pub const PORTAL_PROG_RING_SML: &str = r##"space "Prog Opera Guild Hub" (version: "0.9.0", author: "Theatrical Guild", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {
    @theme {
        mode: dark
        background: #0d0a12
        surface: rgba(28, 20, 38, 0.88)
        accent: #f59e0b
        border: rgba(245, 158, 11, 0.30)
        font_heading: "impact"
        font_body: "georgia"
    }
    navbar "PROG OPERA GUILD // WEBRING HUB" (href: "#top") {
        nav_link "Guild Hub" (href: "#top")
        nav_link "Stage Plates" (href: "#plates")
        nav_link "Conservatory" (href: "space://conservatory.space")
        nav_link "Anne's Study" (href: "space://anne.local/index.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }
    grid (columns: 12, gap: 16px) {
        panel "Guild Directory" (span: 12, align: center) {
            banner "" (
                src: "media/Banner_for_Theatrical_Prog_Opera_4acafc79.jpg",
                images: "media/Banner_for_Theatrical_Prog_Opera_4acafc79.jpg, media/comet-2-suns.jpeg, media/large-red-star.jpeg, media/nebula.jpeg",
                interval: 3.5s,
                height: 240px,
                radius: 12px,
                dim: 0.15,
                full_resolution: true
            ) {}
            h1 "THEATRICAL PROG OPERA WEBRING" (font: "impact")
            p (font: "georgia", size: 15px) {
                "Connecting independent concept-album composers, librettists, and stage designers across decentralized spaces."
            }
            link "⬅ Return to The Amber Conservatory" (href: "space://saxon.studio/index.space")
        }
        gallery "Act I & II Stage Plates & Cosmic Backdrops" (span: 12, columns: 3, id: "plates") {
            item "Queen of the Night — Binary Suns" {
                src: "media/comet-2-suns.jpeg"
                caption: "Act I Overture: Comet perihelion across binary suns."
            }
            item "Temple of Sarastro — Red Supergiant" {
                src: "media/large-red-star.jpeg"
                caption: "Act II Finale: Solar citadel star cluster."
            }
            item "Celestial Flute — Emission Nebula" {
                src: "media/nebula.jpeg"
                caption: "Orchestral interlude backdrop rendered natively on the GPU."
            }
        }
    }
}"##;

pub const PORTAL_DSP_RUST_SML: &str = r#"space "Rust Audio DSP Lab" (version: "0.7.0", author: "Audio Crate Collective") {
    @theme {
        mode: dark
        background: #070d0e
        surface: rgba(14, 28, 32, 0.88)
        accent: #14b8a6
        border: rgba(20, 184, 166, 0.30)
        font_heading: "trebuchet"
        font_body: "verdana"
        font_mono: "consolas / menlo"
    }
    grid (columns: 12, gap: 16px) {
        panel "Zero-Allocation Synthesis" (span: 12) {
            image (
                src: "media/Banner_for_Rust_Audio_DSP_c2e0d0f4.jpg",
                alt: "Rust Audio DSP Lab Banner",
                radius: 12px
            )
            h2 "Real-Time Rust Audio Pipeline" (font: "trebuchet")
            p (font: "verdana") {
                "Lock-free ring buffers, SIMD biquad filters, and FLAC streaming in SpaceBrowser."
            }
            pre (font: "consolas / menlo") {
                "pub fn process_block(samples: &mut [f32], gain: f32) {\n    for s in samples.iter_mut() { *s = (*s * gain).tanh(); }\n}"
            }
            canvas "Live Harmonic Oscilloscope" (height: 100) {
                mode: "sine_grid"
            }
            link "⬅ Return to The Amber Conservatory" (href: "space://saxon.studio/index.space")
        }
    }
}"#;

pub const PORTAL_HALIDE_GALLERY_SML: &str = r#"space "Silver Halide Glass Plate Archive" (version: "0.9.0", author: "Clara Vance") {
    @theme {
        mode: dark
        background: #0c0e12
        surface: rgba(20, 24, 32, 0.90)
        accent: #e2e8f0
        border: rgba(226, 232, 240, 0.28)
        font_heading: "georgia"
        font_body: "system-ui"
    }
    grid (columns: 12, gap: 16px) {
        panel "Wet-Collodion & Victorian Oil Restoration Studio" (span: 12, align: center) {
            headline: "Interactive Split-Compare Archival Plates"
            status: "Drag the split-slider across the Victorian portrait to inspect canvas & crackle restoration"
            link "⬅ Back to SpacePages Directory" (href: "space://spacelist.space")
        }
        gallery "Archival Restorations & Coastal Plates" (span: 12, columns: 2) {
            item "1885 Victorian Oil Portrait Restoration" (mode: split_compare) {
                before: "media/Damaged_Victorian_portrait_oil_p…_0705f152.jpg"
                after: "media/Damaged_Victorian_portrait_oil_p…_be8a78cd.jpg"
                caption: "Drag left and right to compare the damaged Victorian canvas with the restored oil portrait."
            }
            item "High-Resolution Mediterranean Coastal Plate" {
                src: "media/high-res-coastal-study.jpeg"
                caption: "Full-resolution coastal study plate rendered directly in GPU texture memory."
            }
        }
    }
}"#;

pub const PORTAL_VR180_PAVILION_SML: &str = r#"space "Solstice Stereoscopic VR180 Pavilion" (version: "0.9.0", author: "Alistair Reid") {
    @theme {
        mode: dark
        background: #070b14
        surface: rgba(15, 23, 42, 0.90)
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.30)
        font_heading: "helvetica"
        font_body: "system-ui"
    }
    grid (columns: 12, gap: 16px) {
        panel "Stereoscopic Side-by-Side (SBS) 3D Exhibition" (span: 12, align: center) {
            headline: "Immersive VR180 Photography & Deep-Space Plates"
            status: "Native mode: vr180 Stereoscopic Rendering in SpaceBrowser"
            link "⬅ Back to SpacePages Directory" (href: "space://spacelist.space")
        }
        gallery "Stereoscopic VR180 & Planetary Plates" (span: 12, columns: 3) {
            item "Beach Volleyball Stereoscopic SBS 3D" (mode: vr180) {
                src: "media/People_playing_beach_volleyball_29d5eca1_2K.jpg"
                caption: "True Side-by-Side (SBS) 2K stereoscopic capture."
            }
            item "Ringed Cryo-World Horizon" {
                src: "media/frozen-world.jpeg"
                caption: "Deep-space planetary ring panorama."
            }
            item "Galactic Core Deep Field" {
                src: "media/galaxy_6.jpg"
                caption: "High-dynamic-range spiral galaxy plate."
            }
        }
    }
}"#;

pub const PORTAL_CHESTER_CHORAL_SML: &str = r#"space "Chester Early Music & Choral Consort" (version: "0.9.0", author: "St. Werburgh Ensemble") {
    @theme {
        mode: dark
        background: #110d0a
        surface: rgba(28, 22, 18, 0.90)
        accent: #f59e0b
        border: rgba(245, 158, 11, 0.28)
        font_heading: "georgia"
        font_body: "georgia"
    }
    grid (columns: 12, gap: 16px) {
        panel "Four-Part Vocal Polyphony & Baroque Woodwinds" (span: 12, align: center) {
            image (
                src: "media/Banner_for_Theatrical_Prog_Opera_4acafc79.jpg",
                alt: "Theatrical & Choral Stage Banner",
                radius: 10px
            )
            headline: "Uncompressed 24-Bit Studio Stems & Seasonal Libretti"
            link "⬅ Back to SpacePages Directory" (href: "space://spacelist.space")
        }
        deck "Cathedral Chamber Recital Stems" (span: 7) {
            visualizer: waveform_glow
            track "01. Winter Solstice (Choral Master)" (duration: "06:15", bpm: 84) {
                src: "audio/winter_solstice.flac"
                notes: "4-part vocal polyphony & ambient acoustic space"
            }
            track "02. Autumn's Approach" (duration: "04:32", bpm: 108) {
                src: "audio/autumns_approach.flac"
                notes: "Baroque woodwinds, fretless bass & vocal harmonies"
            }
        }
        panel "Choral Score & Lyric Study" (span: 5) {
            image (
                src: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg",
                alt: "Lyricist & Score Preparation",
                radius: 8px
            )
            p {
                " recorded live in Chester with lossless FLAC streaming."
            }
        }
    }
}"#;

pub const PORTAL_FOLIO_PRESS_SML: &str = r#"space "Northern Folio & Broadside Press" (version: "0.9.0", author: "Eleanor & Thomas Marsh") {
    @theme {
        mode: dark
        background: #12100e
        surface: rgba(28, 25, 23, 0.92)
        accent: #d97706
        border: rgba(217, 119, 6, 0.30)
        font_heading: "georgia"
        font_body: "georgia"
        font_mono: "courier"
    }
    grid (columns: 12, gap: 16px) {
        panel "Quarterly Spatial Journal of Serialized Fiction & Typography" (span: 12, align: center) {
            headline: "Issue No. 04 — Distraction-Free Reading on the Spatial Web"
            link "⬅ Back to SpacePages Directory" (href: "space://spacelist.space")
        }
        panel "Broadside Manuscript Plate" (span: 7) {
            image (
                src: "media/space-code-on-paper.jpeg",
                alt: "Cosmic Navigation Protocols on Parchment",
                radius: 10px
            )
            p {
                "Every folio issue is typeset in canonical Georgia and Courier fonts with zero tracking scripts."
            }
        }
        panel "The Editorial Drafting Table" (span: 5) {
            image (
                src: "media/Spatial_design_drawing_equipment_b06568f0.jpg",
                alt: "The Beauty of Spatial Design",
                radius: 10px
            )
            p {
                "Hand-crafted 12-column grids inspired by classical print broadsides."
            }
        }
    }
}"#;

pub const SAMPLE_LEGACY_HTML: &str = r#"<!DOCTYPE html>
<html>
<head>
    <title>Legacy HTML Page Converted to SML</title>
    <meta name="author" content="W3Schools HTML Reference Demo">
</head>
<body style="font-family: Georgia, serif;">
    <header>
        <h1 style="font-family: Impact;">BREAKING: OLD HTML &amp; PICTURES CONVERTED TO SML</h1>
        <p>Paste any legacy HTML here and click <strong>Convert HTML &rarr; SML &amp; Render</strong>!</p>
    </header>
    <figure>
        <img src="media/high-res-coastal-study.jpeg" alt="Coastal Study fetched via HTML img tag" width="640">
        <figcaption>HTML &lt;img&gt; &amp; &lt;figure&gt; automatically translated into native SML GPU textures.</figcaption>
    </figure>
    <hr>
    <section>
        <h2 style="font-family: Helvetica;">Typography &amp; Semantic Tags</h2>
        <p>Supports <b>bold</b>, <i>italic</i>, <u>underline</u>, <mark>highlight</mark>, <code>code()</code>, <kbd>Ctrl+Enter</kbd>, and <abbr title="Space Markup Language">SML</abbr>.</p>
        <blockquote cite="https://www.w3schools.com/tags/default.asp">
            All standard HTML elements and pictures map cleanly into structured Space Markup blocks.
        </blockquote>
        <table>
            <caption>Converted HTML Table</caption>
            <thead>
                <tr><th>Old HTML Tag</th><th>New SML Element</th><th>Font</th></tr>
            </thead>
            <tbody>
                <tr><td>&lt;img src&gt;</td><td>image (src: ...)</td><td>GPU Texture</td></tr>
                <tr><td>&lt;a href&gt;</td><td>link (href: ...)</td><td>system-ui</td></tr>
                <tr><td>&lt;pre&gt;&lt;code&gt;</td><td>pre / code</td><td>consolas / menlo</td></tr>
            </tbody>
        </table>
    </section>
</body>
</html>"#;
