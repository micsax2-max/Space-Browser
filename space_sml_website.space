// ============================================================================
// SPACE-SML.COM — Official Portal in Native Space Markup Language (SML v0.9)
// Open directly in SpaceBrowser or SpaceIDE (cargo run --bin space_ide)
// ============================================================================

space "Space-SML.com — The Declarative Spatial Web Ecosystem" (version: "0.9.0", author: "Michael & Anne Saxon") {

    @theme {
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.88)
        accent: #d4af37
        border: rgba(212, 175, 55, 0.28)
        text_primary: #f0f4f8
        text_muted: #94a3b8
        font_heading: "helvetica"
        font_body: "system-ui"
        font_mono: "consolas / menlo"
        font_display: "impact"
        heading_size: 24px
        subheading_size: 16px
        font_size: 14px
    }

    @state {
        section_filter: "all"
        listener_name: "Michael & Anne"
        favorite_mix: "space_mint_iso"
        custom_notes: "mode: dark; accent: #d4af37; font_heading: helvetica;"
        credits_open: "false"
    }

    @ambient {
        src: "audio/choral_drone_110hz.flac"
        volume: 0.14
    }

    // Top Site Navigation Bar (Links directly to standalone reference.space)
    navbar "SPACE-SML.COM // V0.9 ECOSYSTEM" (href: "#section_filter=all") {
        nav_link "All Sections" (href: "#section_filter=all")
        nav_link "SpaceBrowser" (href: "#section_filter=browser")
        nav_link "SpaceIDE Studio" (href: "#section_filter=ide")
        nav_link "Linux Space-Mint OS" (href: "#section_filter=spacemint")
        nav_link "Grammar & Fonts" (href: "#section_filter=spec")
        nav_link "Downloads" (href: "#section_filter=downloads")
        nav_link "SML Cheat Sheet ➔" (href: "reference.space")
    }

    grid (columns: 12, gap: 16px) {

        // ====================================================================
        // ROW 1: HERO BANNER (12 Columns)
        // ====================================================================
        panel "Declarative Spatial Web Specification v0.9 — October 2026" (span: 12, align: center, wrap: true) {
            image (
                src: "media/Space.jpeg",
                alt: "Space-SML.com — The Declarative Spatial Web Ecosystem",
                radius: 10px
            )

            h1 "SPACE MARKUP LANGUAGE (SML) & THE SPATIAL WEB" (font: "impact", size: 32px, color: #d4af37)
            headline: "Zero Closing-Tag Clutter. Deterministic 12-Column Grids. Studio-Grade Audio. Built in Rust."
            status: "SpaceBrowser v0.9  •  SpaceIDE Fault-Tolerant Studio  •  Linux Space-Mint Workstation OS"

            p (font: "georgia", size: 15.5px) {
                "Welcome to Space-SML.com — the official portal for Space Markup Language (.space / .sml), the native Rust SpaceBrowser, the fault-tolerant SpaceIDE visual & code studio, and the upcoming Linux Space-Mint Distribution featuring the frosted-glass floating dock and tabbed Studio Browser file manager."
            }

            row (gap: 10px, align: center) {
                link "Open SML v0.9 Cheat Sheet" (href: "reference.space", variant: "button", background: #d4af37, color: #090b10)
                button "Show Full Ecosystem" (set: "section_filter=all")
                button "Focus: SpaceBrowser" (set: "section_filter=browser")
                button "Focus: SpaceIDE" (set: "section_filter=ide")
                button "Focus: Space-Mint Linux" (set: "section_filter=spacemint")
                button "Focus: Spec & Fonts" (set: "section_filter=spec")
                button "About & Credits" (set: "credits_open=true")
            }
        }

        // ====================================================================
        // ROW 2: THE 4 PILLARS OF THE SPACE ECOSYSTEM (3 + 3 + 3 + 3 = 12)
        // ====================================================================
        panel "Pillar 01 // Language" (span: 3, wrap: true, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Space Markup (SML)"
            status: "Declarative .space & .sml Pages"
            p {
                "Replaces verbose HTML angle brackets, fragile CSS floats, and bloated JavaScript bundles with clean curly-brace blocks."
            }
            ul {
                li { "Deterministic 12-column spatial layout" }
                li { "Reactive @state without DOM scripts" }
                li { "Built-in @theme & @ambient audio" }
                li { "10 canonical cross-platform fonts" }
            }
        }

        panel "Pillar 02 // Client" (span: 3, wrap: true, visible_if: "section_filter == all || section_filter == browser") {
            headline: "SpaceBrowser v0.9"
            status: "Pure Native Rust & GPU Spatial Navigator"
            p {
                "Hardware-accelerated desktop browser engineered with eframe/egui and dual-sink rodio lossless audio, built purely for deterministic .space & .sml pages."
            }
            ul {
                li { "Streams lossless FLAC, WAV, Ogg & MP3" }
                li { "GPU texture cache & split-slider plates" }
                li { "Stereoscopic Side-by-Side VR180 viewports" }
                li { "One-click handoff to SpaceIDE Studio" }
            }
        }

        panel "Pillar 03 // Authoring" (span: 3, wrap: true, visible_if: "section_filter == all || section_filter == ide") {
            headline: "SpaceIDE & Code Editor"
            status: "Fault-Tolerant Visual Studio + HTML Recoder"
            p {
                "A high-speed Rust studio combining a Rope text buffer, Tree-sitter virtual bracket recovery, Dreamweaver-style authoring, and simple HTML-to-SML recoding."
            }
            ul {
                li { "Handles missing curly brackets gracefully" }
                li { "Live 2-way visual canvas & code sync" }
                li { "Built-in Simple HTML → .space Recoder" }
                li { "Sub-millisecond background syntax worker" }
            }
        }

        panel "Pillar 04 // Operating System" (span: 3, wrap: true, visible_if: "section_filter == all || section_filter == spacemint") {
            headline: "Linux Space-Mint Distro"
            status: "Minimalist Creative Workstation OS"
            p {
                "A custom Debian/Mint-based Linux distribution booting directly into a distraction-free dark studio environment with Space built in."
            }
            ul {
                li { "Floating frosted-glass application dock" }
                li { "Studio Browser tabbed file manager" }
                li { "Native .space file previews & indexing" }
                li { "Low-latency PipeWire/ALSA audio kernel" }
            }
        }

        // ====================================================================
        // ROW 3: WHY SML? GRAMMAR ANATOMY & HELLO.SPACE (6 + 6 = 12)
        // ====================================================================
        panel "The Legacy Web Problem" (id: "spec", span: 6, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Why Replace HTML, CSS & JS Boilerplate?"
            status: "Universal 4-Part Node Anatomy"
            p {
                "Traditional web pages require dozens of nested <div> wrappers, fragile CSS flex/grid resets, external build pipelines, and megabytes of JavaScript just to switch tabs, play lossless studio audio, or compare restored photographs."
            }
            gif "HTML Transforming into Space Code" (
                src: "media/html-to-space-code-animation.gif",
                height: 160px,
                align: "center"
            )
            blockquote (cite: "SML Specification v0.9, Section 2", font: "georgia") {
                "Every element in SML follows one universal anatomy: Tag Name, Optional Title String, Optional Parenthesis Attributes, and a Curly-Brace Body Block."
            }
            dl {
                dt { "1. Tag Name" }
                dd { "Identifies the element or directive: panel, grid, deck, gallery, @theme." }
                dt { "2. Title" }
                dd { "Primary heading, button label, or track title right after the tag." }
                dt { "3. Attributes" }
                dd { "Inline configuration in parentheses: (span: 8, align: left, wrap: true)." }
                dt { "4. Body Block" }
                dd { "Holds key: value properties, quoted paragraphs, and nested child nodes inside { ... }." }
            }
        }

        panel "Hello Space // Clean Declarative Syntax" (span: 6, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Your First hello.space Document"
            status: "Save as UTF-8 .space or .sml and open directly in SpaceBrowser or SpaceIDE"
            image (
                src: "media/space-code-on-paper.jpeg",
                alt: "Declarative Cosmic Navigation Protocols on Parchment",
                radius: 8px
            )
            pre (font: "consolas / menlo") {
"// Minimal Complete Space Document
space \"The River Studio\" (version: \"0.9.0\", author: \"Anne & Michael\") {
    @theme {
        mode: dark
        background: #090b10
        surface: rgba(18, 22, 32, 0.88)
        accent: #d4af37
        font_heading: \"helvetica\"
        font_body: \"georgia\"
    }

    grid (columns: 12, gap: 16px) {
        panel \"Welcome to Space\" (span: 8, align: left, wrap: true) {
            headline: \"Declarative Spatial Publishing\"
            status: \"Live in SpaceBrowser v0.9\"
            p {
                \"Welcome to a cleaner web. No closing tags, no CSS resets.\"
            }
            row (gap: 12px) {
                link \"Explore SML Cheat Sheet\" (href: \"reference.space\", variant: \"button\")
                link \"Visit Act II\" (href: \"act2.space\")
            }
        }
        panel \"Quick Notes\" (span: 4) {
            ul {
                li { \"12-column responsive layout\" }
                li { \"10 cross-platform fonts\" }
                li { \"FLAC & Ogg audio engine\" }
            }
        }
    }
}"
            }
        }

        // ====================================================================
        // ROW 4: SPACEBROWSER v0.9 DEEP DIVE + LIVE AUDIO & TELEMETRY (8 + 4 = 12)
        // ====================================================================
        panel "Native Rust Client // SpaceBrowser v0.9" (id: "browser", span: 8, visible_if: "section_filter == all || section_filter == browser") {
            headline: "SpaceBrowser: Built for Studio Audio, Visual Exhibitions & The Spatial Web"
            status: "60+ FPS Pure Native .space & .sml GPU Rendering"
            p {
                "SpaceBrowser is a standalone native desktop client written in Rust. It renders .space and .sml documents at 60+ FPS with zero DOM overhead and crisp 12-column precision, while handing legacy HTML documents cleanly to SpaceIDE for recoding or to your default web browser."
            }

            ul {
                li { "Dual-Sink Lossless Audio Engine (rodio): Streams 24-bit/96kHz .flac, .wav, .ogg, and .mp3 tracks with simultaneous @ambient soundscape loops." }
                li { "Interactive GPU Media Galleries: Supports standard high-res plates, Before/After Restoration Sliders (mode: split_compare), and Stereoscopic 3D VR180 viewports (mode: vr180)." }
                li { "Direct Remote Rendering: Automatically probes and renders remote .space/.sml URLs on screen without forcing file downloads." }
                li { "Built-In Live Studio Inspector: Click '</> Studio' or '⊞ IDE' in the top toolbar to edit SML side-by-side with the live canvas." }
            }

            row (gap: 12px) {
                link "Open Interactive SML Cheat Sheet" (href: "reference.space", variant: "button", background: #d4af37, color: #090b10)
                link "Visit Anne's Lyric Study" (href: "space://anne.local/index.space")
            }
        }

        deck "SpaceBrowser Audio Engine Demo" (span: 4, visible_if: "section_filter == all || section_filter == browser") {
            visualizer: waveform_glow
            track "01. Autumn's Approach" (duration: "04:32", bpm: 108) {
                src: "audio/autumns_approach.flac"
                notes: "24-bit FLAC • Fretless bass, woodwinds & 4-part harmonies"
            }
            track "02. Winter Solstice (Choral)" (duration: "06:15", bpm: 84) {
                src: "audio/winter_solstice.flac"
                notes: "24-bit FLAC • Ambient rainfall & cathedral chamber choir"
            }
            track "03. Lanterns on the Dee" (duration: "05:20", bpm: 112) {
                src: "audio/02_lanterns.flac"
                notes: "12-string acoustic guitar, oboe & analog synth brass"
            }
        }

        // ====================================================================
        // ROW 5: INTERACTIVE GALLERY SHOWCASE (12 Columns, 3 Plates)
        // ====================================================================
        gallery "SpaceBrowser GPU Media Modes (Standard, Split-Compare & VR180)" (span: 12, columns: 3, visible_if: "section_filter == all || section_filter == browser") {
            item "High-Res Coastal Study" {
                src: "media/high-res-coastal-study.jpeg"
                caption: "Standard GPU Plate: High-resolution photography cached in GPU texture memory."
            }
            item "Victorian Portrait Restoration" (mode: split_compare) {
                before: "media/Damaged_Victorian_portrait_oil_p…_0705f152.jpg"
                after: "media/Damaged_Victorian_portrait_oil_p…_be8a78cd.jpg"
                caption: "mode: split_compare — Interactive horizontal Before / After restoration slider."
            }
            item "Stereoscopic Stage Capture" (mode: vr180) {
                src: "media/People_playing_beach_volleyball_29d5eca1_2K.jpg"
                caption: "mode: vr180 — Equirectangular Side-by-Side 3D stereoscopic viewport."
            }
        }

        // ====================================================================
        // ROW 6: SPACEIDE & FAULT-TOLERANT CODE STUDIO (5 + 7 = 12)
        // ====================================================================
        panel "Visual + Code Studio // SpaceIDE" (id: "ide", span: 5, visible_if: "section_filter == all || section_filter == ide") {
            headline: "Dreamweaver-Style Visual Canvas + Simple HTML Recoder"
            status: "Rope Buffer (ropey) + Tree-Sitter Recovery + HTML → SML Recoder"
            p {
                "SpaceIDE can be launched from your desktop icon or directly from SpaceBrowser's toolbar. It combines visual drag-and-stretch layout design, a fault-tolerant code editor, and a dedicated '⇄ Recode HTML' translator for turning simple HTML snippets or pages into clean SML."
            }
            ul {
                li { "Simple HTML → .space Recoder: Paste HTML snippets or open .html files in SpaceIDE to translate headings, grids, cards, forms, and images into editable SML." }
                li { "Missing Bracket Virtual Recovery: If you omit a closing '}' or quote '\"' mid-sentence, Space inserts a virtual token so downstream syntax colors and the live preview never freeze." }
                li { "Rope Text Buffer: Constant-time keystroke insertions and full Cmd+Z / Cmd+Shift+Z snapshot stacks." }
                li { "Sub-Millisecond Diagnostics: Background worker checks syntax in ~150 µs." }
            }
            canvas "Live Harmonic Oscilloscope & Worker Pulse" (height: 72px) {
                mode: "sine_grid"
            }
        }

        panel "SpaceIDE Visual Toolbar & AST Mutations" (span: 7, visible_if: "section_filter == all || section_filter == ide") {
            headline: "How Visual Canvas Actions Rewrite Clean SML in Real Time"
            status: "Every visual manipulation on the preview canvas updates your .space code cleanly"
            table {
                caption "SpaceIDE Visual Authoring Controls & Generated SML Code"
                thead {
                    tr {
                        th { "Visual Action / Icon" }
                        th { "How to Perform It in SpaceIDE" }
                        th { "Generated SML Code Mutation" }
                    }
                }
                tbody {
                    tr {
                        td { "Select & Inspect" }
                        td { "Click any box or double-click for Inspector" }
                        td { "Exposes title, span, align, font & colors" }
                    }
                    tr {
                        td { "Reorder Cards" }
                        td { "Click and drag any card across a sibling" }
                        td { "Swaps node order cleanly inside parent grid" }
                    }
                    tr {
                        td { "Stretch Columns" }
                        td { "Drag right-edge resize handle horizontally" }
                        td { "Snaps span: 1 through span: 12 on 12-col grid" }
                    }
                    tr {
                        td { "Stretch Height" }
                        td { "Drag bottom-edge resize handle vertically" }
                        td { "Updates height: <px> on the selected box" }
                    }
                    tr {
                        td { "Align & Word-Wrap" }
                        td { "Click Left, Center, Right, or Wrap icons" }
                        td { "Injects align: left|center|right & wrap: true|false" }
                    }
                    tr {
                        td { "Add Picture [Pic]" }
                        td { "Click Add Pic icon and choose an image file" }
                        td { "Loads GPU texture & appends item/image block" }
                    }
                    tr {
                        td { "Lookup & Autofill" }
                        td { "Type any SML tag, CSS prop, or HTML/PHP cmd" }
                        td { "Opens Trie popup; Tab auto-completes block & {}" }
                    }
                }
            }
        }

        // ====================================================================
        // ROW 7: LINUX SPACE-MINT DISTRO SHOWCASE (12-Col Header + 4 + 4 + 4)
        // ====================================================================
        panel "Operating System Roadmap // Linux Space-Mint Distribution" (id: "spacemint", span: 12, align: center, visible_if: "section_filter == all || section_filter == spacemint") {
            headline: "Linux Space-Mint: The Creative Desktop OS with SpaceBrowser, SpaceIDE, Dock & Studio Browser Built In"
            status: "Debian / Linux Mint Base  •  Low-Latency PipeWire Audio  •  Native .space Desktop Integration"
            p (font: "georgia", size: 15.5px) {
                "Space-Mint is our lightweight Linux distribution engineered specifically for composers, digital artists, writers, and spatial web developers. It strips away desktop bloat in favor of a unified dark-mode studio environment where .space is a first-class citizen of the operating system."
            }
        }

        panel "Desktop Shell // Floating Glass Dock" (span: 4, visible_if: "section_filter == all || section_filter == spacemint") {
            headline: "Frosted-Glass Floating Dock"
            status: "rgba(18, 22, 32, 0.85) + Amber Gold Indicators"
            p {
                "A minimalist, distraction-free floating dock centered at the bottom of the display with hardware-accelerated blur and instant launch icons."
            }
            ul {
                li { "Pinned launchers for SpaceBrowser, SpaceIDE & Studio Browser" }
                li { "Integrated system-wide @ambient and master audio transport controls right in the dock" }
                li { "Smart auto-hide when maximizing 12-column studio workspaces" }
            }
        }

        panel "File Management // Studio Browser" (span: 4, visible_if: "section_filter == all || section_filter == spacemint") {
            headline: "Studio Browser (Tabbed File Manager)"
            status: "Fast Native Rust File Explorer for Creative Projects"
            p {
                "Replaces cluttered legacy file managers with a multi-tabbed workspace browser built around art/, audio/, and .space project directories."
            }
            ul {
                li { "Multi-tab navigation with central instant-search bar" }
                li { "Live side-by-side preview for .space pages, FLAC waveforms & high-res plates" }
                li { "One-click 'New .space Document' and 'Open Folder in SpaceIDE' context menu" }
            }
        }

        panel "Workstation // Audio & Curated Catalog" (span: 4, visible_if: "section_filter == all || section_filter == spacemint") {
            headline: "Pre-Configured Audio & Dev Stack"
            status: "Zero Telemetry • Ready for Studio Production"
            p {
                "Tuned out of the box for lossless audio engineering, visual restoration, and native Rust compilation."
            }
            ul {
                li { "Low-latency PipeWire routing ready for DAW stems, MuseScore & 24-bit FLAC" }
                li { "All 10 canonical SML fonts pre-installed and metric-matched system-wide" }
                li { "Curated Catalog App Store for one-click creative & open-source tools" }
            }
        }

        // ====================================================================
        // ROW 8: @THEME DIRECTIVES & THE 10 CANONICAL SML FONTS (5 + 7 = 12)
        // ====================================================================
        panel "Global Directives // @theme, @state, @ambient" (span: 5, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Controlling Palette, Typography & Reactive State"
            status: "Supports dark & light mode presets out of the box"
            pre (font: "consolas / menlo") {
"@theme {
    mode: dark                  // dark or light
    background: #090b10
    surface: rgba(18, 22, 32, 0.85)
    accent: #d4af37
    border: rgba(212, 175, 55, 0.28)
    text_primary: #f0f4f8
    text_muted: #94a3b8
    font_heading: \"helvetica\"
    font_body: \"system-ui\"
    font_mono: \"consolas\"
    font_display: \"impact\"
    heading_size: 24px
    subheading_size: 16px
    font_size: 14px
}"
            }
            details (open: true) {
                summary "Light Mode Preset & Telemetry Gauges"
                p {
                    "Setting mode: light inside @theme automatically switches default surfaces to crisp daylight tones (#f0f2f5 background, #ffffff cards, charcoal ink)."
                }
            }
            label "Audio Engine Headroom Telemetry"
            meter (value: 0.84, min: 0.0, max: 1.0, low: 0.25, high: 0.88, optimum: 0.75)
            label "GPU Texture Cache Efficiency"
            progress (value: 94, max: 100)
        }

        panel "Cross-Platform Typography Engine" (span: 7, visible_if: "section_filter == all || section_filter == spec") {
            headline: "The 10 Canonical SML Fonts"
            status: "Deterministic rendering across macOS (.ttc unpacked), Linux Space-Mint & Windows"
            image (
                src: "media/Web_banner_displaying_font_suite_66157c3a.jpg",
                alt: "SML Standard Elements & Font Suite Banner",
                radius: 8px
            )
            table {
                caption "10 Standard SML Font Names, Aliases & Primary Studio Roles"
                thead {
                    tr {
                        th { "#" }
                        th { "SML Font Name" }
                        th { "Category" }
                        th { "Accepted Aliases" }
                        th { "Primary Studio Role" }
                    }
                }
                tbody {
                    tr {
                        td { "1" }
                        td { "system-ui" }
                        td { "Sans-Serif" }
                        td { "sans-serif, sf-pro, roboto" }
                        td { "Clean UI controls, buttons & body" }
                    }
                    tr {
                        td { "2" }
                        td { "arial" }
                        td { "Sans-Serif" }
                        td { "arial-mt" }
                        td { "Neutral high-compatibility body copy" }
                    }
                    tr {
                        td { "3" }
                        td { "helvetica" }
                        td { "Sans-Serif" }
                        td { "helvetica-neue" }
                        td { "Crisp neo-grotesque headings & titles" }
                    }
                    tr {
                        td { "4" }
                        td { "verdana" }
                        td { "Sans-Serif" }
                        td { "verdana" }
                        td { "Wide letterforms for small UI labels" }
                    }
                    tr {
                        td { "5" }
                        td { "georgia" }
                        td { "Serif" }
                        td { "serif, ui-serif" }
                        td { "Warm editorial serif for lyrics & essays" }
                    }
                    tr {
                        td { "6" }
                        td { "times" }
                        td { "Serif" }
                        td { "times new roman" }
                        td { "Formal academic & classical book layout" }
                    }
                    tr {
                        td { "7" }
                        td { "courier" }
                        td { "Monospace" }
                        td { "courier new" }
                        td { "Typewriter manuscripts & scripts" }
                    }
                    tr {
                        td { "8" }
                        td { "consolas" }
                        td { "Monospace" }
                        td { "consolas / menlo, mono" }
                        td { "Source code blocks & DSP telemetry" }
                    }
                    tr {
                        td { "9" }
                        td { "trebuchet" }
                        td { "Sans-Serif" }
                        td { "trebuchet ms" }
                        td { "Expressive humanist subheadings" }
                    }
                    tr {
                        td { "10" }
                        td { "impact" }
                        td { "Display" }
                        td { "display" }
                        td { "Condensed high-impact act banners" }
                    }
                }
            }
        }

        // ====================================================================
        // ROW 9: TWO-WAY REACTIVE @STATE SANDBOX (7 + 5 = 12)
        // ====================================================================
        panel "Interactive Space Configuration Sandbox" (span: 7, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Test Live Two-Way @state Form Binding"
            status: "Every input below mutates @state in real time without JavaScript"
            form {
                fieldset {
                    legend "Configure Your Space Workstation Preference"
                    label "Space Author / Studio Name"
                    input (type: "text", name: "listener_name", placeholder: "e.g. Saxon Studio")

                    label "Preferred Space Ecosystem Build"
                    select (name: "favorite_mix") {
                        option "Linux Space-Mint OS Full ISO (with Dock & Studio Browser)" (value: "space_mint_iso")
                        option "macOS Universal Bundle (SpaceBrowser + SpaceIDE)" (value: "space_suite_macos")
                        option "Rust Cargo Source Workspace (v0.9.0)" (value: "space_source_rust")
                    }

                    label "Custom @theme or Architecture Notes"
                    textarea (name: "custom_notes")

                    row (gap: 10px) {
                        button "Open Credits Modal" (set: "credits_open=true")
                        button "Reset Form" (type: "reset")
                    }
                }
            }
        }

        panel "Live @state Inspector & Visitor Register" (span: 5, visible_if: "section_filter == all || section_filter == spec") {
            headline: "Bound @state Values (Live Output)"
            status: "Updates on every keystroke or dropdown selection"
            output (name: "listener_name", label: "Active Author / Studio")
            output (name: "favorite_mix", label: "Selected Ecosystem Build")
            output (name: "custom_notes", label: "Custom Theme Notes")
            output (name: "section_filter", label: "Current Section Filter")
            divider
            guestbook "Space-SML Visitor Register" (span: 12) {
                moderation: owner_approval
            }
        }

        // ====================================================================
        // ROW 10: EXPLICIT FILE DOWNLOAD CARDS (4 + 4 + 4 = 12)
        // ====================================================================
        panel "Direct Binary Package // macOS & Linux" (id: "downloads", span: 4, visible_if: "section_filter == all || section_filter == downloads || section_filter == browser || section_filter == ide") {
            headline: "SpaceBrowser & SpaceIDE v0.9"
            status: "Includes SpaceIDE HTML Recoder & Fault-Tolerant Editor"
            download "SpaceSuite v0.9 Universal Bundle (.zip)" {
                src: "https://space-sml.com/releases/SpaceSuite_v0.9.0_Universal.zip"
                filename: "SpaceSuite_v0.9.0_Universal.zip"
                size: "18.4 MB"
            }
        }

        panel "Live Bootable Workstation ISO" (span: 4, visible_if: "section_filter == all || section_filter == downloads || section_filter == spacemint") {
            headline: "Linux Space-Mint Distro"
            status: "Includes Frosted Dock, Studio Browser & PipeWire Audio"
            download "Space-Mint 2026.10 Live & Installable ISO" {
                src: "https://space-sml.com/releases/Space-Mint-2026.10-Live-amd64.iso"
                filename: "Space-Mint-2026.10-Live-amd64.iso"
                size: "1.8 GB"
            }
        }

        panel "Official Developer Manual" (span: 4, visible_if: "section_filter == all || section_filter == downloads || section_filter == spec") {
            headline: "SML v0.9 Complete Coding Guide"
            status: "18-Page Specification & Copy-Paste Studio Templates"
            download "Space_Coding_Guide_v0.9.pdf" {
                src: "https://space-sml.com/docs/Space_Coding_Guide_v0.9.pdf"
                filename: "Space_Coding_Guide_v0.9.pdf"
                size: "2.4 MB"
            }
        }

        // ====================================================================
        // ROW 11: DECENTRALIZED WEBRING PORTALS (12 Columns, 3 Cards)
        // ====================================================================
        portals "Connected Spaces & Ecosystem Webring" (span: 12, columns: 3) {
            portal "Interactive SML Cheat Sheet" {
                target: "reference.space"
                badge: "Tag & Font Spec"
            }
            portal "Anne's Lyric Study" {
                target: "space://anne.local/index.space"
                badge: "Poet & Lyricist"
            }
            portal "The Amber Conservatory" {
                target: "space://saxon.studio/index.space"
                badge: "Composer's Studio"
            }
        }

        // ====================================================================
        // FOOTER PANEL (12 Columns)
        // ====================================================================
        panel "SPACE-SML.COM // Engineered for the Declarative Spatial Web" (span: 12, align: center) {
            status: "Specification v0.9  •  Built natively in Rust with eframe, egui, rodio, ropey, tree-sitter & syntect"
            address { "Hosted seamlessly on any static web host or CDN — Open space://space-sml.com/index.space in SpaceBrowser." }
        }

        // ====================================================================
        // NATIVE MODAL DIALOG (Opened when @state.credits_open == "true")
        // ====================================================================
        dialog "About Space-SML.com & Ecosystem Credits" (open_if: "credits_open == true") {
            h3 "The Complete Spatial Web & Creative OS Stack"
            p (font: "georgia", size: 15px) {
                "Space Markup Language (SML v0.9), SpaceBrowser, the fault-tolerant SpaceIDE visual & code studio, and the Linux Space-Mint distribution (with the floating frosted-glass dock and Studio Browser file manager) are engineered in Rust for a cleaner, faster, artist-first web."
            }
            button "Close Credits Window" (set: "credits_open=false")
        }
    }
}
