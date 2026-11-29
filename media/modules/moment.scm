// Space Code Module: moment.scm (Moment.js Live Clocks, Dates, Countdowns & Relative Time — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/moment.scm" }
// Attach to any heading, text, or badge with `use: "moment_clock"`, `use: "moment_countdown"`, etc.

module "moment" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "moment_clock" {
        motion: "moment_clock"
        format: "HH:mm:ss"
    }

    @preset "moment_date" {
        motion: "moment_date"
        format: "YYYY-MM-DD"
    }

    @preset "moment_datetime" {
        motion: "moment_clock"
        format: "YYYY-MM-DD HH:mm:ss"
    }

    @preset "moment_countdown" {
        motion: "moment_countdown"
        target: "2027-01-01 00:00:00"
    }

    @preset "moment_from_now" {
        motion: "moment_from_now"
        target: "2026-11-20 00:00:00"
    }
}
