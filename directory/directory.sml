space "SpacePages Directory Feed" (version: "0.9.0", author: "SpacePages Indexer") {
    grid (columns: 12, gap: 16px) {
        card "The Amber Conservatory" (span: 4, visible_if: active_category == "music" || active_category == "all") {
            badge: "Music & Audio"
            author: "Michael & Anne Saxon"
            tags: "progressive rock, orchestral, flac, vr180, restoration"
            href: "space://saxon.studio/index.space"
            p { "Theatrical concept albums, multi-part choral arrangements, lossless FLAC streaming, and Victorian plate restorations." }
        }
        card "Anne's Lyric Study" (span: 4, visible_if: active_category == "literature" || active_category == "all") {
            badge: "Libretti & Literature"
            author: "Anne Saxon"
            tags: "libretti, poetry, river dee, manuscripts, georgia"
            href: "space://anne.local/index.space"
            p { "Poetic manuscripts, seasonal libretti, and theatrical verse studies typeset in Georgia and Trebuchet." }
        }
        card "Rust Audio DSP Lab" (span: 4, visible_if: active_category == "code" || active_category == "all") {
            badge: "Rust & Code Labs"
            author: "Spatial Audio Systems"
            tags: "rust, dsp, synthesizers, reverb, rodio, realtime"
            href: "space://dsp.rust/main.space"
            p { "Zero-allocation Rust audio synthesis kernels, convolution reverbs, and real-time waveform visualizers." }
        }
        card "Prog Opera Guild Hub" (span: 4, visible_if: active_category == "portals" || active_category == "all") {
            badge: "Webrings & Portals"
            author: "Prog Ring Curators"
            tags: "webring, prog opera, concept albums, portal, guild"
            href: "space://prog.ring/hub.space"
            p { "Peer-to-peer webring connecting independent progressive rock ensembles, theatrical composers, and concept-album studios." }
        }
        card "SML Standard Elements & Font Suite" (span: 4, visible_if: active_category == "code" || active_category == "all") {
            badge: "Rust & Code Labs"
            author: "SpaceBrowser Spec Group"
            tags: "sml, specification, fonts, forms, sql, ide"
            href: "space://sml.docs/reference.space"
            p { "Interactive reference guide to Spatial Markup Language v0.9 tags, 10 cross-platform fonts, reactive @state, and live SQL tables." }
        }
        card "Silver Halide Glass Plate Archive" (span: 4, visible_if: active_category == "art" || active_category == "all") {
            badge: "Fine Art & Photography"
            author: "Clara Vance"
            tags: "photography, glass plates, split_compare, restoration, monochrome"
            href: "space://halide.gallery/plates.space"
            p { "High-resolution 19th-century wet-collodion coastal glass plates with interactive before/after split-slider restorations." }
        }
        card "Solstice Stereoscopic VR180 Pavilion" (span: 4, visible_if: active_category == "art" || active_category == "all") {
            badge: "Fine Art & Photography"
            author: "Alistair Reid"
            tags: "vr180, stereoscopic, fine art, exhibition, 3d"
            href: "space://vr180.art/pavilion.space"
            p { "Immersive side-by-side stereoscopic architectural photography and candlelit cathedral acoustic captures." }
        }
        card "Chester Early Music & Choral Consort" (span: 4, visible_if: active_category == "music" || active_category == "all") {
            badge: "Music & Audio"
            author: "St. Werburgh Ensemble"
            tags: "choral, polyphony, flac, woodwinds, live"
            href: "space://choral.chester.uk/consort.space"
            p { "Four-part vocal polyphony, baroque woodwind recitals, and uncompressed 24-bit studio stems." }
        }
        card "Northern Folio & Broadside Press" (span: 4, visible_if: active_category == "literature" || active_category == "all") {
            badge: "Libretti & Literature"
            author: "Eleanor & Thomas Marsh"
            tags: "literature, essays, typography, anthology, serif"
            href: "space://foliopress.org/issue04.space"
            p { "Quarterly spatial journal of serialized fiction, stage libretti, and essays on distraction-free digital reading." }
        }
    }
}
