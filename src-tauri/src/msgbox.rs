//! Windows message boxes: the app's own dialogs that are not part of the page (a WebView's
//! `window.confirm` would look like a browser's).

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE,
    MessageBoxW,
};
use windows::core::PCWSTR;

use crate::com::{self, wide};

const TITLE: &str = "Vesta";

/// An error with no window to show it in (startup failed, a panic). Waits for OK.
pub fn error(text: &str) {
    show(None, text, MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
}

/// Asks a yes / no question in front of `window` ("No" is the default). True for "Yes".
/// The box waits for an answer, so it runs on a blocking thread, not the main thread.
pub async fn confirm(window: &tauri::WebviewWindow, text: String) -> Result<bool, String> {
    // A handle is not Send: carried across as a number.
    let owner = com::hwnd_of(window)?.0 as isize;
    com::blocking(move || {
        let owner = HWND(owner as _);
        show(Some(owner), &text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES.0
    })
    .await
}

fn show(owner: Option<HWND>, text: &str, style: MESSAGEBOX_STYLE) -> i32 {
    let body = wide(text);
    let title = wide(TITLE);
    // SAFETY: both strings are NUL-terminated and outlive the call; a stale owner handle only
    // makes the box ownerless.
    unsafe { MessageBoxW(owner, PCWSTR(body.as_ptr()), PCWSTR(title.as_ptr()), style).0 }
}
