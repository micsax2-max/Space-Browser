// Space Code Module: gsap.scm (GSAP ScrollTrigger, Easings, Parallax, Float & Shimmer — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/gsap.scm" }
// Then attach to any block with `use: "gsap_bounce"`, `use: "gsap_float"`, `use: "gsap_parallax"`, etc.

module "gsap" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "gsap_bounce" {
        motion: "fade_up"
        ease: "bounce"
        duration: "850ms"
        distance: "36px"
        once: "true"
    }

    @preset "gsap_elastic" {
        motion: "fade_up"
        ease: "elastic"
        duration: "920ms"
        distance: "30px"
        once: "true"
    }

    @preset "gsap_back" {
        motion: "fade_up"
        ease: "back"
        duration: "680ms"
        distance: "28px"
        once: "true"
    }

    @preset "gsap_stagger" {
        motion: "fade_up"
        ease: "cubic"
        duration: "540ms"
        delay: "140ms"
        distance: "24px"
        once: "true"
    }

    @preset "gsap_float" {
        motion: "float"
        distance: "8px"
        speed: "3.0s"
    }

    @preset "gsap_parallax" {
        motion: "parallax"
        distance: "32px"
    }

    @preset "gsap_shimmer" {
        motion: "shimmer"
        speed: "2.4s"
    }

    @preset "gsap_scroll_progress" {
        motion: "scroll_progress"
    }
}
