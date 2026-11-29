// Space Code Module: motion.scm — Native Rust GPU Replacements for Framer Motion & JS Web Animations
module "motion" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "scroll_reveal" {
        motion: "fade_up"
        duration: "560ms"
        delay: "0ms"
        distance: "24px"
        once: "true"
    }
    @preset "fade_in" {
        motion: "fade_in"
        duration: "520ms"
        delay: "0ms"
        once: "true"
    }
    @preset "slide_left" {
        motion: "slide_left"
        duration: "560ms"
        distance: "32px"
        once: "true"
    }
    @preset "slide_right" {
        motion: "slide_right"
        duration: "560ms"
        distance: "32px"
        once: "true"
    }
    @preset "count_up" {
        motion: "count_up"
        duration: "1200ms"
        once: "true"
    }
    @preset "marquee" {
        motion: "marquee"
        speed: "52px"
    }
    @preset "hover_lift" {
        motion: "hover_lift"
        lift: "5px"
    }
    @preset "pulse_glow" {
        motion: "pulse_glow"
        speed: "2.2s"
    }
    @preset "typewriter" {
        motion: "typewriter"
        speed: "34ms"
        once: "true"
    }
}
