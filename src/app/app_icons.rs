//! Programs' own logos for tab icons, from this machine's desktop entries: a program name maps
//! to the `.desktop` entry that launches it, and Rune reads that entry's `Icon=` from the
//! icon theme. Programs without an entry keep the built-in marks.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Programs whose desktop entry launches them under another name.
const ALIASES: &[(&str, &str)] = &[("claude", "claude-desktop")];

/// The `.desktop` entry, with an icon, that launches `program`.
pub fn desktop_entry(program: &str) -> Option<&'static Path> {
    static INDEX: OnceLock<HashMap<String, PathBuf>> = OnceLock::new();
    let index = INDEX.get_or_init(|| index(&application_dirs()));
    let name = ALIASES
        .iter()
        .find(|(alias, _)| *alias == program)
        .map_or(program, |(_, name)| *name);
    index.get(name).map(PathBuf::as_path)
}

/// `$XDG_DATA_HOME/applications` first, then each of `$XDG_DATA_DIRS`.
fn application_dirs() -> Vec<PathBuf> {
    let user = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    user.into_iter()
        .chain(
            system
                .split(':')
                .filter(|d| !d.is_empty())
                .map(PathBuf::from),
        )
        .map(|d| d.join("applications"))
        .collect()
}

/// Every entry that names an icon, by the program its `Exec=` runs and by its file name. An
/// earlier directory wins, so the user's own entries come before the system's.
fn index(dirs: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut index = HashMap::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "desktop"))
            .collect();
        paths.sort();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some(exec) = parse(&text) else {
                continue;
            };
            if let Some(exec) = exec {
                index.entry(exec).or_insert_with(|| path.clone());
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                index.entry(stem.to_owned()).or_insert_with(|| path.clone());
            }
        }
    }
    index
}

/// For an entry whose `[Desktop Entry]` names an icon, the file name of the program its
/// `Exec=` runs. Actions' own `Exec=` lines are ignored.
fn parse(text: &str) -> Option<Option<String>> {
    let (mut main, mut exec, mut icon) = (false, None, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            if main {
                break;
            }
            main = line == "[Desktop Entry]";
        } else if !main {
        } else if let Some(command) = line.strip_prefix("Exec=") {
            exec = command
                .split_whitespace()
                .next()
                .map(|c| c.trim_matches('"'))
                .map(|c| c.rsplit('/').next().unwrap_or(c).to_owned())
                .filter(|c| !c.is_empty());
        } else if let Some(name) = line.strip_prefix("Icon=") {
            icon = !name.trim().is_empty();
        }
    }
    (main && icon).then_some(exec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_index_by_program_and_file_name_and_need_an_icon() {
        let root = std::env::temp_dir().join(format!("rex-app-icons-{}", std::process::id()));
        let (user, system) = (root.join("user"), root.join("system"));
        for dir in [&user, &system] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let write = |dir: &Path, name: &str, text: &str| {
            std::fs::write(dir.join(name), text).unwrap();
        };
        write(
            &system,
            "nvim.desktop",
            "[Desktop Entry]\nName=Neovim\nExec=nvim %F\nIcon=nvim\n",
        );
        write(
            &system,
            "com.example.Claude.desktop",
            "[Desktop Entry]\nExec=/opt/claude-desktop %U\nIcon=claude-desktop\n\
             [Desktop Action New]\nExec=other\n",
        );
        // No icon: never chosen, even though it runs the program.
        write(
            &user,
            "claude-url.desktop",
            "[Desktop Entry]\nExec=\"/home/me/.local/bin/claude\" --handle-uri %u\n",
        );
        // The user's entry wins over the system's.
        write(
            &user,
            "my-nvim.desktop",
            "[Desktop Entry]\nExec=nvim\nIcon=/home/me/nvim.png\n",
        );
        let index = index(&[user.clone(), system.clone()]);
        assert_eq!(index["nvim"], user.join("my-nvim.desktop"));
        assert_eq!(
            index["claude-desktop"],
            system.join("com.example.Claude.desktop")
        );
        assert!(!index.contains_key("claude"));
        assert!(!index.contains_key("other"));
        std::fs::remove_dir_all(&root).ok();
    }
}
