#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use serde::Deserialize;
use tauri::{
    App, AppHandle, LogicalSize, Manager, PhysicalPosition, State, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
    ipc::CapabilityBuilder,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::{PermissionKind, PermissionResponse},
};
use tauri_plugin_notification::NotificationExt;

const WEB_URL: &str = match option_env!("SCHENARY_WEB_URL") {
    Some(url) => url,
    None => "http://localhost:3000",
};
const ISLAND: &str = "island";
const TOP_GAP: f64 = 8.0;
const RETRY_AFTER: Duration = Duration::from_secs(20);

type BoxError = Box<dyn std::error::Error>;

#[derive(Default)]
struct Ready(AtomicBool);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Tucked,
    Idle,
    Compose,
    Open,
    Agenda,
    Answer,
    Choices,
    Login,
}

impl Shape {
    fn size(self) -> LogicalSize<f64> {
        match self {
            Self::Tucked => LogicalSize::new(72.0, 24.0),
            Self::Idle => LogicalSize::new(320.0, 44.0),
            Self::Compose => LogicalSize::new(380.0, 124.0),
            Self::Open => LogicalSize::new(380.0, 180.0),
            Self::Agenda => LogicalSize::new(380.0, 380.0),
            Self::Answer => LogicalSize::new(380.0, 164.0),
            Self::Choices => LogicalSize::new(380.0, 240.0),
            Self::Login => LogicalSize::new(400.0, 440.0),
        }
    }

    fn top_gap(self) -> f64 {
        match self {
            Self::Tucked => 0.0,
            _ => TOP_GAP,
        }
    }
}

#[tauri::command]
fn shape(window: WebviewWindow, ready: State<Ready>, shape: Shape) -> tauri::Result<()> {
    place(&window, shape)?;
    if !ready.0.swap(true, Ordering::Relaxed) {
        window.show()?;
    }
    Ok(())
}

#[tauri::command]
fn remind(app: AppHandle, title: String, body: String) -> Result<(), String> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|cause| cause.to_string())
}

fn place(window: &WebviewWindow, shape: Shape) -> tauri::Result<()> {
    let size = shape.size();
    window.set_size(size)?;
    if let Some(monitor) = window.primary_monitor()? {
        let scale = monitor.scale_factor();
        let left = (f64::from(monitor.size().width) - size.width * scale) / 2.0;
        let corner = monitor.position();
        window.set_position(PhysicalPosition::new(
            f64::from(corner.x) + left,
            f64::from(corner.y) + shape.top_gap() * scale,
        ))?;
    }
    Ok(())
}

fn toggle(app: &AppHandle) {
    if !app.state::<Ready>().0.load(Ordering::Relaxed) {
        return;
    }
    if let Some(window) = app.get_webview_window(ISLAND) {
        if window.is_visible().unwrap_or(false) {
            window.hide().ok();
        } else {
            window.show().ok();
        }
    }
}

fn open_island(app: &App) -> Result<(), BoxError> {
    let url = Url::parse(WEB_URL)?.join("/island")?;
    app.add_capability(
        CapabilityBuilder::new(ISLAND)
            .local(false)
            .remote(url.join("/*")?.to_string())
            .window(ISLAND)
            .permission("allow-shape")
            .permission("allow-remind"),
    )?;
    let allowed = url.clone();
    let size = Shape::Idle.size();
    let window = WebviewWindowBuilder::new(app, ISLAND, WebviewUrl::External(url.clone()))
        .title("Schenary")
        .inner_size(size.width, size.height)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .on_navigation(move |target| *target == allowed)
        .build()?;
    let app = app.handle().clone();
    thread::spawn(move || {
        loop {
            thread::sleep(RETRY_AFTER);
            if app.state::<Ready>().0.load(Ordering::Relaxed) {
                break;
            }
            window.navigate(url.clone()).ok();
        }
    });
    Ok(())
}

fn add_tray(app: &App) -> Result<(), BoxError> {
    let toggle_item = MenuItem::with_id(
        app,
        "toggle",
        "Tampilkan atau sembunyikan",
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
    let icon = app.default_window_icon().ok_or("ikon tidak ada")?.clone();
    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Schenary")
        .menu(&Menu::with_items(app, &[&toggle_item, &quit_item])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => toggle(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_notification::init())
        .manage(Ready::default())
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Microphone => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .invoke_handler(tauri::generate_handler![shape, remind])
        .setup(|app| {
            open_island(app)?;
            add_tray(app)
        })
        .run(tauri::generate_context!())
}
