use std::time::Duration;

use nsh_core::prelude::*;
use serde_json::json;

use crate::locale::{format_bytes, format_duration, sanitize_display_text};
use crate::model::{ConnectionLifecycle, ConnectionProfile};
use crate::ui::context::{Page, use_app};
use crate::ui::controls::{ActionProps, ActionTone, action_button, toggle_row};
use crate::ui::icons::{IconName, icon};
use crate::ui::surface::{
    ListRowProps, alert, badge, body_container, card, detail, empty_state, list_row, list_surface,
    section_header, separator, speed_grid,
};
use crate::ui::tokens::{Palette, StatusTone, font_lg, font_note, radius_card, spacing};

pub fn lifecycle_meta(lifecycle: ConnectionLifecycle, is_zh: bool) -> (&'static str, StatusTone) {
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
                "正在验证身份"
            } else {
                "Authenticating"
            },
            StatusTone::Info,
        ),
        ConnectionLifecycle::Establishing => (
            if is_zh {
                "正在建立隧道"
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
            if is_zh {
                "连接失败"
            } else {
                "Connection failed"
            },
            StatusTone::Danger,
        ),
        ConnectionLifecycle::Disconnected => (
            if is_zh { "未连接" } else { "Disconnected" },
            StatusTone::Neutral,
        ),
    }
}

pub fn home_page() -> AnyElement {
    let app = use_app();
    let page_owner = Owner::current();
    let connect_handoff = signal(false);
    let handoff_seq = signal(0u64);
    let optimistic_force_global = signal(None::<bool>);
    let optimistic_active_id = signal(None::<String>);
    let last_seen_status = signal(None::<crate::model::StatusDomainData>);

    let app_eff = app.clone();
    effect(move || {
        let cur = app_eff.client().status();
        let prev = last_seen_status.get_untracked();
        if connect_handoff.get_untracked() && cur != prev {
            connect_handoff.set(false);
        }
        last_seen_status.set(cur);
    });

    scroll()
        .test_id("home-scroll")
        .flex_1()
        .child(dynamic(move || {
            let status = app.client().status();
            let profiles_data = app.client().profiles();
            let stats_data = app.client().statistics();
            let config_data = app.client().config();
            let is_zh = app.is_zh();
            let layout = app.route_layout(Page::Home);

            let lifecycle = status
                .as_ref()
                .map(|s| s.lifecycle)
                .unwrap_or(ConnectionLifecycle::Disconnected);
            let connected = lifecycle.is_connected();
            let disconnecting = (lifecycle == ConnectionLifecycle::Disconnecting
                && !app.client().is_pending("vpn.resetState"))
                || app.client().is_pending("vpn.disconnect");
            let reconnecting = lifecycle.is_reconnecting() && !disconnecting;
            let tunnel_live = connected || reconnecting;
            let op_pending = status.as_ref().is_some_and(|s| s.operation_pending);
            let connecting = matches!(
                lifecycle,
                ConnectionLifecycle::Connecting
                    | ConnectionLifecycle::Authenticating
                    | ConnectionLifecycle::Establishing
            ) || connect_handoff.get()
                || app.client().is_pending("vpn.connect")
                || (op_pending && !connected && !reconnecting && !disconnecting);
            let busy = connecting || disconnecting;

            let profiles: Vec<ConnectionProfile> = profiles_data
                .as_ref()
                .map(|d| d.profiles.clone())
                .unwrap_or_default();
            let active_id = optimistic_active_id
                .get()
                .or_else(|| {
                    profiles_data
                        .as_ref()
                        .and_then(|d| d.active_connection_id.clone())
                })
                .or_else(|| {
                    config_data
                        .as_ref()
                        .and_then(|d| d.active_connection_id.clone())
                })
                .unwrap_or_default();
            let active_profile = profiles.iter().find(|p| p.id == active_id).cloned();
            let force_global_val = optimistic_force_global
                .get()
                .unwrap_or_else(|| active_profile.as_ref().is_some_and(|p| p.force_global));

            let latest_sample = stats_data
                .as_ref()
                .and_then(|d| d.traffic_history.last().copied());
            let up_bps = latest_sample.map(|s| s.tx_bytes_per_sec).unwrap_or(0.0);
            let down_bps = latest_sample.map(|s| s.rx_bytes_per_sec).unwrap_or(0.0);

            let (badge_label, badge_tone) = lifecycle_meta(lifecycle, is_zh);
            let last_error = status
                .as_ref()
                .and_then(|s| s.last_error.as_deref())
                .map(sanitize_display_text)
                .unwrap_or_default();

            let primary_label = if tunnel_live {
                app.t("断开连接", "Disconnect")
            } else if disconnecting {
                app.t("正在断开…", "Disconnecting…")
            } else if lifecycle == ConnectionLifecycle::Authenticating {
                app.t("正在验证身份…", "Authenticating…")
            } else if lifecycle == ConnectionLifecycle::Establishing {
                app.t("正在建立隧道…", "Establishing…")
            } else if connecting {
                app.t("正在连接…", "Connecting…")
            } else if active_profile.is_none() {
                app.t("新建连接", "New connection")
            } else {
                app.t("立即连接", "Connect")
            };

            let app_primary = app.clone();
            let has_active = active_profile.is_some();
            let mut action_props = ActionProps::new(primary_label, move || {
                if tunnel_live {
                    let client = app_primary.client().clone();
                    app_primary.client().spawn_task(async move {
                        client.run_raw("vpn.disconnect", json!({}), None).await;
                    });
                    return;
                }
                if busy {
                    return;
                }
                if !has_active {
                    app_primary.open_profile_editor(None);
                    return;
                }
                let seq = handoff_seq.get_untracked() + 1;
                handoff_seq.set(seq);
                connect_handoff.set(true);
                let po_timer = page_owner;
                app_primary
                    .client()
                    .set_timeout(Duration::from_millis(1500), move || {
                        if po_timer.is_live() && handoff_seq.get_untracked() == seq {
                            connect_handoff.set(false);
                        }
                    });
                let client = app_primary.client().clone();
                let po_task = page_owner;
                app_primary.client().spawn_task(async move {
                    let res = client.run_raw("vpn.connect", json!({}), None).await;
                    if res.is_none() && po_task.is_live() && handoff_seq.get_untracked() == seq {
                        connect_handoff.set(false);
                    }
                });
            })
            .id("home-connection-action")
            .full_width()
            .loading(busy)
            .tone(if tunnel_live || disconnecting {
                ActionTone::Stop
            } else {
                ActionTone::Primary
            });
            if tunnel_live {
                action_props = action_props.icon(IconName::Stop);
            } else if !busy {
                action_props = action_props.icon(if has_active {
                    IconName::Power
                } else {
                    IconName::Plus
                });
            }

            let mut hero_children: Vec<AnyElement> = vec![
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(spacing::MD))
                    .child(
                        view()
                            .w(px(48.0))
                            .h(px(48.0))
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(if connected {
                                Palette::BRAND_BORDER
                            } else {
                                Palette::BORDER
                            })
                            .bg(if connected {
                                Palette::BRAND_FILL
                            } else {
                                Palette::RAISED
                            })
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(icon(
                                IconName::ConcentricPortal,
                                28.0,
                                if connected {
                                    Palette::PRIMARY_TEXT
                                } else {
                                    Palette::ACCENT
                                },
                            )),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(spacing::SM))
                                    .flex_wrap()
                                    .child({
                                        let profile_title = active_profile
                                            .as_ref()
                                            .map(|p| p.name.clone())
                                            .unwrap_or_else(|| {
                                                app.t("未选择配置", "No connection selected")
                                            });
                                        text(profile_title.clone())
                                            .test_id("home-profile-title")
                                            .accessibility_description(profile_title)
                                            .flex_shrink(1.0)
                                            .min_w(px(0.0))
                                            .number_of_lines(1u32)
                                            .text_size(px(font_lg()))
                                            .line_height(px(24.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::TEXT)
                                    })
                                    .child(badge(
                                        Some("home-lifecycle-badge"),
                                        badge_tone,
                                        badge_label,
                                    )),
                            )
                            .child(
                                text(
                                    active_profile
                                        .as_ref()
                                        .map(|p| p.server.clone())
                                        .unwrap_or_else(|| {
                                            app.t(
                                                "添加一个服务器配置以开始连接",
                                                "Add a server profile to get started",
                                            )
                                        }),
                                )
                                .number_of_lines(1u32)
                                .text_size(px(font_note()))
                                .line_height(px(18.0))
                                .text_color(Palette::MUTED),
                            ),
                    )
                    .into_element(),
                action_button(action_props),
            ];

            if !last_error.is_empty() || lifecycle == ConnectionLifecycle::Failed {
                let err_title = if lifecycle == ConnectionLifecycle::Failed {
                    app.t("连接失败", "Connection failed")
                } else {
                    app.t("连接异常", "Connection error")
                };
                let err_body = if !last_error.is_empty() {
                    last_error
                } else {
                    app.t(
                        "连接未能建立，关闭后将自动重置连接状态。",
                        "Connection could not be established. Dismiss to reset state.",
                    )
                };
                let app_reset = app.clone();
                hero_children.push(alert(
                    Some("home-error-alert"),
                    StatusTone::Danger,
                    Some(err_title),
                    err_body,
                    Some((
                        "home-error-dismiss".to_owned(),
                        app.t(
                            "关闭错误提示并重置连接状态",
                            "Dismiss error and reset connection",
                        ),
                        app.client().is_pending("vpn.resetState"),
                        Box::new(move || {
                            let client = app_reset.client().clone();
                            app_reset.client().spawn_task(async move {
                                client.run_raw("vpn.resetState", json!({}), None).await;
                            });
                        }),
                    )),
                ));
            }

            if active_profile.is_some() {
                hero_children.push(separator());
                let app_fg = app.clone();
                hero_children.push(toggle_row(
                    "home-force-global",
                    app.t("全局路由", "Full tunnel"),
                    Some(app.t(
                        "让所有流量通过当前安全连接",
                        "Route all traffic through this connection",
                    )),
                    force_global_val,
                    move |next| {
                        if app_fg.client().is_pending("profiles.setForceGlobal") {
                            return;
                        }
                        optimistic_force_global.set(Some(next));
                        let notice = if tunnel_live {
                            app_fg.t(
                                "已更新路由策略，重新连接后生效",
                                "Routing updated; reconnect to apply",
                            )
                        } else {
                            app_fg.t("已更新路由策略", "Routing updated")
                        };
                        let client = app_fg.client().clone();
                        let po_fg = page_owner;
                        app_fg.client().spawn_task(async move {
                            client
                                .run_raw(
                                    "profiles.setForceGlobal",
                                    json!({ "forceGlobal": next }),
                                    Some(notice),
                                )
                                .await;
                            if po_fg.is_live() {
                                optimistic_force_global.set(None);
                            }
                        });
                    },
                ));
            }

            let hero_card = card(Some("home-status-card"), None, None, None, hero_children);

            let build_session_card = || -> AnyElement {
                let stats = stats_data.as_ref().map(|d| &d.stats);
                let duration_str = if tunnel_live {
                    format_duration(stats.map(|s| s.connected_seconds).unwrap_or(0))
                } else {
                    "—".to_owned()
                };
                let ip_str = if tunnel_live {
                    stats
                        .map(|s| s.assigned_ip.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("—")
                        .to_owned()
                } else {
                    "—".to_owned()
                };
                let gw_str = if tunnel_live {
                    stats
                        .map(|s| s.gateway.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| active_profile.as_ref().map(|p| p.server.as_str()))
                        .unwrap_or("—")
                        .to_owned()
                } else {
                    "—".to_owned()
                };
                let xfer_str = if tunnel_live {
                    let rx = stats.map(|s| s.bytes_received).unwrap_or(0) as f64;
                    let tx = stats.map(|s| s.bytes_sent).unwrap_or(0) as f64;
                    format!("{} ↓ · {} ↑", format_bytes(rx), format_bytes(tx))
                } else {
                    "—".to_owned()
                };
                let app_stats = app.clone();
                card(
                    Some("home-session-card"),
                    Some(app.t("当前会话", "Current session").into()),
                    None,
                    Some(action_button(
                        ActionProps::new(app.t("查看统计", "Details"), move || {
                            app_stats.switch_workspace(Page::Statistics);
                        })
                        .id("home-open-stats")
                        .tone(ActionTone::Link)
                        .small(),
                    )),
                    vec![
                        detail(app.t("连接时长", "Duration"), duration_str, None, false),
                        separator(),
                        detail(app.t("分配地址", "Assigned IP"), ip_str, None, false),
                        separator(),
                        detail(app.t("网关", "Gateway"), gw_str, None, false),
                        separator(),
                        detail(app.t("累计流量", "Transferred"), xfer_str, None, false),
                    ],
                )
            };

            let favs: Vec<ConnectionProfile> =
                profiles.iter().filter(|p| p.favorite).cloned().collect();
            let quick: Vec<ConnectionProfile> = if !favs.is_empty() { favs } else { profiles }
                .into_iter()
                .take(6)
                .collect();

            let quick_rows: Vec<AnyElement> = if quick.is_empty() {
                let app_add = app.clone();
                vec![empty_state(
                    IconName::Server,
                    app.t("暂无连接配置", "No connections yet"),
                    app.t(
                        "添加服务器地址与认证方式后即可一键连接。",
                        "Add a server address and sign-in method to connect.",
                    ),
                    Some(action_button(
                        ActionProps::new(app.t("新建连接", "New connection"), move || {
                            app_add.open_profile_editor(None);
                        })
                        .id("home-empty-add")
                        .tone(ActionTone::Primary)
                        .small()
                        .icon(IconName::Plus),
                    )),
                )]
            } else {
                let total = quick.len();
                quick
                    .into_iter()
                    .enumerate()
                    .map(|(idx, item)| {
                        let is_selected = item.id == active_id;
                        let target_id = item.id.clone();
                        let app_sel = app.clone();
                        let mut row = ListRowProps::new(item.name.clone());
                        row.id = Some(format!("home-profile-{}", item.id));
                        row.icon = Some(if item.favorite {
                            IconName::StarFilled
                        } else {
                            IconName::Server
                        });
                        row.subtitle = Some(item.server.clone());
                        row.selected = is_selected;
                        row.disabled = busy || (tunnel_live && !is_selected);
                        row.divider = idx + 1 < total;
                        if is_selected {
                            let (b_label, b_tone) = if connected {
                                (app.t("已连接", "Active"), StatusTone::Success)
                            } else if reconnecting {
                                (app.t("重连中", "Reconnecting"), StatusTone::Warning)
                            } else {
                                (app.t("当前", "Selected"), StatusTone::Brand)
                            };
                            row.badge = Some(badge(None, b_tone, b_label));
                        }
                        row.on_press = Some(Box::new(move || {
                            if is_selected {
                                return;
                            }
                            let id_copy = target_id.clone();
                            optimistic_active_id.set(Some(id_copy.clone()));
                            let client = app_sel.client().clone();
                            let po_sel = page_owner;
                            app_sel.client().spawn_task(async move {
                                client
                                    .run_raw("profiles.select", json!({ "id": id_copy }), None)
                                    .await;
                                if po_sel.is_live()
                                    && optimistic_active_id.get_untracked().as_deref()
                                        == Some(id_copy.as_str())
                                {
                                    optimistic_active_id.set(None);
                                }
                            });
                        }));
                        list_row(row)
                    })
                    .collect()
            };

            let app_new = app.clone();
            let quick_section = view()
                .flex_col()
                .gap(px(spacing::SM))
                .child(section_header(
                    app.t("连接配置", "Connections"),
                    None,
                    Some(action_button(
                        ActionProps::new(app.t("新建", "New"), move || {
                            app_new.open_profile_editor(None);
                        })
                        .id("home-add-profile")
                        .small()
                        .tone(ActionTone::Secondary)
                        .icon(IconName::Plus),
                    )),
                ))
                .child(list_surface(Some("home-profiles-list"), quick_rows))
                .into_element();

            if layout.overview {
                let total_bytes = stats_data
                    .as_ref()
                    .map(|d| (d.stats.bytes_received + d.stats.bytes_sent) as f64)
                    .unwrap_or(0.0);
                let speed_meta = if tunnel_live {
                    Some(format!(
                        "{} {}",
                        app.t("本次", "Session"),
                        format_bytes(total_bytes)
                    ))
                } else {
                    None
                };
                let speed_section = view()
                    .flex_col()
                    .gap(px(spacing::SM))
                    .child(section_header(
                        app.t("速率", "Speed"),
                        Some(Box::new(move || speed_meta.clone())),
                        None,
                    ))
                    .child(speed_grid(up_bps, down_bps, tunnel_live))
                    .into_element();

                let mut left_col = vec![hero_card, speed_section];
                if tunnel_live {
                    left_col.push(build_session_card());
                }

                body_container(vec![
                    view()
                        .test_id(if is_desktop() {
                            "desktop-home-workspace"
                        } else {
                            "wide-home-workspace"
                        })
                        .w_full()
                        .flex_row()
                        .gap(px(layout.gap))
                        .items_start()
                        .child(
                            view()
                                .test_id("home-status-panel")
                                .w(px(layout.connection))
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(spacing::SECTION))
                                .children(left_col),
                        )
                        .child(
                            view()
                                .test_id("home-profiles-panel")
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(spacing::SECTION))
                                .child(quick_section),
                        )
                        .into_element(),
                ])
            } else {
                let mut col = vec![hero_card];
                if tunnel_live {
                    col.push(speed_grid(up_bps, down_bps, true));
                    col.push(build_session_card());
                }
                col.push(quick_section);
                body_container(col)
            }
        }))
        .into_element()
}
