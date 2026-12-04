//! Connects the native Windows tray menu to workspace close and taskbar recovery.

use anyhow::{Context, Result};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, EventTarget, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use super::{RECOVERY_DIRECTORY, TaskbarState, restore_all_with_fallback};

const TRAY_ID: &str = "taskbar-groups";
const OPEN: &str = "taskbar-tray-open";
const PICK_WINDOWS: &str = "taskbar-tray-pick-windows";
const RESTORE: &str = "taskbar-tray-restore";
const QUIT: &str = "taskbar-tray-quit";
const QUIT_REQUESTED: &str = "taskbar-quit-requested";

// Build the native menu with the application icon and standard Windows input.
pub(super) fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Open WITS Tools", true, None::<&str>)?;
    let pick = MenuItem::with_id(
        app,
        PICK_WINDOWS,
        "Switch project windows",
        true,
        None::<&str>,
    )?;
    let restore = MenuItem::with_id(
        app,
        RESTORE,
        "Restore all taskbar buttons",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pick, &restore, &separator, &quit])?;
    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("WITS Tools")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => reopen(app),
            PICK_WINDOWS => {
                if show_picker(app).is_err() {
                    show_error(app, "Could not open the project window picker.");
                }
            }
            RESTORE => run_tray_action(app, false),
            QUIT => request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                reopen(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn show_picker(app: &AppHandle) -> Result<()> {
    show_workspace(app)?;
    app.emit_to(
        EventTarget::webview_window("main"),
        "taskbar-tray-pick-windows",
        (),
    )?;
    Ok(())
}

fn show_workspace(app: &AppHandle) -> Result<()> {
    let window = app
        .get_webview_window("main")
        .context("The WITS Tools window is unavailable.")?;
    window.show()?;
    window.unminimize()?;
    window.set_focus()?;
    Ok(())
}

fn reopen(app: &AppHandle) {
    if show_workspace(app).is_err() {
        show_error(app, "Could not open the WITS Tools window.");
    }
}

// An open workspace runs its save and close prompts. A hidden workspace has
// already passed those prompts, so Quit can proceed directly in Rust.
fn request_quit(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        run_tray_action(app, true);
        return;
    };
    match window.is_visible() {
        Ok(false) => run_tray_action(app, true),
        Ok(true) => {
            let _ = show_workspace(app);
            if app.emit_to("main", QUIT_REQUESTED, ()).is_err() {
                show_error(app, "Could not ask the WITS Tools window to quit.");
            }
        }
        Err(_) => show_error(
            app,
            "Could not determine whether the WITS Tools window is open.",
        ),
    }
}

// Do Shell work off the tray event thread. If restoration fails, leave the
// process and tray available so the user can retry.
fn run_tray_action(app: &AppHandle, quit: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = if quit {
            finish_close(&app, true)
        } else {
            restore_all_with_fallback(&app)
        };
        if result.is_err() {
            show_error(
                &app,
                "Could not restore every taskbar button. Try Restore all taskbar buttons again.",
            );
        }
    });
}

fn restore_all(app: &AppHandle) -> Result<()> {
    let directory = app.path().app_local_data_dir()?.join(RECOVERY_DIRECTORY);
    app.state::<TaskbarState>().restore(None, &directory, None)
}

// Called after authorization for a visible workspace. Only hide when a tray
// icon can reopen the window and there are still active taskbar groups.
pub(super) fn finish_close(app: &AppHandle, quit: bool) -> Result<()> {
    let state = app.state::<TaskbarState>();
    if !quit && app.tray_by_id(TRAY_ID).is_some() && state.has_active_groups()? {
        let window = app
            .get_webview_window("main")
            .context("The WITS Tools window is unavailable.")?;
        window.hide()?;
        return Ok(());
    }
    if state.begin_exit() {
        if let Err(error) = restore_all(app) {
            state.cancel_exit();
            return Err(error);
        }
        app.exit(0);
    }
    Ok(())
}

fn show_error(app: &AppHandle, message: &str) {
    app.dialog()
        .message(message)
        .title("WITS Tools")
        .kind(MessageDialogKind::Error)
        .show(|_| {});
}
