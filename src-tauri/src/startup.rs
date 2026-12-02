//! Start-up helpers: paths from the command line, and a record of crashes.
//! Spec: docs/spec/ui.md「ウィンドウ」

use std::io::Write;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

use crate::com::take_cotaskmem_string;

/// The folders and files to open from command-line arguments (without the program name).
/// Options (`-x`, `--x`: the installer passes some) are skipped; relative paths are taken
/// from `cwd`, the folder the command was run in.
pub fn paths_from_args(args: impl Iterator<Item = String>, cwd: &Path) -> Vec<String> {
    args.filter(|a| !a.is_empty() && !a.starts_with('-'))
        .map(|a| {
            let p = Path::new(&a);
            // Shell locations (`::{...}`, aliases) and absolute paths go through unchanged.
            if p.is_absolute() || a.starts_with("::") || !looks_relative(&a) {
                a
            } else {
                cwd.join(p).to_string_lossy().into_owned()
            }
        })
        .collect()
}

/// `.`, `..`, `sub\x`, `.\x`: something to resolve against the working folder. A bare word
/// such as `DESKTOP` is left alone (it may be a location alias), and so is `~\x` (the
/// profile folder).
fn looks_relative(a: &str) -> bool {
    if a.starts_with("~\\") || a.starts_with("~/") {
        return false;
    }
    a == "." || a == ".." || a.contains('\\') || a.contains('/')
}

/// Folders and files named on the command line of this process.
pub fn paths() -> Vec<String> {
    let cwd = std::env::current_dir().unwrap_or_default();
    paths_from_args(std::env::args().skip(1), &cwd)
}

/// `var/` under the app's config folder (`%APPDATA%\<identifier>`, where Tauri's
/// `app_config_dir` points), known before the app is built. None if Windows cannot tell.
pub fn var_dir_for(identifier: &str) -> Option<PathBuf> {
    // SAFETY: no input pointers; the returned string is freed by take_cotaskmem_string.
    let p = unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, None) }.ok()?;
    let roaming = take_cotaskmem_string(p);
    (!roaming.is_empty()).then(|| Path::new(&roaming).join(identifier).join("var"))
}

/// With `panic = "abort"` a panic ends the process at once. Leave a trace first: a line in
/// `var/crash.log` and a message box, so the user (and a bug report) knows what happened.
/// Installed before the window is made, so a panic while starting is recorded too.
pub fn install_panic_hook(var_dir: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("Vesta {}: {info}", env!("CARGO_PKG_VERSION"));
        let _ = std::fs::create_dir_all(&var_dir);
        let log = var_dir.join("crash.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let _ = writeln!(f, "[{secs}] {text}");
        }
        crate::msgbox::error(&format!(
            "問題が起きたため Vesta を終了します。\n\n{text}\n\n記録: {}",
            log.display()
        ));
    }));
}

/// The app could not start (the window or its WebView2 could not be made): record it, tell the
/// user what to check, and end. A release build has no console, so nothing else would show.
pub fn fatal(error: &str) -> ! {
    crate::logfile::line(&format!("could not start: {error}"));
    crate::msgbox::error(&format!(
        "Vesta の画面を作れませんでした。\n\nMicrosoft Edge WebView2 ランタイムが入っているか確かめてください。\nhttps://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{error}"
    ));
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Vec<String> {
        paths_from_args(args.iter().map(|s| s.to_string()), Path::new("C:\\work"))
    }

    #[test]
    fn var_dir_is_under_roaming_app_data() {
        let dir = var_dir_for("io.example.app").expect("roaming app data");
        assert!(dir.is_absolute());
        assert!(dir.ends_with("io.example.app\\var"));
    }

    #[test]
    fn keeps_absolute_paths_and_skips_options() {
        assert_eq!(
            run(&["C:\\a b\\c", "--veloapp-version", "-x", "\\\\srv\\share"]),
            vec!["C:\\a b\\c", "\\\\srv\\share"]
        );
        assert!(run(&[]).is_empty());
    }

    #[test]
    fn resolves_relative_paths_against_the_working_folder() {
        assert_eq!(run(&["."]), vec!["C:\\work\\."]);
        assert_eq!(run(&["sub\\x"]), vec!["C:\\work\\sub\\x"]);
    }

    #[test]
    fn leaves_aliases_and_shell_locations() {
        assert_eq!(
            run(&["DESKTOP", "::{645FF040-5081-101B-9F08-00AA002F954E}"]),
            vec!["DESKTOP", "::{645FF040-5081-101B-9F08-00AA002F954E}"]
        );
        assert_eq!(run(&["~", "~/Downloads", "~\\x"]), vec!["~", "~/Downloads", "~\\x"]);
    }
}
