// Space Code Module: heading_shadow.scm (Selective Heading Drop Shadows — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/heading_shadow.scm" }
// Attach ONLY to the specific headings (h1..h6) you want shadowed:
//   h1 "Static Shadow"     (use: "heading_shadow")
//   h1 "Mouse Light"       (use: "heading_shadow_mouse")
//   h2 "3D Extruded"       (use: "heading_shadow_3d")
//   h2 "Theme Neon Glow"   (use: "heading_shadow_neon")
// Optional per-heading overrides: offset_x: "3px", offset_y: "6px", blur: "8px", color: "#38bdf8"

module "heading_shadow" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "heading_shadow" {
        shadow_mode: "static"
        offset_x: "2px"
        offset_y: "4px"
        blur: "6px"
        color: "rgba(0, 0, 0, 0.45)"
    }

    @preset "heading_shadow_mouse" {
        shadow_mode: "mouse"
        blur: "8px"
        color: "rgba(0, 0, 0, 0.48)"
    }

    @preset "heading_shadow_3d" {
        shadow_mode: "layered_3d"
        offset_x: "1px"
        offset_y: "1px"
        layers: "6"
        color: "accent"
    }

    @preset "heading_shadow_neon" {
        shadow_mode: "neon"
        blur: "10px"
        color: "accent"
    }
}
