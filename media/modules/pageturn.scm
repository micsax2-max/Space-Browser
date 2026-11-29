// Space Code Module: pageturn.scm (Realistic Book & Magazine Page-Turn Transition — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/pageturn.scm" }
// Every link navigation on a page importing pageturn.scm automatically animates a 60 FPS
// GPU page turn! You can also attach `use: "page_turn_next"`, `use: "page_turn_prev"`,
// `use: "page_turn_curl"`, or `use: "page_turn_fast"` directly to any button or link.

module "pageturn" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "page_turn_next" {
        motion: "page_turn_next"
        duration: "680ms"
        ease: "cubic"
    }

    @preset "page_turn_prev" {
        motion: "page_turn_prev"
        duration: "680ms"
        ease: "cubic"
    }

    @preset "page_turn_curl" {
        motion: "page_turn_curl"
        duration: "900ms"
        ease: "cubic"
    }

    @preset "page_turn_fast" {
        motion: "page_turn_next"
        duration: "420ms"
        ease: "cubic"
    }
}
