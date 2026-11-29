// Space Code Module: jquery.scm (jQuery Everyday Website Utilities — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/jquery.scm" }
// Replaces jQuery fadeToggle, slideToggle, click-to-copy, live filters & smooth scroll-to-top.

module "jquery" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "jq_fade_toggle" {
        motion: "fade_in"
        duration: "340ms"
        once: "true"
    }

    @preset "jq_slide_toggle" {
        motion: "fade_up"
        duration: "360ms"
        distance: "16px"
        once: "true"
    }

    @preset "jq_copy_text" {
        motion: "copy_text"
    }

    @preset "jq_back_to_top" {
        motion: "back_to_top"
    }
}
