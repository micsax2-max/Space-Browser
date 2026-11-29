// Space Code Module: bootstrap.scm (Bootstrap.js Interactive UI Presets — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/bootstrap.scm" }
// Pairs with SpaceBrowser's native @state & visible_if for Accordions, Tabs, Modals & Toasts.

module "bootstrap" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "bs_accordion" {
        motion: "fade_up"
        ease: "cubic"
        duration: "320ms"
        distance: "10px"
        once: "true"
    }

    @preset "bs_modal_fade" {
        motion: "fade_in"
        duration: "280ms"
        once: "true"
    }

    @preset "bs_toast" {
        motion: "slide_right"
        ease: "back"
        duration: "360ms"
        distance: "28px"
        once: "true"
    }

    @preset "bs_hover_card" {
        motion: "hover_lift"
        lift: "5px"
    }

    @preset "bs_pulse_badge" {
        motion: "pulse_glow"
        speed: "2.0s"
    }
}
