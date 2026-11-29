// Space Code Module: ui_fx.scm — Glassmorphic & Interactive UI Presets
module "ui_fx" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "glass_card" {
        motion: "hover_lift"
        radius: "14px"
        padding: "20px"
    }
    @preset "neon_card" {
        motion: "pulse_glow"
        radius: "14px"
        padding: "20px"
    }
}
