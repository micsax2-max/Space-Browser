// Space Code Module: hotspots.scm (Futuristic Shaped & Free-Form Image Hotspots — Zero JS)
// Import in any .space page with:
//   @module { src: "modules/hotspots.scm" }
// Attach to any <hotspot> inside an <image_map> with:
//   use: "hs_circle"   — circular reticle with pulsing outer ring & crosshairs
//   use: "hs_radar"    — animated sweeping sci-fi radar circle
//   use: "hs_triangle" — triangular targeting zone
//   use: "hs_diamond"  — diamond HUD node
//   use: "hs_hexagon"  — hexagonal sci-fi shield zone
//   use: "hs_polygon"  — free-form custom object via `points: "x1,y1 x2,y2 x3,y3 ..."` (% coords)

module "hotspots" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "hs_circle" {
        shape: "circle"
        pulse: "true"
        glow: "true"
    }

    @preset "hs_radar" {
        shape: "circle"
        pulse: "true"
        radar: "true"
        glow: "true"
    }

    @preset "hs_triangle" {
        shape: "triangle"
        pulse: "true"
        glow: "true"
    }

    @preset "hs_diamond" {
        shape: "diamond"
        pulse: "true"
        glow: "true"
    }

    @preset "hs_hexagon" {
        shape: "hexagon"
        pulse: "true"
        glow: "true"
    }

    @preset "hs_polygon" {
        shape: "polygon"
        pulse: "true"
        glow: "true"
    }
}
