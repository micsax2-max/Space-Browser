use space_browser::fonts;
use space_browser::ide::run_standalone_space_ide;
use space_browser::renderer::SpaceBrowserApp;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(ide_idx) = args.iter().position(|a| a == "--ide" || a == "ide") {
        let initial_file = args
            .get(ide_idx + 1)
            .filter(|a| !a.starts_with('-'))
            .map(PathBuf::from);
        return run_standalone_space_ide(initial_file);
    }

    let initial_target = args.iter().find(|a| !a.starts_with('-')).cloned();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SpaceBrowser v0.9 — SML Engine, Built-in SpaceIDE & Downloader")
            .with_app_id("space_browser")
            .with_icon(space_browser::embedded_app_icon())
            .with_inner_size([1460.0_f32, 920.0_f32])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "SpaceBrowser v0.9",
        options,
        Box::new(move |cc| {
            fonts::install_standard_fonts(&cc.egui_ctx);
            let mut app = SpaceBrowserApp::default();
            app.load_persisted_user_data();
            if let Some(target) = &initial_target {
                app.navigate_to(target);
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use space_browser::parser::SmlParser;
    use space_browser::spaces::{
        DEFAULT_SML, PORTAL_ANNE_SML, PORTAL_DSP_RUST_SML, PORTAL_PROG_RING_SML, SML_REFERENCE_SML,
    };

    #[test]
    fn test_all_builtin_spaces_parse_cleanly() {
        for (name, src) in [
            ("DEFAULT_SML", DEFAULT_SML),
            ("PORTAL_ANNE_SML", PORTAL_ANNE_SML),
            ("SML_REFERENCE_SML", SML_REFERENCE_SML),
            ("PORTAL_PROG_RING_SML", PORTAL_PROG_RING_SML),
            ("PORTAL_DSP_RUST_SML", PORTAL_DSP_RUST_SML),
        ] {
            let mut parser = SmlParser::new(src);
            let res = parser.parse_document();
            assert!(
                res.is_ok(),
                "Built-in space '{}' failed to parse: {:?}",
                name,
                res.err()
            );
        }
    }
}
