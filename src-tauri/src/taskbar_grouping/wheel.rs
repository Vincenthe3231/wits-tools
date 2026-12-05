//! Opt-in Windows pointer gesture and the project wheel's native window.

mod input;

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use serde::Serialize;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

use super::{TaskbarState, projects};

pub(crate) const LABEL: &str = "taskbar-wheel";
const SHOW: &str = "taskbar-wheel-show";
const MOVE: &str = "taskbar-wheel-move";
const HIDE: &str = "taskbar-wheel-hide";
const PICK: &str = "taskbar-wheel-pick-windows";
const MAX_SECTORS: usize = 6;
const SECTOR_SEPARATOR: f64 = 1.5;
const DIAMETER: i32 = 344;
const GLOW_MARGIN: i32 = 24;
const WHEEL_SIZE: i32 = DIAMETER + 2 * GLOW_MARGIN;
const PICKER_WIDTH: i32 = 416;
const PICKER_HEIGHT: i32 = 408;

#[derive(Default)]
pub(crate) struct WheelState(Arc<Shared>);

#[derive(Default)]
struct Shared {
    enabled: AtomicBool,
    ready: AtomicBool,
    picking: AtomicBool,
    hooked: AtomicBool,
    cancelled: AtomicU32,
    choice: AtomicU64,
    projects: Mutex<Arc<[Project]>>,
}

#[derive(Clone, Serialize)]
struct Project {
    id: Uuid,
    name: String,
    count: usize,
}

#[derive(Clone, Serialize)]
struct Sector {
    name: String,
    count: usize,
    overflow: bool,
}

struct Layout {
    left: i32,
    top: i32,
    size: i32,
}

struct WorkArea {
    bounds: RECT,
    dpi: i32,
}

fn monitor_dpi(monitor: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> i32 {
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let result = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    if result >= 0 { dpi_x as i32 } else { 96 }
}

fn dpi_at(point: POINT) -> i32 {
    monitor_dpi(unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) })
}

impl WorkArea {
    fn at(anchor: POINT) -> Option<Self> {
        let monitor = unsafe { MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return None;
        }
        Some(Self {
            bounds: info.rcWork,
            dpi: monitor_dpi(monitor),
        })
    }

    fn fit(&self, anchor: POINT, width: i32, height: i32) -> Option<RECT> {
        let RECT {
            left,
            top,
            right,
            bottom,
        } = self.bounds;
        let width = (width * self.dpi / 96).min(right - left);
        let height = (height * self.dpi / 96).min(bottom - top);
        (width > 0 && height > 0).then(|| {
            let left = (anchor.x - width / 2).clamp(left, right - width);
            let top = (anchor.y - height / 2).clamp(top, bottom - height);
            RECT {
                left,
                top,
                right: left + width,
                bottom: top + height,
            }
        })
    }
}

impl Layout {
    fn around(anchor: POINT) -> Option<Self> {
        let area = WorkArea::at(anchor)?;
        let logical_max =
            (area.bounds.right - area.bounds.left).min(area.bounds.bottom - area.bounds.top) * 96
                / area.dpi;
        let size = WHEEL_SIZE.min(logical_max);
        let placement = area.fit(anchor, size, size)?;
        Some(Self {
            left: placement.left,
            top: placement.top,
            size: placement.right - placement.left,
        })
    }

    fn sector(&self, point: POINT, count: usize) -> Option<usize> {
        let center = f64::from(self.size) / 2.0;
        let radius = center * f64::from(DIAMETER) / f64::from(WHEEL_SIZE);
        let x = (f64::from(point.x - self.left) - center) / radius;
        let y = (f64::from(point.y - self.top) - center) / radius;
        if !(0.34..=0.98).contains(&x.hypot(y)) {
            return None;
        }
        let width = 360.0 / count as f64;
        let angle = x.atan2(-y).to_degrees().rem_euclid(360.0);
        let nearest = (angle / width).round();
        if (angle - nearest * width).abs() > (width - SECTOR_SEPARATOR) / 2.0 {
            return None;
        }
        Some(nearest as usize % count)
    }
}

struct Session {
    id: u32,
    anchor: POINT,
    tolerance: i32,
    layout: Layout,
    projects: Arc<[Project]>,
    selected: Option<usize>,
}

impl Session {
    fn count(&self) -> usize {
        self.projects.len().min(MAX_SECTORS)
    }

    fn sectors(&self) -> Vec<Sector> {
        (0..self.count())
            .map(|index| {
                if self.projects.len() > MAX_SECTORS && index == MAX_SECTORS - 1 {
                    return Sector {
                        name: "More projects".to_owned(),
                        count: self.projects.len() - index,
                        overflow: true,
                    };
                }
                let project = &self.projects[index];
                Sector {
                    name: project.name.clone(),
                    count: project.count,
                    overflow: false,
                }
            })
            .collect()
    }

    fn show(&self, app: &AppHandle) {
        let app = app.clone();
        let window_app = app.clone();
        let id = self.id;
        let layout = (self.layout.left, self.layout.top, self.layout.size);
        let payload = serde_json::json!({
            "id": self.id,
            "sectors": self.sectors(),
            "separator": SECTOR_SEPARATOR,
            "inset": 100.0 * f64::from(GLOW_MARGIN) / f64::from(WHEEL_SIZE)
        });
        let _ = app.run_on_main_thread(move || {
            let (left, top, size) = layout;
            let result = (|| {
                let window = window_app
                    .get_webview_window(LABEL)
                    .context("Missing project wheel.")?;
                window.set_position(tauri::PhysicalPosition::new(left, top))?;
                window.set_size(tauri::PhysicalSize::new(size as u32, size as u32))?;
                window_app.emit_to(EventTarget::webview_window(LABEL), SHOW, payload)?;
                window.show()?;
                // Pointer selection can work even when the foreground switch is denied.
                let _ = window.set_focus();
                Ok::<(), anyhow::Error>(())
            })();
            if let Err(error) = result {
                window_app
                    .state::<WheelState>()
                    .0
                    .cancelled
                    .store(id, Relaxed);
                eprintln!("Could not show the project wheel: {error:#}");
            }
        });
    }

    fn update(&mut self, app: &AppHandle, point: POINT) {
        let selected = self.selection_at(point);
        if selected != self.selected {
            self.selected = selected;
            let _ = app.emit_to(
                EventTarget::webview_window(LABEL),
                MOVE,
                serde_json::json!({ "id": self.id, "selected": selected }),
            );
        }
    }

    fn selection_at(&self, point: POINT) -> Option<usize> {
        if (point.x - self.anchor.x).abs() <= self.tolerance
            && (point.y - self.anchor.y).abs() <= self.tolerance
        {
            return None;
        }
        self.layout.sector(point, self.count())
    }

    fn close(self, app: &AppHandle, picked: Option<usize>) {
        let window_app = app.clone();
        let _ = app.run_on_main_thread(move || {
            let _ = window_app.emit_to(EventTarget::webview_window(LABEL), HIDE, self.id);
            let Some(window) = window_app.get_webview_window(LABEL) else {
                return;
            };
            let Some(index) = picked else {
                let _ = window.hide();
                return;
            };
            let (group, overflow) = if self.projects.len() > MAX_SECTORS && index == MAX_SECTORS - 1
            {
                (
                    None,
                    self.projects[index..]
                        .iter()
                        .map(|project| project.id)
                        .collect(),
                )
            } else {
                (Some(self.projects[index].id), Vec::new())
            };
            // Bring the only member forward while the wheel owns foreground focus.
            // If the selection changed or activation failed, offer the picker.
            if let Some(id) = group
                && window_app
                    .state::<TaskbarState>()
                    .activate_only_member(id)
                    .unwrap_or(false)
            {
                let _ = window.hide();
                return;
            }
            let center = POINT {
                x: self.layout.left + self.layout.size / 2,
                y: self.layout.top + self.layout.size / 2,
            };
            let Some(placement) = WorkArea::at(self.anchor)
                .and_then(|area| area.fit(center, PICKER_WIDTH, PICKER_HEIGHT))
            else {
                let _ = window.hide();
                return;
            };
            let state = window_app.state::<WheelState>();
            state.0.picking.store(true, Relaxed);
            let result = (|| -> Result<()> {
                let RECT {
                    left,
                    top,
                    right,
                    bottom,
                } = placement;
                window.set_position(tauri::PhysicalPosition::new(left, top))?;
                window.set_size(tauri::PhysicalSize::new(
                    (right - left) as u32,
                    (bottom - top) as u32,
                ))?;
                window_app.emit_to(
                    EventTarget::webview_window(LABEL),
                    PICK,
                    serde_json::json!({ "groupId": group, "overflow": overflow }),
                )?;
                Ok(())
            })();
            if let Err(error) = result {
                state.0.picking.store(false, Relaxed);
                let _ = window.hide();
                eprintln!("Could not open the desktop member picker: {error:#}");
            }
        });
    }
}

fn preference(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_local_data_dir()?
        .join("taskbar-wheel.enabled"))
}

pub(super) fn refresh(app: &AppHandle) -> Result<()> {
    let wheel = app.state::<WheelState>();
    if !wheel.0.enabled.load(Relaxed) {
        return Ok(());
    }
    let counts = app.state::<TaskbarState>().wheel_counts()?;
    let mut eligible = Vec::new();
    if !counts.is_empty() {
        let directory = app.path().app_local_data_dir()?;
        for project in projects::load(&directory)? {
            if let Some(&count) = counts.get(&project.id) {
                eligible.push(Project {
                    id: project.id,
                    name: project.name,
                    count,
                });
            }
        }
        eligible.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    }
    *wheel
        .0
        .projects
        .lock()
        .map_err(|_| anyhow::anyhow!("Project wheel is unavailable."))? = eligible.into();
    Ok(())
}

fn enable(app: &AppHandle) -> Result<()> {
    let state = app.state::<WheelState>();
    if app.get_webview_window(LABEL).is_none() {
        state.0.ready.store(false, Relaxed);
        let window = WebviewWindowBuilder::new(
            app,
            LABEL,
            WebviewUrl::App("index.html?taskbar-wheel".into()),
        )
        .title("Project wheel")
        .inner_size(f64::from(WHEEL_SIZE), f64::from(WHEEL_SIZE))
        .visible(false)
        .focused(false)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .build()
        .context("Could not create the project wheel.")?;
        let shared = state.0.clone();
        window.on_window_event(move |event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                shared.ready.store(false, Relaxed);
                shared.picking.store(false, Relaxed);
            }
        });
    }
    if !state.0.hooked.load(Relaxed) {
        input::start(app.clone(), state.0.clone())?;
    }
    state.0.enabled.store(true, Relaxed);
    Ok(())
}

pub(crate) fn init(app: &AppHandle) {
    let result = preference(app).and_then(|path| {
        if path.try_exists()? {
            enable(app)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("Could not start the project wheel: {error:#}");
    }
}

#[tauri::command]
pub(crate) async fn taskbar_wheel_setting(
    app: AppHandle,
    enabled: Option<bool>,
) -> Result<bool, String> {
    if let Some(enabled) = enabled {
        let (send, receive) = tokio::sync::oneshot::channel();
        let main_app = app.clone();
        app.run_on_main_thread(move || {
            let result = (|| {
                let path = preference(&main_app)?;
                let state = main_app.state::<WheelState>();
                if enabled {
                    enable(&main_app)?;
                    let saved =
                        fs::create_dir_all(path.parent().context("Missing app data directory.")?)
                            .and_then(|()| fs::write(path, []));
                    if let Err(error) = saved {
                        state.0.enabled.store(false, Relaxed);
                        return Err(error.into());
                    }
                } else {
                    match fs::remove_file(path) {
                        Ok(()) => {}
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        Err(error) => return Err(error.into()),
                    }
                    state.0.enabled.store(false, Relaxed);
                }
                Ok(())
            })();
            let _ = send.send(result);
        })
        .map_err(|error| error.to_string())?;
        receive
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error: anyhow::Error| error.to_string())?;
    }
    Ok(app.state::<WheelState>().0.enabled.load(Relaxed))
}

#[tauri::command]
pub(crate) fn taskbar_wheel_ready(state: tauri::State<'_, WheelState>) {
    state.0.ready.store(true, Relaxed);
}

#[tauri::command]
pub(crate) fn taskbar_wheel_cancel(state: tauri::State<'_, WheelState>, id: u32) {
    state.0.cancelled.store(id, Relaxed);
}

#[tauri::command]
pub(crate) async fn taskbar_wheel_dismiss(app: AppHandle) -> Result<(), String> {
    if app.state::<WheelState>().0.picking.swap(false, Relaxed)
        && let Some(window) = app.get_webview_window(LABEL)
    {
        window.hide().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn taskbar_wheel_choose(state: tauri::State<'_, WheelState>, id: u32, index: u32) {
    state
        .0
        .choice
        .store((u64::from(id) << 32) | u64::from(index), Relaxed);
}
