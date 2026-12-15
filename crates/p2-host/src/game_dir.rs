use std::path::{Path, PathBuf};

pub fn is_game_dir(path: &Path) -> bool {
    crate::install::validate(path).is_ok_and(|info| info.dir == path)
}

pub fn config_folder() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("p2-reimplemented"))
}

fn config_file() -> Option<PathBuf> {
    Some(config_folder()?.join("game_dir.txt"))
}

/// Android: the folder that the app's ZIP import (MainActivity.kt) extracted and recorded in
/// `filesDir/game_root.txt`. The app's private files dir is reachable under both paths.
#[cfg(target_os = "android")]
fn imported_game_dir() -> Option<PathBuf> {
    const ROOT_FILES: [&str; 2] = [
        "/data/data/com.postal2.app/files/game_root.txt",
        "/data/user/0/com.postal2.app/files/game_root.txt",
    ];
    ROOT_FILES.iter().find_map(|file| {
        let dir = PathBuf::from(std::fs::read_to_string(file).ok()?.trim());
        dir.is_dir().then_some(dir)
    })
}

#[cfg(not(target_os = "android"))]
fn imported_game_dir() -> Option<PathBuf> {
    None
}

pub fn known_game_dir() -> Option<PathBuf> {
    let from_env = std::env::var_os("P2_GAME_DIR").map(PathBuf::from);
    let saved = config_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .map(|text| PathBuf::from(text.trim()));
    from_env.into_iter().chain(imported_game_dir()).chain(saved).find(|dir| is_game_dir(dir))
}

pub fn save_game_dir(dir: &Path) -> std::io::Result<()> {
    let file = config_file().ok_or_else(|| std::io::Error::other("no config folder"))?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, dir.display().to_string())
}
