use std::path::{Path, PathBuf};

/// Where a packaged game keeps the engine's own assets, next to its executable.
const PACKAGED_ENGINE_ASSETS: &str = "engine-assets";

fn main() -> eframe::Result<()> {
    let project = match packaged_directory() {
        Some(directory) => {
            use_packaged_files(&directory);
            directory
        }
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")),
    };
    calyx_engine::runtime::run_player(project, catan::plugin_main)
}

/// The executable's folder when it is a packaged game, one with the project and the
/// engine's assets beside the executable.
fn packaged_directory() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let directory = executable.parent()?;
    let packaged =
        directory.join("project.toml").is_file() && directory.join(PACKAGED_ENGINE_ASSETS).is_dir();
    packaged.then(|| directory.to_path_buf())
}

/// Points the engine at the packaged assets, and its logs at the game's folder.
fn use_packaged_files(directory: &Path) {
    std::env::set_var(
        "CALYX_ENGINE_ASSETS",
        directory.join(PACKAGED_ENGINE_ASSETS),
    );
    if let Err(error) = std::env::set_current_dir(directory) {
        eprintln!("cannot work in {}: {error}", directory.display());
    }
}
