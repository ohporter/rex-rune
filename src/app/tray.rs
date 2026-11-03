//! The system tray icon: a click raises the window; the menu shows, hides or quits Rex and
//! opens Settings. Rune runs the tray on its own thread, so it answers while the window is
//! hidden. GNOME shows it only with a tray extension (AppIndicator or Tray Icons: Reloaded).
use super::{panel::Intent, workspace::Workspace};
use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

const ICON: &[u8] = include_bytes!("../../resources/icons/32x32/apps/dev.shuv.rex-linux.png");

/// The tray's menu, by item id and label.
pub fn menu() -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", "Show Rex"),
        TrayItem::action("hide", "Hide Rex"),
        TrayItem::action("settings", "Settings…"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit Rex"),
    ]
}

/// Put the Rex icon in the tray. `None` when the icon can't be decoded or there is no
/// session bus; the app works the same without it.
pub fn spawn(handle: AppHandle<Workspace>) -> Option<Tray> {
    let image = image::load_from_memory_with_format(ICON, image::ImageFormat::Png)
        .map_err(|error| eprintln!("rex-linux: tray icon unreadable: {error}"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    let spec = TraySpec::new(
        "dev.shuv.rex-linux",
        "Rex",
        TrayIcon::rgba(width, height, image.into_raw()),
    )
    .tooltip("Rex")
    .menu(menu());
    Tray::new(spec, move |event| on_event(&handle, event))
        .map_err(|error| eprintln!("rex-linux: system tray unavailable: {error}"))
        .ok()
}

fn on_event(handle: &AppHandle<Workspace>, event: TrayEvent) {
    match event {
        TrayEvent::Activate { token } => handle.activate(token.unwrap_or_default()),
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => handle.open(),
            "hide" => handle.hide(),
            "settings" => {
                handle.open();
                handle.update(|s, tx| s.perform(Intent::Settings, tx));
            }
            "quit" => handle.quit(),
            _ => {}
        },
        _ => {}
    }
}
