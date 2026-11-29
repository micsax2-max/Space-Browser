// Space Code Module: colorful.scm (Vanilla Colorful-Style Interactive HSV/Hex Color Picker — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/colorful.scm" }
// Attach to any card/panel/section with:
//   use: "theme_accent_picker" — live-recolors the entire page's accent, borders & links
//   use: "theme_bg_picker"     — live-recolors the page background
//   use: "color_picker"        — interactive HSV gradient pad + Hue slider bound to `target: "my_state_var"`
//   use: "color_swatches"      — sleek one-click preset color swatch bar

module "colorful" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "color_picker" {
        motion: "color_picker"
        target: "theme.accent"
    }

    @preset "theme_accent_picker" {
        motion: "color_picker"
        target: "theme.accent"
    }

    @preset "theme_bg_picker" {
        motion: "color_picker"
        target: "theme.background"
    }

    @preset "theme_surface_picker" {
        motion: "color_picker"
        target: "theme.surface"
    }

    @preset "color_swatches" {
        motion: "color_swatches"
        target: "theme.accent"
    }
}
