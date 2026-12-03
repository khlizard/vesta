//! Self-update with Velopack from GitHub Releases. Spec: docs/spec/update.md
//!
//! The update is downloaded in the background; it is applied either when the user chooses
//! "update and restart" or, failing that, when the app exits.
//!
//! Built with the `dev-feed` feature (scripts/dist-dev.ps1), the updates come instead from a
//! Dropbox folder that the developer's own PCs share, and are applied from the button only
//! (docs/spec/update.md「開発用の更新元」).

use std::sync::Mutex;

use velopack::{UpdateCheck, UpdateManager, VelopackApp, VelopackAsset};

/// Where releases are published (`vpk upload github`).
#[cfg(not(feature = "dev-feed"))]
pub const REPO_URL: &str = "https://github.com/khlizard/vesta";

/// The folder under the Dropbox root that holds the development packages (same in dist-dev.ps1).
#[cfg(feature = "dev-feed")]
const DEV_FEED_DIR: &str = ".vesta\\releases";

/// True in builds that update from the Dropbox folder.
pub const DEV_FEED: bool = cfg!(feature = "dev-feed");

/// A downloaded update waiting to be applied.
static READY: Mutex<Option<(UpdateManager, VelopackAsset)>> = Mutex::new(None);

/// Velopack's install / update / uninstall hooks. Must run first in the process (it may exit).
///
/// A downloaded update is not applied at startup (Velopack's default): a second start such as
/// `vesta.exe <folder>` would apply it and stop the running window before it saved. The running
/// app applies it on exit or from the button; one left over from an earlier run is found by
/// `check_and_download` (`get_update_pending_restart`). Spec: docs/spec/update.md
pub fn startup() {
    VelopackApp::build().set_auto_apply_on_startup(false).run();
}

/// None when the app was not installed by Velopack (e.g. `npm run tauri dev`).
#[cfg(not(feature = "dev-feed"))]
fn manager() -> Option<UpdateManager> {
    use velopack::sources::GithubSource;
    UpdateManager::new(GithubSource::new(REPO_URL, None, false), None, None).ok()
}

/// None when the app was not installed by Velopack, or this PC has no Dropbox.
#[cfg(feature = "dev-feed")]
fn manager() -> Option<UpdateManager> {
    use velopack::sources::FileSource;
    let dir = dropbox_root()?.join(DEV_FEED_DIR);
    UpdateManager::new(FileSource::new(dir), None, None).ok()
}

/// The Dropbox folder of this PC, from the Dropbox app's info.json (personal before business).
#[cfg(feature = "dev-feed")]
fn dropbox_root() -> Option<std::path::PathBuf> {
    ["LOCALAPPDATA", "APPDATA"].iter().find_map(|var| {
        let base = std::env::var_os(var)?;
        let info = std::path::Path::new(&base).join("Dropbox").join("info.json");
        let text = std::fs::read_to_string(info).ok()?;
        dropbox_path_in(&text).filter(|p| p.is_dir())
    })
}

/// `personal.path`, else `business.path`, of Dropbox's info.json (which may start with a BOM).
#[cfg_attr(not(feature = "dev-feed"), allow(dead_code))]
fn dropbox_path_in(info_json: &str) -> Option<std::path::PathBuf> {
    let v: serde_json::Value = serde_json::from_str(info_json.trim_start_matches('\u{feff}')).ok()?;
    ["personal", "business"].iter().find_map(|k| {
        let path = v.get(k)?.get("path")?.as_str()?;
        (!path.is_empty()).then(|| path.into())
    })
}

fn store(um: UpdateManager, asset: VelopackAsset) -> String {
    let version = asset.Version.clone();
    *crate::com::lock(&READY) = Some((um, asset));
    version
}

/// Checks for a newer release and downloads it. Blocking (network, or the Dropbox folder).
/// Returns the version that is ready to apply, or None when up to date / not installed.
pub fn check_and_download() -> Result<Option<String>, String> {
    if let Some((_, asset)) = crate::com::lock(&READY).as_ref() {
        return Ok(Some(asset.Version.clone()));
    }
    let Some(um) = manager() else { return Ok(None) };
    // Downloaded earlier but not applied (e.g. the exit-time update did not run).
    if let Some(asset) = um.get_update_pending_restart() {
        return Ok(Some(store(um, asset)));
    }
    match um.check_for_updates().map_err(|e| e.to_string())? {
        UpdateCheck::UpdateAvailable(info) => {
            um.download_updates(&info, None).map_err(|e| e.to_string())?;
            let asset = info.TargetFullRelease.clone();
            Ok(Some(store(um, asset)))
        }
        UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty => Ok(None),
    }
}

/// Applies the downloaded update and restarts. Exits the process on success.
pub fn restart_now() -> Result<(), String> {
    let ready = crate::com::lock(&READY).take();
    let Some((um, asset)) = ready else {
        return Err("更新はありません".into());
    };
    um.apply_updates_and_restart(&asset).map_err(|e| e.to_string())
}

/// On exit: lets the Velopack updater apply a downloaded update once this process has ended.
/// Not in `dev-feed` builds: dist-dev.ps1 closes Vesta and then runs Setup, which would collide
/// with an update started on exit.
pub fn apply_on_exit() {
    if DEV_FEED {
        return;
    }
    let ready = crate::com::lock(&READY).take();
    if let Some((um, asset)) = ready
        && let Err(e) = um.wait_exit_then_apply_updates(&asset, true, false, Vec::<String>::new())
    {
        crate::logfile::line(&format!("update could not be applied on exit: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropbox_path_from_info_json() {
        let with_bom = "\u{feff}{\"personal\": {\"path\": \"C:\\\\Users\\\\me\\\\Dropbox\"}}";
        assert_eq!(dropbox_path_in(with_bom), Some("C:\\Users\\me\\Dropbox".into()));
        let business = r#"{"business": {"path": "D:\\Dropbox (Work)"}}"#;
        assert_eq!(dropbox_path_in(business), Some("D:\\Dropbox (Work)".into()));
        let both = r#"{"business": {"path": "B"}, "personal": {"path": "P"}}"#;
        assert_eq!(dropbox_path_in(both), Some("P".into()));
        assert_eq!(dropbox_path_in(r#"{"personal": {"path": ""}}"#), None);
        assert_eq!(dropbox_path_in("not json"), None);
    }
}
