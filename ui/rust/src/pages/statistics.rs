use nsh_core::prelude::*;

use crate::locale::{format_bytes, format_duration};
use crate::model::ConnectionLifecycle;
use crate::ui::chart::traffic_chart;
use crate::ui::context::{Page, use_app};
use crate::ui::icons::IconName;
use crate::ui::surface::{badge, body_container, card, detail, empty_state, separator, speed_grid};
use crate::ui::tokens::{Palette, StatusTone, font_note, spacing};

pub fn statistics_page() -> AnyElement {
    let app = use_app();

    scroll()
        .test_id("statistics-scroll")
        .flex_1()
        .child(dynamic(move || {
            let stats_data = app.client().statistics();
            let profiles_data = app.client().profiles();
            let config_data = app.client().config();
            let layout = app.route_layout(Page::Statistics);

            let lifecycle = stats_data
                .as_ref()
                .map(|d| d.lifecycle)
                .unwrap_or(ConnectionLifecycle::Disconnected);
            let live = lifecycle.is_tunnel_live();

            let active_id = profiles_data
                .as_ref()
                .and_then(|p| p.active_connection_id.clone())
                .or_else(|| config_data.and_then(|c| c.active_connection_id))
                .unwrap_or_default();
            let active_profile = profiles_data
                .as_ref()
                .and_then(|p| p.profiles.iter().find(|item| item.id == active_id));
            let dtls_enabled = active_profile.map(|p| p.use_dtls).unwrap_or(true);

            let history = stats_data
                .as_ref()
                .map(|d| d.traffic_history.clone())
                .unwrap_or_default();
            let latest = history.last().copied();
            let up_bps = latest.map(|s| s.tx_bytes_per_sec).unwrap_or(0.0);
            let down_bps = latest.map(|s| s.rx_bytes_per_sec).unwrap_or(0.0);

            let stats = stats_data.as_ref().map(|d| &d.stats);
            let net = stats_data.as_ref().map(|d| &d.network);

            let traffic_right = if live {
                Some(
                    text(app.t("最近 30 秒", "Last 30s"))
                        .test_id("stats-window-meta")
                        .text_size(px(font_note()))
                        .line_height(px(18.0))
                        .text_color(Palette::MUTED)
                        .tabular_nums()
                        .into_element(),
                )
            } else {
                None
            };

            let recv_str = if live {
                format!(
                    "{} ({})",
                    format_bytes(stats.map(|s| s.bytes_received).unwrap_or(0) as f64),
                    stats.map(|s| s.packets_received).unwrap_or(0)
                )
            } else {
                "—".to_owned()
            };
            let sent_str = if live {
                format!(
                    "{} ({})",
                    format_bytes(stats.map(|s| s.bytes_sent).unwrap_or(0) as f64),
                    stats.map(|s| s.packets_sent).unwrap_or(0)
                )
            } else {
                "—".to_owned()
            };
            let dur_str = if live {
                format_duration(stats.map(|s| s.connected_seconds).unwrap_or(0))
            } else {
                "—".to_owned()
            };

            let traffic_card = card(
                Some("stats-traffic-card"),
                Some(app.t("实时速率", "Live throughput").into()),
                None,
                traffic_right,
                vec![
                    traffic_chart(
                        if live { history } else { Vec::new() },
                        app.t("下载", "Download"),
                        app.t("上传", "Upload"),
                    ),
                    separator(),
                    detail(app.t("已接收", "Received"), recv_str, None, false),
                    separator(),
                    detail(app.t("已发送", "Sent"), sent_str, None, false),
                    separator(),
                    detail(app.t("连接时长", "Duration"), dur_str, None, false),
                ],
            );

            let net_right = if live {
                Some(badge(
                    Some("stats-transport-badge"),
                    if dtls_enabled {
                        StatusTone::Success
                    } else {
                        StatusTone::Neutral
                    },
                    if dtls_enabled {
                        app.t("DTLS 已启用", "DTLS enabled")
                    } else {
                        "TLS / CSTP".to_owned()
                    },
                ))
            } else {
                None
            };

            let net_children: Vec<AnyElement> = if !live {
                vec![empty_state(
                    IconName::Globe,
                    app.t("未建立连接", "Not connected"),
                    app.t(
                        "连接后将显示分配的 IP、DNS 与路由详情。",
                        "Assigned IP, DNS, and routes appear while connected.",
                    ),
                    None,
                )]
            } else {
                let ipv4 = match (
                    net.and_then(|n| n.address.as_deref())
                        .filter(|s| !s.is_empty()),
                    net.and_then(|n| n.netmask.as_deref())
                        .filter(|s| !s.is_empty()),
                ) {
                    (Some(a), Some(m)) => format!("{a} / {m}"),
                    (Some(a), None) => a.to_owned(),
                    _ => stats
                        .map(|s| s.assigned_ip.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("—")
                        .to_owned(),
                };
                let gateway = net
                    .and_then(|n| n.gateway.as_deref())
                    .filter(|s| !s.is_empty())
                    .or_else(|| stats.map(|s| s.gateway.as_str()).filter(|s| !s.is_empty()))
                    .unwrap_or("—")
                    .to_owned();
                let mtu_num = net
                    .map(|n| n.mtu)
                    .filter(|&m| m > 0)
                    .or_else(|| stats.map(|s| s.mtu).filter(|&m| m > 0))
                    .unwrap_or(0);
                let mtu_str = if mtu_num > 0 {
                    mtu_num.to_string()
                } else {
                    "—".to_owned()
                };
                let dns_list = net.map(|n| n.dns.as_slice()).unwrap_or(&[]);
                let dns_str = if dns_list.is_empty() {
                    "—".to_owned()
                } else {
                    dns_list.join(", ")
                };

                let mut rows = vec![detail("IPv4", ipv4, None, false)];
                if let Some(v6) = net
                    .and_then(|n| n.address_v6.as_deref())
                    .filter(|s| !s.is_empty())
                {
                    rows.push(separator());
                    rows.push(detail("IPv6", v6, None, false));
                }
                rows.push(separator());
                rows.push(detail(app.t("网关", "Gateway"), gateway, None, false));
                rows.push(separator());
                rows.push(detail("MTU", mtu_str, None, false));
                rows.push(separator());
                rows.push(detail("DNS", dns_str, None, dns_list.len() > 1));

                let mut search_domains = Vec::new();
                if let Some(dom) = net
                    .and_then(|n| n.domain.as_deref())
                    .filter(|s| !s.is_empty())
                {
                    search_domains.push(dom.to_owned());
                }
                if let Some(sd) = net.map(|n| &n.split_dns) {
                    for d in sd {
                        if !d.is_empty() && !search_domains.iter().any(|existing| existing == d) {
                            search_domains.push(d.clone());
                        }
                    }
                }
                if !search_domains.is_empty() {
                    rows.push(separator());
                    rows.push(detail(
                        app.t("搜索域", "Search domains"),
                        search_domains.join(", "),
                        None,
                        true,
                    ));
                }

                if let Some(routes) = net.map(|n| &n.routes).filter(|r| !r.is_empty()) {
                    rows.push(separator());
                    let shown: Vec<&str> = routes.iter().take(12).map(String::as_str).collect();
                    rows.push(detail(
                        app.t("路由规则", "Routes"),
                        shown.join(", "),
                        None,
                        true,
                    ));
                }
                rows
            };

            let network_card = card(
                Some("stats-network-card"),
                Some(app.t("网络信息", "Network").into()),
                None,
                net_right,
                net_children,
            );

            if layout.overview {
                body_container(vec![
                    view()
                        .test_id("statistics-wide-workspace")
                        .w_full()
                        .flex_row()
                        .gap(px(layout.gap))
                        .items_start()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(spacing::SECTION))
                                .child(speed_grid(up_bps, down_bps, live))
                                .child(traffic_card),
                        )
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_col()
                                .gap(px(spacing::SECTION))
                                .child(network_card),
                        )
                        .into_element(),
                ])
            } else {
                body_container(vec![
                    speed_grid(up_bps, down_bps, live),
                    traffic_card,
                    network_card,
                ])
            }
        }))
        .into_element()
}
