use space_browser::ide::run_standalone_space_ide;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let initial_file = std::env::args()
        .nth(1)
        .filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from);
    run_standalone_space_ide(initial_file)
}
