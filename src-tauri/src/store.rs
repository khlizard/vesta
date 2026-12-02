//! App data folders: `usr/` (user-edited XML) and `var/` (state written by the app).
//! Spec: docs/spec/config.md「置き場所」

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{AppHandle, Manager};

fn base_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

pub fn var_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = base_dir(app)?.join("var");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn usr_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = base_dir(app)?.join("usr");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// State names are plain identifiers; reject anything that could escape `var/`.
fn check_name(name: &str) -> Result<(), String> {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(())
    } else {
        Err(format!("状態ファイルの名前が正しくありません: {name}"))
    }
}

/// Reads `var/<name>.json`. `None` when it does not exist; an error when it exists but cannot
/// be read even after waiting (another program holds it, no permission). The caller must then
/// not write it: its content may be fine. Spec: docs/spec/config.md「置き場所」
pub fn read_state(app: &AppHandle, name: &str) -> Result<Option<String>, String> {
    check_name(name)?;
    let path = var_dir(app)?.join(format!("{name}.json"));
    match retry(|| fs::read(&path), is_transient, sleep_ms) {
        // Not UTF-8: read it anyway, so it counts as broken (set aside), not as unreadable.
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Writes `var/<name>.json` atomically (temp file + rename).
pub fn write_state(app: &AppHandle, name: &str, json: &str) -> Result<(), String> {
    check_name(name)?;
    let dir = var_dir(app)?;
    replace_file(&dir.join(format!("{name}.json")), json.as_bytes()).map_err(|e| e.to_string())
}

/// Waits between tries when another program (a virus scanner, the search indexer, a sync
/// client) briefly holds a file that was just written: about 0.8 s in all.
const RETRY_WAITS_MS: [u64; 5] = [20, 50, 100, 200, 400];

/// Sharing violations and the like: worth trying again a moment later.
fn is_transient(e: &std::io::Error) -> bool {
    // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION
    matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Writes `bytes` to `path` through a temporary file in the same folder, so a stop half-way
/// leaves the old file whole. Spec: docs/spec/config.md「置き場所」
fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    // Unique per write: two saves of the same file at once must not share a temp file.
    let tmp = path.with_file_name(format!("{name}.{}-{seq}.tmp", std::process::id()));
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    let result = written.and_then(|()| retry(|| fs::rename(&tmp, path), is_transient, sleep_ms));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

/// Runs `op`; while it fails with an error `transient` accepts, waits (`RETRY_WAITS_MS`) and
/// runs it again. The last error is returned when every try failed.
fn retry<T>(
    mut op: impl FnMut() -> std::io::Result<T>,
    transient: impl Fn(&std::io::Error) -> bool,
    mut wait: impl FnMut(u64),
) -> std::io::Result<T> {
    let mut waits = RETRY_WAITS_MS.iter();
    loop {
        match op() {
            Err(e) if transient(&e) => match waits.next() {
                Some(&ms) => wait(ms),
                None => return Err(e),
            },
            other => return other,
        }
    }
}

/// Sets a state file that could not be read aside as `var/<name>.bad.json` (replacing an older
/// one), so the next save does not overwrite what the user had. Nothing to do when it is gone.
pub fn keep_bad_state(app: &AppHandle, name: &str) -> Result<(), String> {
    check_name(name)?;
    let dir = var_dir(app)?;
    match fs::rename(dir.join(format!("{name}.json")), dir.join(format!("{name}.bad.json"))) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os_error(code: i32) -> std::io::Error {
        std::io::Error::from_raw_os_error(code)
    }

    #[test]
    fn a_held_file_is_tried_again_then_given_up() {
        // Succeeds on the third try: two waits.
        let mut calls = 0;
        let mut waited = Vec::new();
        let r = retry(
            || {
                calls += 1;
                if calls < 3 { Err(os_error(32)) } else { Ok(calls) }
            },
            is_transient,
            |ms| waited.push(ms),
        );
        assert_eq!(r.unwrap(), 3);
        assert_eq!(waited, vec![20, 50]);

        // Always held: every wait, then the error.
        let mut waited = Vec::new();
        let r: std::io::Result<()> = retry(|| Err(os_error(5)), is_transient, |ms| waited.push(ms));
        assert_eq!(r.unwrap_err().raw_os_error(), Some(5));
        assert_eq!(waited, RETRY_WAITS_MS.to_vec());

        // Not a sharing problem (the folder is gone): no waiting.
        let mut waited = Vec::new();
        let r: std::io::Result<()> = retry(|| Err(os_error(3)), is_transient, |ms| waited.push(ms));
        assert!(r.is_err());
        assert!(waited.is_empty());
    }

    #[test]
    fn replacing_a_file_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("session.json");
        replace_file(&file, b"{\"a\":1}").unwrap();
        replace_file(&file, b"{\"a\":2}").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":2}");
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("session.json")]);
    }

    #[test]
    fn a_failed_replace_removes_its_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        // The target is a folder that is not empty: rename cannot replace it.
        let target = dir.path().join("busy.json");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("x"), "x").unwrap();
        assert!(replace_file(&target, b"{}").is_err());
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("busy.json")]);
    }

    #[test]
    fn state_names_cannot_escape() {
        assert!(check_name("session").is_ok());
        assert!(check_name("folder-views_2").is_ok());
        assert!(check_name("").is_err());
        assert!(check_name("../x").is_err());
        assert!(check_name("a\\b").is_err());
    }
}
