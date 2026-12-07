//! Pure-Rust Native Shell UI for H-OpenConnect.
//!
//! Renders directly on `nsh-core` with zero JS/QuickJS, shader, or `nsh-base`
//! component bundle overhead. Communicates with the HarmonyOS embedding host
//! (`HOpenHostServices.ets`) via `nsh_core`'s typed `host_call` / `on_host_event`
//! channel (`core.*` and `platform.*`).

pub mod app;
pub mod client;
pub mod desktop_nav;
pub mod layout;
pub mod locale;
pub mod model;
pub mod pages;
pub mod ui;

use nsh_core::element::{Component, NoEvent, Registry, Root, Scope, desktop};
use nsh_core::platform::Idiom;
use nsh_core::prelude::{Appearance, IntoElement, idiom, os};

/// Declared capabilities mirroring the app's host permissions.
pub const CAPABILITIES_JSON: &str = r#"{
  "application": true,
  "windows": true,
  "clipboard": true,
  "statusBar": true,
  "openUrl": {
    "schemes": ["https", "http"]
  },
  "host": ["core.*", "platform.*"]
}"#;

/// Main window configuration for desktop/2-in-1 hosts.
pub const MAIN_WINDOW_JSON: &str = r#"{
  "title": "H-OpenConnect",
  "titleBar": {
    "style": "hidden",
    "height": 48
  }
}"#;

/// Top-level root wrapper: on desktop OS hosts (such as HarmonyOS 2-in-1 / PC,
/// where `os().is_desktop()` is true) it declares the main window; on mobile
/// and tablet hosts it renders `HOpenConnectRoot` directly as the screen.
pub struct WindowedAppRoot;

impl Component for WindowedAppRoot {
    type Props = ();
    type Event = NoEvent;

    fn view(_: (), _: Scope<Self::Event>) -> impl IntoElement {
        if os().is_desktop() && idiom() != Idiom::Terminal {
            desktop::window()
                .id("main")
                .title("H-OpenConnect")
                .content(|| app::HOpenConnectRoot::element(()))
                .into_element()
        } else {
            app::HOpenConnectRoot::element(()).into_element()
        }
    }
}

/// Returns an empty UI set list: all views are native Rust `nsh-core` elements,
/// allowing release LTO to dead-strip `nsh-base` components completely.
pub fn ui_sets() -> Vec<Registry> {
    Vec::new()
}

/// Root NSH application entry point linked into `libnsh_platform_harmonyos.so`
/// and driven directly by `NshSurface.runApp()` (or `nsh_testing::Headless`).
pub fn root() -> Root {
    Root::of::<WindowedAppRoot>()
        .app_id("com.harmonycontrib.hopenconnect")
        .appearance(Appearance::System)
        .capabilities_json(CAPABILITIES_JSON)
        .main_window_json(MAIN_WINDOW_JSON)
}
