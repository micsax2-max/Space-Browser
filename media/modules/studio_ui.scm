// Space Code Module: studio_ui.scm (VST / Hardware Music Plugin Console UI — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/studio_ui.scm" }
// Usage:
//   navbar "YOUR SITE" (use: "studio_nav") { nav_link "HOME" (...) ... }
//   button "BYPASS"    (use: "studio_switch")
//   card "Hardware Themes" (use: "studio_theme_switcher")
// Presets included: Vintage Amber, Studio Cyan, Brushed Silver, Neon Acid,
//                   Dark Space, Country Greens, Sky Blue — plus live sync with Vanilla Colorful!

module "studio_ui" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "studio_nav" {
        motion: "studio_nav"
        theme: "studio_cyan"
    }

    @preset "studio_switch" {
        motion: "studio_switch"
        theme: "studio_cyan"
    }

    @preset "studio_theme_switcher" {
        motion: "studio_theme_switcher"
    }
}
