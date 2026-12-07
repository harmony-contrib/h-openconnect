use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::client::CoreClient;
use crate::desktop_nav::{DESKTOP_PRIMARY, DESKTOP_SETTINGS, desktop_navigation};
use crate::model::{ConnectionLifecycle, ImportedQrData, ThemePreference};
use crate::pages::auth_challenge::auth_challenge_overlay;
use crate::pages::home::home_page;
use crate::pages::logs::logs_page;
use crate::pages::profile_editor::profile_editor_page;
use crate::pages::profiles::profiles_page;
use crate::pages::settings::{
    about_page, language_settings_page, privacy_page, settings_page, theme_settings_page,
};
use crate::pages::statistics::statistics_page;
use crate::ui::context::{AppContext, ConfirmRequest, Page, Route};
use crate::ui::controls::{
    ActionProps, ActionTone, TabOption, action_button, confirm_dialog_overlay, icon_button,
    segmented_tabs, toast_viewport,
};
use crate::ui::icons::{IconName, icon_with_stroke};
use crate::ui::surface::{badge, loading_view};
use crate::ui::tokens::{Palette, StatusTone, chrome, font_lg, font_md, spacing};

const PHONE_PRIMARY: [(Page, &str, &str, IconName); 4] = [
    (Page::Home, "概览", "Overview", IconName::ShieldCheck),
    (Page::Profiles, "配置", "Connections", IconName::Server),
    (Page::Statistics, "统计", "Statistics", IconName::Activity),
    (Page::Settings, "设置", "Settings", IconName::Settings),
];

fn sidebar_status(lifecycle: ConnectionLifecycle, is_zh: bool) -> (&'static str, StatusTone) {
    match lifecycle {
        ConnectionLifecycle::Connected => (
            if is_zh { "已连接" } else { "Connected" },
            StatusTone::Success,
        ),
        ConnectionLifecycle::Reconnecting => (
            if is_zh { "重连中" } else { "Reconnecting" },
            StatusTone::Warning,
        ),
        ConnectionLifecycle::Connecting => (
            if is_zh { "正在连接" } else { "Connecting" },
            StatusTone::Info,
        ),
        ConnectionLifecycle::Authenticating => (
            if is_zh {
                "正在验证"
            } else {
                "Authenticating"
            },
            StatusTone::Info,
        ),
        ConnectionLifecycle::Establishing => (
            if is_zh {
                "正在建立"
            } else {
                "Establishing"
            },
            StatusTone::Info,
        ),
        ConnectionLifecycle::Disconnecting => (
            if is_zh {
                "正在断开"
            } else {
                "Disconnecting"
            },
            StatusTone::Warning,
        ),
        ConnectionLifecycle::Failed => (
            if is_zh { "连接失败" } else { "Failed" },
            StatusTone::Danger,
        ),
        ConnectionLifecycle::Disconnected => {
            (if is_zh { "未连接" } else { "Idle" }, StatusTone::Neutral)
        }
    }
}

fn render_route_body(route: &Route) -> AnyElement {
    match route.page {
        Page::Home => home_page(),
        Page::Profiles => profiles_page(),
        Page::ProfileEditor => profile_editor_page(route.query.clone()),
        Page::Statistics => statistics_page(),
        Page::Logs => logs_page(),
        Page::Settings => settings_page(),
        Page::Theme => theme_settings_page(),
        Page::Language => language_settings_page(),
        Page::About => about_page(),
        Page::Privacy => privacy_page(),
    }
}

#[component]
pub fn HOpenConnectRoot(_cx: Scope<NoEvent>) -> impl IntoElement {
    let client = CoreClient::new();
    let app = AppContext::new(client.clone());
    provide_context(app.clone());

    // Bridge error / warning / notice signals to toast notifications.
    {
        let app_e = app.clone();
        let err_sig = client.error_signal();
        let last_seq = signal(0u64);
        effect(move || {
            let (seq, msg) = err_sig.get();
            if seq != last_seq.get_untracked() && !msg.is_empty() {
                last_seq.set(seq);
                untracked(|| app_e.publish_toast(msg, StatusTone::Danger));
            }
        });
    }
    {
        let app_w = app.clone();
        let warn_sig = client.warning_signal();
        let last_seq = signal(0u64);
        effect(move || {
            let (seq, msg) = warn_sig.get();
            if seq != last_seq.get_untracked() && !msg.is_empty() {
                last_seq.set(seq);
                untracked(|| app_w.publish_toast(msg, StatusTone::Warning));
            }
        });
    }
    {
        let app_n = app.clone();
        let notice_sig = client.notice_signal();
        let last_seq = signal(0u64);
        effect(move || {
            let (seq, msg) = notice_sig.get();
            if seq != last_seq.get_untracked() && !msg.is_empty() {
                last_seq.set(seq);
                untracked(|| app_n.publish_toast(msg, StatusTone::Info));
            }
        });
    }

    // Sync light/dark/system theme preference into NSH's color scheme.
    {
        let client_theme = client.clone();
        effect(move || {
            let appearance = match client_theme.preferences().theme {
                ThemePreference::System => Appearance::System,
                ThemePreference::Light => Appearance::Light,
                ThemePreference::Dark => Appearance::Dark,
            };
            set_color_scheme(appearance);
        });
    }

    // Keep runtime domain subscriptions scoped to the active page.
    {
        let app_sub = app.clone();
        effect(move || {
            let page = app_sub.current_page();
            untracked(|| {
                app_sub.client().set_interests(page.domains());
            });
        });
    }

    // System back button handling.
    {
        let app_back = app.clone();
        on_back_press(move || {
            if app_back.overlays_count() > 0 {
                return false;
            }
            if app_back.stack_depth() > 1 {
                app_back.back();
                return true;
            }
            if app_back.current_page() != Page::Home {
                app_back.switch_workspace(Page::Home);
                return true;
            }
            false
        });
    }

    // Desktop keyboard shortcuts.
    if is_desktop() {
        for dest in DESKTOP_PRIMARY.into_iter().chain([DESKTOP_SETTINGS]) {
            let app_k = app.clone();
            on_key(dest.keybinding, move |_| {
                if app_k.overlays_count() == 0 {
                    app_k.switch_workspace(dest.page);
                }
            });
        }
        {
            let app_k = app.clone();
            on_key("mod+b", move |_| {
                if app_k.overlays_count() == 0 {
                    app_k.toggle_sidebar();
                }
            });
        }
        {
            let app_k = app.clone();
            on_key("mod+n", move |_| {
                if app_k.overlays_count() == 0 && app_k.current_page() != Page::ProfileEditor {
                    app_k.open_profile_editor(None);
                }
            });
        }
        {
            let app_k = app.clone();
            on_key("mod+r", move |_| {
                if app_k.overlays_count() == 0 && app_k.current_page() != Page::ProfileEditor {
                    app_k
                        .client()
                        .refresh_domains(app_k.current_page().domains());
                }
            });
        }
    }

    let app_shell = app.clone();
    let app_body = app.clone();
    let app_bottom = app.clone();

    view()
        .test_id("app-root")
        .flex_1()
        .flex_row()
        .bg(Palette::BACKGROUND)
        .pt(move || px(if is_desktop() { 0.0 } else { safe_area().top.0 }))
        .pl(move || px(safe_area().left.0))
        .pr(move || px(safe_area().right.0))
        .pb(move || {
            let show_bottom = !app.layout().sidebar && app.stack_depth() == 1;
            px(if show_bottom {
                0.0
            } else {
                safe_area().bottom.0
            })
        })
        // Desktop / Pad sidebar
        .child(dynamic(move || {
            let layout = app_shell.layout();
            if !layout.sidebar {
                return None;
            }
            let page = app_shell.current_page();
            let lifecycle = app_shell
                .client()
                .status()
                .map(|s| s.lifecycle)
                .unwrap_or(ConnectionLifecycle::Disconnected);
            let (s_label, s_tone) = sidebar_status(lifecycle, app_shell.is_zh());
            let version = app_shell
                .client()
                .about()
                .map(|a| a.app_version)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "2.0.1".to_owned());
            Some(desktop_navigation(
                page,
                version,
                s_label.to_owned(),
                s_tone,
                layout.expanded,
            ))
        }))
        // Main column (header + optional settings bar + route content + mobile bottom bar)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .bg(Palette::BACKGROUND)
                // Top header / toolbar
                .child(dynamic({
                    let app_hdr = app_body.clone();
                    move || {
                        let layout = app_hdr.layout();
                        let wide = layout.sidebar;
                        let route = app_hdr.current_route();
                        let page = route.page;
                        let show_back = app_hdr.stack_depth() > 1;
                        let desktop = is_desktop();

                        let title = if wide && page.is_settings_section() {
                            app_hdr.t("设置", "Settings")
                        } else if page == Page::ProfileEditor {
                            if route.query.is_some() {
                                app_hdr.t("编辑配置", "Edit connection")
                            } else {
                                app_hdr.t("新建连接", "New connection")
                            }
                        } else {
                            let (zh, en) = page.title_pair();
                            app_hdr.t(zh, en)
                        };

                        let mut trailing: Option<AnyElement> = None;
                        if wide && matches!(page, Page::Home | Page::Statistics) {
                            let app_ref = app_hdr.clone();
                            trailing = Some(action_button(
                                ActionProps::new(app_hdr.t("刷新", "Refresh"), move || {
                                    app_ref.client().refresh_domains(page.domains());
                                })
                                .id("header-refresh")
                                .small()
                                .tone(ActionTone::Secondary)
                                .icon(IconName::RefreshCw),
                            ));
                        } else if page == Page::Profiles {
                            let mut btns = Vec::new();
                            if app_hdr.client().can_scan_qr() {
                                let app_scan = app_hdr.clone();
                                let scan_busy = app_hdr.client().is_pending("platform.scanQr")
                                    || app_hdr.client().is_pending("profiles.importQr");
                                btns.push(action_button(
                                    ActionProps::new(app_hdr.t("扫码", "Scan"), move || {
                                        if app_scan.client().is_pending("platform.scanQr")
                                            || app_scan.client().is_pending("profiles.importQr")
                                        {
                                            return;
                                        }
                                        let app_s = app_scan.clone();
                                        app_scan.client().spawn_task(async move {
                                            if let Some(content) = app_s.client().scan_qr().await
                                                && let Some(imported) = app_s
                                                    .client()
                                                    .run_typed::<ImportedQrData>(
                                                        "profiles.importQr",
                                                        json!({ "content": content }),
                                                        None,
                                                    )
                                                    .await
                                                && !imported.name.is_empty()
                                            {
                                                app_s.client().push_notice(app_s.t(
                                                    &format!("已导入配置：{}", imported.name),
                                                    &format!(
                                                        "Imported connection: {}",
                                                        imported.name
                                                    ),
                                                ));
                                            }
                                        });
                                    })
                                    .id("header-scan-qr")
                                    .small()
                                    .tone(ActionTone::Secondary)
                                    .icon(IconName::ScanLine)
                                    .loading(scan_busy),
                                ));
                            }
                            let app_add = app_hdr.clone();
                            btns.push(action_button(
                                ActionProps::new(
                                    if desktop {
                                        app_hdr.t("新建连接…", "New connection…")
                                    } else {
                                        app_hdr.t("新建", "New")
                                    },
                                    move || app_add.open_profile_editor(None),
                                )
                                .id("header-add-profile")
                                .small()
                                .tone(if desktop {
                                    ActionTone::Secondary
                                } else {
                                    ActionTone::Primary
                                })
                                .icon(IconName::Plus),
                            ));
                            trailing = Some(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(btns)
                                    .into_element(),
                            );
                        } else if page == Page::Logs {
                            let rec = app_hdr.log_recording_signal().get();
                            let has_logs = app_hdr
                                .client()
                                .logs()
                                .is_some_and(|l| !l.entries.is_empty());
                            let clear_disabled =
                                app_hdr.client().is_pending("logs.clear") || !has_logs;
                            let mut btns: Vec<AnyElement> = Vec::new();
                            if wide {
                                btns.push(badge(
                                    None,
                                    if rec {
                                        StatusTone::Brand
                                    } else {
                                        StatusTone::Neutral
                                    },
                                    if rec {
                                        app_hdr.t("正在记录", "Recording")
                                    } else {
                                        app_hdr.t("已暂停", "Paused")
                                    },
                                ));
                            }
                            let app_rec = app_hdr.clone();
                            btns.push(action_button(
                                ActionProps::new(
                                    if rec {
                                        app_hdr.t("停止记录", "Stop")
                                    } else {
                                        app_hdr.t("开始记录", "Record")
                                    },
                                    move || app_rec.trigger_log_recording_toggle(),
                                )
                                .id("logs-toggle-recording")
                                .small()
                                .tone(if rec && !wide {
                                    ActionTone::Stop
                                } else {
                                    ActionTone::Secondary
                                })
                                .icon(if rec { IconName::Stop } else { IconName::Play })
                                .loading(app_hdr.client().is_pending("logs.setRecording")),
                            ));
                            let app_clr = app_hdr.clone();
                            let confirm_clear = move || {
                                let title = app_clr.t("清空当前日志？", "Clear current logs?");
                                let action_label = app_clr.t("清空", "Clear");
                                let cancel_label = app_clr.t("取消", "Cancel");
                                let notice = app_clr.t("日志已清空", "Logs cleared");
                                let client = app_clr.client().clone();
                                app_clr.request_confirm(ConfirmRequest {
                                    title,
                                    description: None,
                                    action_label,
                                    cancel_label,
                                    danger: true,
                                    on_confirm: Rc::new(move || {
                                        let client = client.clone();
                                        let notice = notice.clone();
                                        let client_spawn = client.clone();
                                        client_spawn.spawn_task(async move {
                                            client
                                                .run_raw("logs.clear", json!({}), Some(notice))
                                                .await;
                                        });
                                    }),
                                });
                            };
                            if wide {
                                btns.push(action_button(
                                    ActionProps::new(app_hdr.t("清空…", "Clear…"), confirm_clear)
                                        .id("logs-clear")
                                        .small()
                                        .tone(ActionTone::Secondary)
                                        .icon(IconName::Trash2)
                                        .disabled(clear_disabled),
                                ));
                            } else {
                                btns.push(icon_button(
                                    Some("logs-clear"),
                                    IconName::Trash2,
                                    app_hdr.t("清空当前日志", "Clear logs"),
                                    true,
                                    Palette::TEXT,
                                    clear_disabled,
                                    confirm_clear,
                                ));
                            }
                            trailing = Some(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(btns)
                                    .into_element(),
                            );
                        }

                        let tb = nsh_core::element::desktop::title_bar();
                        let bar_min_h = if wide {
                            chrome::TOOLBAR.max(tb.top.0)
                        } else {
                            chrome::HEADER
                        };
                        let inset_x = if wide { layout.inset } else { spacing::LG };
                        let pad_right = if desktop && tb.right.0 > 0.0 {
                            inset_x + tb.right.0
                        } else {
                            inset_x
                        };

                        let mut bar = view()
                            .min_h(px(bar_min_h))
                            .pl(px(inset_x))
                            .pr(px(pad_right))
                            .flex_row()
                            .items_center()
                            .gap(px(spacing::SM));
                        if desktop {
                            bar = bar.window_drag(true);
                        }

                        if show_back {
                            let app_b = app_hdr.clone();
                            bar = bar.child(icon_button(
                                Some("nav-back"),
                                IconName::ArrowLeft,
                                app_hdr.t("返回", "Back"),
                                false,
                                Palette::TEXT,
                                false,
                                move || app_b.back(),
                            ));
                        }
                        bar = bar.child(
                            text(title)
                                .test_id("page-title")
                                .role(AccessibilityRole::Header)
                                .flex_1()
                                .min_w(px(0.0))
                                .number_of_lines(1u32)
                                .text_size(px(if desktop { font_md() } else { font_lg() }))
                                .line_height(px(24.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::TEXT),
                        );
                        if let Some(tr) = trailing {
                            bar = bar.child(tr);
                        }

                        view()
                            .w_full()
                            .bg(Palette::BACKGROUND)
                            .border_b_1()
                            .border_b_color(Palette::LINE)
                            .child(bar)
                    }
                }))
                // Unified wide-screen Settings section bar
                .child(dynamic({
                    let app_sec = app_body.clone();
                    move || {
                        let layout = app_sec.layout();
                        let page = app_sec.current_page();
                        if !layout.sidebar || !page.is_settings_section() {
                            return None;
                        }
                        let app_sw = app_sec.clone();
                        Some(
                            view()
                                .test_id("settings-section-bar")
                                .w_full()
                                .max_w(px(Page::Settings.measure(true)))
                                .self_center()
                                .px(px(layout.inset))
                                .pt(px(spacing::MD))
                                .pb(px(spacing::XS))
                                .child(segmented_tabs(
                                    "settings-section",
                                    if page == Page::About {
                                        "about"
                                    } else {
                                        "settings"
                                    },
                                    false,
                                    is_desktop(),
                                    vec![
                                        TabOption {
                                            value: "settings".to_owned(),
                                            label: app_sec.t("外观", "Appearance"),
                                            count: None,
                                        },
                                        TabOption {
                                            value: "about".to_owned(),
                                            label: app_sec.t("关于", "About"),
                                            count: None,
                                        },
                                    ],
                                    Rc::new(move |next| {
                                        if next == "about" {
                                            app_sw.switch_settings_section(Page::About);
                                        } else {
                                            app_sw.switch_settings_section(Page::Settings);
                                        }
                                    }),
                                )),
                        )
                    }
                }))
                // Active route body
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .items_center()
                        .child(dynamic(move || {
                            let route = app_body.current_route();
                            let wide = app_body.layout().sidebar;
                            let required = route.required_domains();
                            let ready =
                                required.is_empty() || app_body.client().has_domains(required);
                            let content = if ready {
                                render_route_body(&route)
                            } else {
                                loading_view(app_body.t("正在加载…", "Loading…"))
                            };
                            view()
                                .flex_1()
                                .w_full()
                                .max_w(px(route.page.measure(wide)))
                                .flex_col()
                                .child(content)
                        })),
                )
                // Phone bottom navigation bar
                .child(dynamic(move || {
                    let wide = app_bottom.layout().sidebar;
                    if wide || app_bottom.stack_depth() != 1 {
                        return None;
                    }
                    let active_page = app_bottom.current_page().primary_destination();
                    let items: Vec<AnyElement> = PHONE_PRIMARY
                        .into_iter()
                        .map(|(pg, zh, en, ic)| {
                            let active = active_page == pg;
                            let lbl = app_bottom.t(zh, en);
                            let app_nav = app_bottom.clone();
                            let test_id = match pg {
                                Page::Home => "nav-home",
                                Page::Profiles => "nav-profiles",
                                Page::Statistics => "nav-statistics",
                                _ => "nav-settings",
                            };
                            view()
                                .test_id(test_id)
                                .role(AccessibilityRole::Tab)
                                .label(lbl.clone())
                                .flex_1()
                                .h_full()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(3.0))
                                .cursor_pointer()
                                .on_press(move || app_nav.switch_workspace(pg))
                                .child(icon_with_stroke(
                                    ic,
                                    20.0,
                                    if active {
                                        Palette::ACCENT
                                    } else {
                                        Palette::MUTED
                                    },
                                    if active { 2.1 } else { 1.85 },
                                ))
                                .child(
                                    text(lbl)
                                        .text_size(px(11.0))
                                        .line_height(px(14.0))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            Palette::TEXT
                                        } else {
                                            Palette::MUTED
                                        }),
                                )
                                .into_element()
                        })
                        .collect();

                    Some(
                        view()
                            .test_id("bottom-navigation")
                            .w_full()
                            .border_t_1()
                            .border_t_color(Palette::LINE)
                            .bg(Palette::PANEL)
                            .pb(px(safe_area().bottom.0))
                            .child(
                                view()
                                    .h(px(chrome::BOTTOM))
                                    .flex_row()
                                    .items_center()
                                    .px(px(spacing::SM))
                                    .children(items),
                            ),
                    )
                })),
        )
        .child(auth_challenge_overlay())
        .child(confirm_dialog_overlay())
        .child(toast_viewport())
}
