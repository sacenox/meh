#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod chips;
mod code_boxes;
mod composer;
#[cfg(all(debug_assertions, target_os = "macos"))]
mod dock;
mod door;
mod edge;
mod emblem;
mod engraving;
mod escape;
mod face;
mod fence;
#[cfg(debug_assertions)]
mod gallery;
mod groups;
mod hub;
mod icons;
mod jump;
mod keys;
mod large;
mod launching;
mod leaving;
mod logos;
mod look;
mod motion;
mod names;
mod notifications;
mod over;
mod packages;
mod page;
mod panel;
mod peek;
mod pickers;
mod places;
mod preview;
mod relief;
mod rows;
mod saving;
mod screen;
mod settings;
mod setup;
mod shell;
mod sidebar;
mod skill_dialog;
mod speech;
mod terminal;
mod tips;
mod titlebar;
mod toasts;
#[cfg(not(target_os = "macos"))]
mod tray;
mod ui;
mod unsent;
mod update_ring;
mod updates;
mod web;
mod zoom;

use gpui_kit::*;
use meh_client::{
    look::Theme,
    mock::{Pacing, Scenario},
    sidebar::Page,
};
use meh_desktop::{claim::Openings, prefs::Folder};

actions!(
    meh,
    [
        NewThread,
        Jump,
        OpenSettings,
        ToggleSidebar,
        Back,
        Forward,
        Dismiss,
        NextWaiting,
        NextThread,
        PreviousThread,
        ToggleTerminal,
        ShowKeys,
        ZoomIn,
        ZoomOut,
        ActualSize,
        CloseWindow,
        Quit,
        Up,
        Down,
        GoIn,
        GoOut,
        Confirm,
        Complete,
        Talk
    ]
);

#[derive(Clone, PartialEq, Action)]
#[action(namespace = meh, no_json)]
pub struct Pick(pub char);

fn menus() -> Vec<Menu> {
    let item = |name: &'static str, action: Box<dyn Action>| MenuItem::Action {
        name: name.into(),
        action,
        os_action: None,
        checked: false,
        disabled: false,
    };
    let edit = |name: &'static str, action: Box<dyn Action>, os| MenuItem::Action {
        name: name.into(),
        action,
        os_action: Some(os),
        checked: false,
        disabled: false,
    };
    use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    vec![
        Menu::new("meh").items([
            item("Settings…", Box::new(OpenSettings)),
            MenuItem::Separator,
            item("Quit meh", Box::new(Quit)),
        ]),
        Menu::new("Thread").items([
            item("New thread", Box::new(NewThread)),
            item("Jump to anything", Box::new(Jump)),
            item(
                "Next thread that needs you, or is unread",
                Box::new(NextWaiting),
            ),
            item("Next thread", Box::new(NextThread)),
            item("Previous thread", Box::new(PreviousThread)),
            MenuItem::Separator,
            item("Close window", Box::new(CloseWindow)),
        ]),
        Menu::new("Edit").items([
            edit("Undo", Box::new(Undo), OsAction::Undo),
            edit("Redo", Box::new(Redo), OsAction::Redo),
            MenuItem::Separator,
            edit("Cut", Box::new(Cut), OsAction::Cut),
            edit("Copy", Box::new(Copy), OsAction::Copy),
            edit("Paste", Box::new(Paste), OsAction::Paste),
            edit("Select all", Box::new(SelectAll), OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            item("Show or hide the sidebar", Box::new(ToggleSidebar)),
            item("Show or hide the terminal", Box::new(ToggleTerminal)),
            MenuItem::Separator,
            item("Zoom in", Box::new(ZoomIn)),
            item("Zoom out", Box::new(ZoomOut)),
            item("Actual size", Box::new(ActualSize)),
            MenuItem::Separator,
            item("Back", Box::new(Back)),
            item("Forward", Box::new(Forward)),
            MenuItem::Separator,
            item("Keyboard shortcuts", Box::new(ShowKeys)),
        ]),
    ]
}

fn parse_mock() -> Option<(hub::MockLaunch, Option<shell::At>)> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let value = |flag: &str| {
        args.windows(2)
            .find_map(|pair| (pair[0] == flag).then(|| pair[1].clone()))
    };
    let scenario_arg = value("--scenario");
    let link_scenario = args
        .iter()
        .find_map(|arg| meh_client::mock::parse_link(arg));
    if !has("--mock") && !has("--demo") && scenario_arg.is_none() && link_scenario.is_none() {
        return None;
    }
    let scenario = scenario_arg
        .as_deref()
        .map(|name| {
            name.parse::<Scenario>().unwrap_or_else(|_| {
                let all: Vec<_> = Scenario::ALL.into_iter().map(Scenario::name).collect();
                eprintln!(
                    "unknown --scenario {name:?}. Choose one of: {}",
                    all.join(", ")
                );
                std::process::exit(2);
            })
        })
        .or(link_scenario)
        .unwrap_or_default();
    let pacing = if has("--instant") {
        Pacing::Instant
    } else {
        Pacing::Interactive
    };
    let theme = value("--theme")
        .and_then(|name| serde_json::from_value::<Theme>(serde_json::Value::String(name)).ok());
    let size = value("--size").and_then(|raw| {
        let (w, h) = raw.split_once('x')?;
        Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])
    });
    let at = value("--at").and_then(|name| match name.as_str() {
        "notifications" => Some(shell::At::Notifications),
        "new" => Some(shell::At::New(None)),
        "settings" | "general" => Some(shell::At::Settings(Page::General)),
        "devices" => Some(shell::At::Settings(Page::Devices)),
        "profiles" => Some(shell::At::Settings(Page::Profiles)),
        "projects" => Some(shell::At::Settings(Page::Projects)),
        "connectors" => Some(shell::At::Settings(Page::Connectors)),
        "skills" => Some(shell::At::Settings(Page::Skills)),
        "extensions" => Some(shell::At::Settings(Page::Extensions)),
        "advanced" => Some(shell::At::Settings(Page::Advanced)),
        _ => None,
    });
    Some((
        hub::MockLaunch {
            scenario,
            pacing,
            theme,
            size,
        },
        at,
    ))
}

fn start(
    openings: Option<Openings>,
    zoom: zoom::Zoom,
    launching: launching::Launching,
    cx: &mut App,
) -> anyhow::Result<()> {
    gpui_kit::init(cx);
    look::load_fonts(cx)?;
    #[cfg(all(debug_assertions, target_os = "macos"))]
    dock::show_own_icon();
    #[cfg(debug_assertions)]
    {
        let asked = |flag: &str| std::env::args().any(|argument| argument == flag);
        if asked("--slow") {
            cx.set_global(motion::Pace(motion::SLOWER));
        }
        if asked("--gallery") {
            gallery::open(cx);
            cx.activate(true);
            return Ok(());
        }
    }
    web::start(cx)?;
    cx.bind_keys(keys::bindings());
    let (hub, initial_at) = match parse_mock() {
        Some((launch, at)) => (hub::Hub::start_mock(launch, cx)?, at),
        None => (hub::Hub::start(cx)?, None),
    };
    look::apply(hub.read(cx).theme(), cx);
    let prefs = hub.read(cx).prefs.clone();
    zoom::start(zoom, prefs.zoom, cx);
    cx.set_reduce_motion(prefs.system_less_motion);
    cx.on_action(|_: &Quit, cx| leaving::quit(cx));
    cx.set_menus(menus());
    cx.on_system_notification_response(|response, cx| {
        let tag = notifications::Tag::read(&response.tag);
        if let (Some(notifications::Tag::Door(device)), Some(action)) = (tag, &response.action_id) {
            let hub = hub::hub(cx);
            if action == hub::NOT_MINE {
                return hub.update(cx, |hub, _| hub.turn_away(device));
            }
            hub.update(cx, |hub, cx| hub.approve(device, cx));
        }
        if let Some(notifications::Tag::SignIn(to)) = tag {
            hub::hub(cx).update(cx, |hub, cx| {
                hub.signs_in_to = Some(to);
                cx.notify();
            });
        }
        shell::come_back(tag.and_then(notifications::Tag::opens), cx);
    });
    follow_openings(openings, cx);
    #[cfg(not(target_os = "macos"))]
    if !hub.read(cx).is_mock() {
        tray::start(&hub, cx);
    }
    let last = hub.clone();
    cx.on_app_quit(move |cx| {
        last.update(cx, |hub, cx| {
            hub.save(cx);
            hub.finish_keeping();
            hub.update_while_quitting();
        });
        async {}
    })
    .detach();
    cx.set_global(shell::Launch(Some(launching)));
    shell::Shell::open(initial_at, cx);
    cx.activate(true);
    Ok(())
}

fn follow_openings(openings: Option<Openings>, cx: &mut App) {
    let Some(mut openings) = openings else {
        return;
    };
    cx.spawn(async move |cx| {
        while let Some(opening) = openings.next().await {
            cx.update(|cx| shell::come_back(None, cx));
            opening.answer();
        }
    })
    .detach();
}

#[cfg(target_os = "macos")]
fn only_one() -> Option<Option<Openings>> {
    Some(None)
}

#[cfg(not(target_os = "macos"))]
fn only_one() -> Option<Option<Openings>> {
    use meh_desktop::claim::{Claim, claim};
    if parse_mock().is_some() {
        return Some(None);
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|argument| argument == "--gallery") {
        return Some(None);
    }
    #[cfg(windows)]
    let_another_come_to_the_front();
    match claim(&Folder::usual()) {
        Ok(Claim::First(openings)) => Some(Some(openings)),
        Ok(Claim::AlreadyOpen) => None,
        Err(error) => {
            tracing::warn!("exception.message" = %error, "couldn't tell if meh is open already");
            Some(None)
        }
    }
}

#[cfg(windows)]
fn let_another_come_to_the_front() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

#[cfg(target_os = "linux")]
fn in_wsl() -> bool {
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    kernel.to_lowercase().contains("microsoft")
}

#[cfg(target_os = "linux")]
fn has_x11_display(display: Option<&std::ffi::OsStr>) -> bool {
    display.is_some_and(|value| !value.is_empty())
}

#[cfg(target_os = "linux")]
fn gdk_scale_factor(gdk_scale: Option<&str>, gdk_dpi_scale: Option<&str>) -> Option<f32> {
    let scale = gdk_scale?.trim().parse::<f32>().ok()?;
    if !scale.is_finite() || scale <= 1.0 {
        return None;
    }
    let dpi = gdk_dpi_scale
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0);
    let combined = scale * dpi;
    (combined.is_finite() && combined > 0.0).then_some(combined)
}

#[cfg(target_os = "linux")]
fn configure_linux_environment() {
    if !has_x11_display(std::env::var_os("DISPLAY").as_deref()) {
        eprintln!("meh needs an X11 or XWayland display (DISPLAY is not set).");
        std::process::exit(1);
    }
    unsafe {
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::set_var("GDK_BACKEND", "x11");
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        if in_wsl() && std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
        if std::env::var_os("GPUI_X11_SCALE_FACTOR").is_none()
            && let Some(scale) = gdk_scale_factor(
                std::env::var("GDK_SCALE").ok().as_deref(),
                std::env::var("GDK_DPI_SCALE").ok().as_deref(),
            )
        {
            std::env::set_var("GPUI_X11_SCALE_FACTOR", scale.to_string());
        }
    }
}

fn main() {
    if let Some(answered) = meh_desktop::ssh::answer_ssh() {
        std::process::exit(i32::from(!answered));
    }
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("meh {}", meh_link::release::VERSION);
        return;
    }
    #[cfg(target_os = "linux")]
    configure_linux_environment();
    #[cfg(windows)]
    fence::folder::tidy();
    #[cfg(windows)]
    if let Some(home) = std::env::home_dir() {
        let _ = std::env::set_current_dir(home);
    }
    let is_mock = parse_mock().is_some();
    let telemetry = (!is_mock).then(|| meh_telemetry::start("meh-app"));
    let Some(openings) = only_one() else {
        eprintln!("meh is open already. Quit it first to run this one.");
        return;
    };
    if !is_mock && let Ok(prefs) = Folder::usual().load() {
        prefs.diagnostics.apply(prefs.install);
    }
    let launching = launching::Launching::start();
    let zoom = zoom::Zoom::default();
    let app = zoom.application().with_assets(logos::Assets);
    app.on_reopen(|cx| shell::come_back(None, cx));
    app.run(|cx| {
        if let Err(error) = start(openings, zoom, launching, cx) {
            let _kind = meh_telemetry::kind_of(error.root_cause());
            tracing::error!("exception.message" = format!("{error:#}"), "couldn't start");
            cx.quit();
        }
    });
    drop(telemetry);
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{gdk_scale_factor, has_x11_display};
    use std::{ffi::OsStr, prelude::v1::test};

    #[test]
    fn x11_display_must_be_set_and_non_empty() {
        assert!(!has_x11_display(None));
        assert!(!has_x11_display(Some(OsStr::new(""))));
        assert!(has_x11_display(Some(OsStr::new(":0"))));
    }

    #[test]
    fn gdk_scale_only_overrides_when_above_one() {
        assert_eq!(gdk_scale_factor(None, None), None);
        assert_eq!(gdk_scale_factor(Some("1"), None), None);
        assert_eq!(gdk_scale_factor(Some("0"), None), None);
        assert_eq!(gdk_scale_factor(Some("2"), None), Some(2.0));
        assert_eq!(gdk_scale_factor(Some("2"), Some("0.75")), Some(1.5));
        assert_eq!(gdk_scale_factor(Some("2"), Some("bad")), Some(2.0));
    }
}
