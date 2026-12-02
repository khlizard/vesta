//! Making the main window. Spec: docs/spec/ui.md「ウィンドウ」
//!
//! Made here rather than by Tauri from tauri.conf.json (`"create": false` there), so that
//! - the page can only be Vesta's own UI: no navigation elsewhere, no new windows, no downloads;
//! - the window shows once the page has loaded, not as an empty frame before it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{App, Url, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "main";

/// Shown even if the page never says it has loaded (a broken page is better seen than hidden).
const SHOW_ANYWAY_AFTER: Duration = Duration::from_secs(3);

/// Makes the hidden main window at its saved place (`session_json`), and shows it once the page
/// has loaded.
pub fn create(app: &App, session_json: Option<&str>) -> tauri::Result<WebviewWindow> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == LABEL)
        .cloned()
        .ok_or_else(|| tauri::Error::WindowNotFound)?;
    let shower = Arc::new(Shower::default());
    let on_load = shower.clone();
    let window = WebviewWindowBuilder::from_config(app.handle(), &config)?
        .on_navigation(|url| {
            let ok = is_app_url(url, cfg!(debug_assertions));
            if !ok {
                crate::logfile::line(&format!(
                    "navigation blocked: {}://{}",
                    url.scheme(),
                    url.host_str().unwrap_or("")
                ));
            }
            ok
        })
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        // Every navigation finishes a load (a reload while developing too); only the first shows.
        .on_page_load(move |window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                on_load.show(&window);
            }
        })
        .build()?;
    // Before the page can load: the load is reported on this (the main) thread, after setup.
    let maximized = crate::window_state::restore(&window, session_json);
    shower.maximized.store(maximized, Ordering::SeqCst);
    let later = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_ANYWAY_AFTER);
        shower.show(&later);
    });
    Ok(window)
}

/// Shows the window once: maximized if it was closed so (a hidden window that is maximized
/// shows at once, so that waits until now too).
#[derive(Default)]
struct Shower {
    shown: AtomicBool,
    maximized: AtomicBool,
}

impl Shower {
    fn show(&self, window: &WebviewWindow) {
        if self.shown.swap(true, Ordering::SeqCst) {
            return;
        }
        if self.maximized.load(Ordering::SeqCst) {
            let _ = window.maximize();
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The page may only be Vesta's UI: `http://tauri.localhost/...` (no port), `about:blank`, and
/// while developing (`dev`) the Vite server. Compared as a parsed URL, so that a look-alike such
/// as `tauri.localhost.example.com` does not pass.
pub fn is_app_url(url: &Url, dev: bool) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    let host = url.host_str().unwrap_or("");
    match url.scheme() {
        "http" => {
            (host == "tauri.localhost" && url.port().is_none())
                || (dev && host == "localhost" && url.port() == Some(1420))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(url: &str, dev: bool) -> bool {
        is_app_url(&Url::parse(url).unwrap(), dev)
    }

    #[test]
    fn only_the_app_itself_may_be_shown() {
        assert!(app("http://tauri.localhost/", false));
        assert!(app("http://tauri.localhost/index.html?x=1#y", false));
        assert!(app("about:blank", false));

        assert!(!app("http://tauri.localhost.example.com/", false));
        assert!(!app("http://tauri.localhost:8080/", false));
        assert!(!app("https://tauri.localhost/", false));
        assert!(!app("https://github.com/", false));
        assert!(!app("file:///C:/Windows/win.ini", false));
        assert!(!app("about:srcdoc", false));
    }

    #[test]
    fn the_dev_server_only_while_developing() {
        assert!(app("http://localhost:1420/", true));
        assert!(!app("http://localhost:1420/", false));
        assert!(!app("http://localhost:1421/", true));
        assert!(!app("http://localhost/", true));
    }
}
