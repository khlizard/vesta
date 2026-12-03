//! Taking in the folders shown in Explorer windows (Explorer.Import).
//! Spec: docs/spec/navigation.md「Explorer の取り込み」. Runs on `crate::com::launch_pool()`.
//!
//! Every Explorer window, and on Windows 11 every tab of one, is an item of the Shell's
//! `ShellWindows` collection. All tabs of a window share the window's handle.
//!
//! Closing: a window whose every tab goes is sent `WM_CLOSE`. A single tab cannot be closed
//! through the Shell (`IWebBrowser2::Quit` and `WM_CLOSE` to the tab's window do nothing on
//! Windows 11), so its 「タブを閉じる」 button is pressed through UI Automation. The buttons are
//! told apart by the tab's name only (docs/poc.md「Explorer のタブを閉じる」).

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CoCreateInstance, IDispatch, IServiceProvider,
};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Children,
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId,
    UIA_TabItemControlTypeId,
};
use windows::Win32::UI::Shell::{
    IFolderView, IPersistFolder2, IShellBrowser, IShellItem, IShellWindows, IWebBrowser2, SHCreateItemFromIDList,
    SID_STopLevelBrowser, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, PostMessageW, WM_CLOSE};
use windows::core::Interface;

use crate::com::{self, Pidl, err};
use crate::location::info_from_item;
use crate::path;
use crate::types::{ExplorerTab, ExplorerTarget};

/// One Explorer tab found in `ShellWindows`.
struct Found {
    tab: ExplorerTab,
    /// The name on the tab (its 「タブを閉じる」 button is found by it).
    name: String,
}

/// `list_sync` on the launch threads.
pub async fn list() -> Result<Vec<ExplorerTab>, String> {
    com::launch_pool().run(list_sync).await?
}

/// `close_sync` on the launch threads.
pub async fn close(targets: Vec<ExplorerTarget>) -> Result<usize, String> {
    com::launch_pool().run(move || close_sync(&targets)).await?
}

/// The Explorer tabs that are open now, window by window, in the Shell's order. Tabs whose
/// folder cannot be named (and windows that are not Explorer's) are left out.
pub fn list_sync() -> Result<Vec<ExplorerTab>, String> {
    let mut tabs: Vec<ExplorerTab> = enumerate()?.into_iter().map(|f| f.tab).collect();
    group_by_window(&mut tabs);
    Ok(tabs)
}

/// Closes the tabs among `targets` that still show the same folder in the same window. A window
/// whose every tab is a target is closed as a whole. Returns how many targets stayed open.
pub fn close_sync(targets: &[ExplorerTarget]) -> Result<usize, String> {
    let found = enumerate()?;
    let open: Vec<(isize, String)> = found
        .iter()
        .map(|f| (f.tab.hwnd, path::key(&f.tab.folder.location)))
        .collect();
    let wanted: Vec<(isize, String)> = targets.iter().map(|t| (t.hwnd, path::key(&t.location))).collect();
    let mut closed = 0;
    let mut tabs: Vec<(isize, Vec<String>)> = Vec::new();
    for c in plan_close(&open, &wanted) {
        match c {
            Close::Window(hwnd) => {
                if unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
                    closed += open.iter().filter(|o| o.0 == hwnd).count();
                }
            }
            Close::Tab(i) => {
                let f = &found[i];
                match tabs.iter_mut().find(|t| t.0 == f.tab.hwnd) {
                    Some(t) => t.1.push(f.name.clone()),
                    None => tabs.push((f.tab.hwnd, vec![f.name.clone()])),
                }
            }
        }
    }
    if !tabs.is_empty() {
        let uia: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.map_err(err)?;
        for (hwnd, names) in tabs {
            closed += close_tabs(&uia, hwnd, &names).unwrap_or(0);
        }
    }
    Ok(targets.len().saturating_sub(closed))
}

#[derive(Debug, PartialEq, Eq)]
enum Close {
    /// Every tab of the window is a target.
    Window(isize),
    /// Index into the found tabs.
    Tab(usize),
}

/// What to close: `open` are the tabs found now (window, location key), `wanted` the targets.
/// Each target closes at most one tab, so two tabs of one window on the same folder close only
/// as many times as they were chosen.
fn plan_close(open: &[(isize, String)], wanted: &[(isize, String)]) -> Vec<Close> {
    let mut left: Vec<&(isize, String)> = wanted.iter().collect();
    let mut hit = vec![false; open.len()];
    for (i, o) in open.iter().enumerate() {
        if let Some(p) = left.iter().position(|w| *w == o) {
            left.swap_remove(p);
            hit[i] = true;
        }
    }
    let mut out = Vec::new();
    for w in windows_in_order(open.iter().map(|o| o.0)) {
        let idx: Vec<usize> = (0..open.len()).filter(|&i| open[i].0 == w).collect();
        if idx.iter().all(|&i| hit[i]) {
            out.push(Close::Window(w));
        } else {
            out.extend(idx.into_iter().filter(|&i| hit[i]).map(Close::Tab));
        }
    }
    out
}

/// The tabs (by their place in `shown`, the names on the window's tabs) whose button is pressed
/// to close the tabs named `close`. A name shared with a tab that stays is left alone: which
/// of the two is which cannot be told.
fn tabs_to_press(shown: &[String], close: &[String]) -> Vec<usize> {
    let count = |list: &[String], n: &String| list.iter().filter(|s| *s == n).count();
    (0..shown.len())
        .filter(|&i| {
            let n = &shown[i];
            let want = count(close, n);
            want > 0 && want >= count(shown, n)
        })
        .collect()
}

fn windows_in_order(hwnds: impl Iterator<Item = isize>) -> Vec<isize> {
    let mut order: Vec<isize> = Vec::new();
    for h in hwnds {
        if !order.contains(&h) {
            order.push(h);
        }
    }
    order
}

/// Puts the tabs of each window together, windows in the order they first appear.
fn group_by_window(tabs: &mut [ExplorerTab]) {
    let order = windows_in_order(tabs.iter().map(|t| t.hwnd));
    tabs.sort_by_key(|t| order.iter().position(|h| *h == t.hwnd));
}

fn enumerate() -> Result<Vec<Found>, String> {
    let windows: IShellWindows = unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }.map_err(err)?;
    let count = unsafe { windows.Count() }.map_err(err)?;
    let mut out = Vec::new();
    for i in 0..count {
        let Ok(disp) = (unsafe { windows.Item(&i4(i)) }) else {
            continue;
        };
        if let Some(found) = found_of(&disp) {
            out.push(found);
        }
    }
    Ok(out)
}

fn i4(v: i32) -> VARIANT {
    let mut var = VARIANT::default();
    unsafe {
        (*var.Anonymous.Anonymous).vt = VT_I4;
        (*var.Anonymous.Anonymous).Anonymous.lVal = v;
    }
    var
}

fn found_of(disp: &IDispatch) -> Option<Found> {
    let browser: IWebBrowser2 = disp.cast().ok()?;
    let hwnd = unsafe { browser.HWND() }.ok()?.0;
    if !is_explorer_window(hwnd) {
        return None;
    }
    let folder = info_from_item(&current_folder(disp)?).ok()?;
    let name = unsafe { browser.LocationName() }
        .map(|s| s.to_string())
        .unwrap_or_default();
    Some(Found {
        tab: ExplorerTab { hwnd, folder },
        name,
    })
}

fn is_explorer_window(hwnd: isize) -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(HWND(hwnd as _), &mut buf) };
    n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "CabinetWClass"
}

/// The folder the tab shows.
fn current_folder(disp: &IDispatch) -> Option<IShellItem> {
    unsafe {
        let sp: IServiceProvider = disp.cast().ok()?;
        let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser).ok()?;
        let view = browser.QueryActiveShellView().ok()?;
        let fv: IFolderView = view.cast().ok()?;
        let pf: IPersistFolder2 = fv.GetFolder().ok()?;
        let pidl = Pidl(pf.GetCurFolder().ok()?);
        SHCreateItemFromIDList(pidl.as_ptr()).ok()
    }
}

/// Presses 「タブを閉じる」 on the tabs of window `hwnd` named `names`. Returns how many.
fn close_tabs(uia: &IUIAutomation, hwnd: isize, names: &[String]) -> windows::core::Result<usize> {
    let shown = tab_buttons(uia, hwnd)?;
    let labels: Vec<String> = shown.iter().map(|s| s.0.clone()).collect();
    let mut n = 0;
    for i in tabs_to_press(&labels, names) {
        let invoke: IUIAutomationInvokePattern = unsafe { shown[i].1.GetCurrentPatternAs(UIA_InvokePatternId) }?;
        if unsafe { invoke.Invoke() }.is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

/// The window's tabs: each tab's name and its 「タブを閉じる」 button. Other tab-like items (the
/// Home page's 最近使用した項目 and so on) have no such button and are left out.
fn tab_buttons(uia: &IUIAutomation, hwnd: isize) -> windows::core::Result<Vec<(String, IUIAutomationElement)>> {
    unsafe {
        let root = uia.ElementFromHandle(HWND(hwnd as _))?;
        let tab_cond = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &i4(UIA_TabItemControlTypeId.0))?;
        let button_cond = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &i4(UIA_ButtonControlTypeId.0))?;
        let items = root.FindAll(TreeScope_Descendants, &tab_cond)?;
        let mut out = Vec::new();
        for i in 0..items.Length()? {
            let item = items.GetElement(i)?;
            let Ok(buttons) = item.FindAll(TreeScope_Children, &button_cond) else {
                continue;
            };
            for j in 0..buttons.Length().unwrap_or(0) {
                let Ok(b) = buttons.GetElement(j) else { continue };
                if b.CurrentAutomationId().is_ok_and(|id| id == "CloseButton") {
                    out.push((item.CurrentName()?.to_string(), b));
                    break;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(h: isize, s: &str) -> (isize, String) {
        (h, s.to_string())
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn whole_window_when_every_tab_is_chosen() {
        let open = [k(1, "a"), k(1, "b"), k(2, "c")];
        assert_eq!(plan_close(&open, &[k(1, "a"), k(1, "b")]), vec![Close::Window(1)]);
    }

    #[test]
    fn only_chosen_tabs_when_some_stay() {
        let open = [k(1, "a"), k(1, "b"), k(2, "c")];
        assert_eq!(
            plan_close(&open, &[k(1, "b"), k(2, "c")]),
            vec![Close::Tab(1), Close::Window(2)]
        );
    }

    #[test]
    fn a_tab_that_moved_away_is_not_closed() {
        let open = [k(1, "a"), k(1, "moved")];
        assert_eq!(plan_close(&open, &[k(1, "a"), k(1, "b")]), vec![Close::Tab(0)]);
        assert_eq!(plan_close(&open, &[k(9, "a")]), vec![]);
    }

    #[test]
    fn same_folder_twice_closes_as_often_as_chosen() {
        let open = [k(1, "a"), k(1, "a"), k(1, "b")];
        assert_eq!(plan_close(&open, &[k(1, "a")]), vec![Close::Tab(0)]);
        assert_eq!(
            plan_close(&open, &[k(1, "a"), k(1, "a"), k(1, "b")]),
            vec![Close::Window(1)]
        );
    }

    #[test]
    fn tab_buttons_are_pressed_by_name() {
        let shown = names(&["a", "b", "c"]);
        assert_eq!(tabs_to_press(&shown, &names(&["c", "a"])), vec![0, 2]);
        assert_eq!(tabs_to_press(&shown, &names(&["x"])), Vec::<usize>::new());
    }

    #[test]
    fn a_name_shared_with_a_tab_that_stays_is_left_alone() {
        let shown = names(&["a", "b", "a"]);
        assert_eq!(tabs_to_press(&shown, &names(&["a", "b"])), vec![1]);
        assert_eq!(tabs_to_press(&shown, &names(&["a", "a"])), vec![0, 2]);
    }

    #[test]
    fn tabs_are_grouped_by_window() {
        let tab = |h: isize, l: &str| ExplorerTab {
            hwnd: h,
            folder: crate::types::FolderInfo {
                location: l.to_string(),
                display_name: l.to_string(),
                fs_path: None,
                parent: None,
                sync_root: false,
                sync_root_path: None,
            },
        };
        let mut tabs = vec![tab(2, "a"), tab(1, "b"), tab(2, "c")];
        group_by_window(&mut tabs);
        let got: Vec<_> = tabs.iter().map(|t| t.folder.location.as_str()).collect();
        assert_eq!(got, ["a", "c", "b"]);
    }

    /// Lists the Explorer tabs open now. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn list_real_explorer_tabs() {
        let tabs = com::launch_pool().run_blocking(list_sync).unwrap().unwrap();
        for t in &tabs {
            println!("{:#x} {} | {}", t.hwnd, t.folder.display_name, t.folder.location);
        }
    }

    /// Closes the Explorer tabs whose locations are in `VESTA_TEST_CLOSE` (separated by `|`).
    #[test]
    #[ignore]
    fn close_real_explorer_tabs() {
        let Ok(locs) = std::env::var("VESTA_TEST_CLOSE") else {
            return;
        };
        let keys: Vec<String> = locs.split('|').map(path::key).collect();
        let tabs = com::launch_pool().run_blocking(list_sync).unwrap().unwrap();
        let targets: Vec<ExplorerTarget> = tabs
            .iter()
            .filter(|t| keys.contains(&path::key(&t.folder.location)))
            .map(|t| ExplorerTarget {
                hwnd: t.hwnd,
                location: t.folder.location.clone(),
            })
            .collect();
        println!("closing {targets:?}");
        let left = com::launch_pool()
            .run_blocking(move || close_sync(&targets))
            .unwrap()
            .unwrap();
        println!("left open: {left}");
    }
}
