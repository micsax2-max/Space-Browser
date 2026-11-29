// Space Code Module: universe.scm (Full Native Rust N-Body Gravitational Simulator — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/universe.scm" }
// Mount the full interactive Space-Mint Desktop Universe N-Body simulator anywhere on your page:
//   panel "Space Universe" (use: "space_universe", height: "720px")

module "universe" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "space_universe" {
        motion: "space_universe"
        height: "720px"
    }
}
