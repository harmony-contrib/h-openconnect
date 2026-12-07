use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::locale::{format_bytes, format_log_time, format_timestamp, sanitize_display_text};
use crate::model::{DiagnosticEntry, LogRecordingStatus, RuntimeDomain};
use crate::ui::context::{ConfirmRequest, Page, use_app};
use crate::ui::controls::{
    ActionProps, ActionTone, MenuCommand, TabOption, action_button, actions_row, dialog_overlay,
    icon_button, menu_trigger_button, search_field, segmented_tabs,
};
use crate::ui::icons::IconName;
use crate::ui::surface::{
    badge, code_block, detail, empty_state, icon_tile, list_surface, section_header, separator,
    well,
};
use crate::ui::tokens::{Palette, StatusTone, font_note, font_sm, radius, radius_card, spacing};

fn extract_log_target(message: &str) -> Option<String> {
    for token in message.split_whitespace() {
        let cleaned = token
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'));
        if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
            return Some(cleaned.to_owned());
        }
    }
    for token in message.split_whitespace() {
        let cleaned = token
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'));
        let host = cleaned.split(':').next().unwrap_or(cleaned);
        if host.contains('.')
            && host.len() >= 4
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            && host.split('.').all(|seg| !seg.is_empty())
        {
            return Some(cleaned.to_owned());
        }
    }
    None
}

fn extract_log_module(message: &str, is_zh: bool) -> String {
    if let Some(rest) = message.strip_prefix('[')
        && let Some((head, _)) = rest.split_once(']')
    {
        let trimmed = head.trim();
        if (2..=32).contains(&trimmed.len()) {
            return trimmed.to_owned();
        }
    }
    let lower = message.to_ascii_lowercase();
    if lower.contains("dns") {
        return "DNS".to_owned();
    }
    if lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("cert")
        || lower.contains("dtls")
        || lower.contains("cstp")
    {
        return if is_zh { "加密传输" } else { "Transport" }.to_owned();
    }
    if lower.contains("auth")
        || lower.contains("cookie")
        || lower.contains("sso")
        || lower.contains("saml")
        || lower.contains("login")
    {
        return if is_zh {
            "身份验证"
        } else {
            "Authentication"
        }
        .to_owned();
    }
    if lower.contains("tun") || lower.contains("route") {
        return if is_zh { "网络隧道" } else { "Tunnel" }.to_owned();
    }
    if is_zh { "连接服务" } else { "Connection" }.to_owned()
}

fn matches_log(entry: &DiagnosticEntry, query: &str, level: &str) -> bool {
    if level != "all" {
        let lv = entry.level.to_ascii_lowercase();
        let ok = match level {
            "warn" => lv == "warn" || lv == "warning",
            "error" => lv == "error" || lv == "fatal",
            other => lv == other,
        };
        if !ok {
            return false;
        }
    }
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    entry.message.to_ascii_lowercase().contains(&q) || entry.level.to_ascii_lowercase().contains(&q)
}

fn level_tone(value: &str) -> StatusTone {
    match value.to_ascii_lowercase().as_str() {
        "error" | "fatal" => StatusTone::Danger,
        "warn" | "warning" => StatusTone::Warning,
        "info" => StatusTone::Info,
        _ => StatusTone::Neutral,
    }
}

fn level_label(value: &str, is_zh: bool) -> String {
    match value.to_ascii_lowercase().as_str() {
        "error" | "fatal" => if is_zh { "错误" } else { "ERROR" }.to_owned(),
        "warn" | "warning" => if is_zh { "警告" } else { "WARN" }.to_owned(),
        "info" => if is_zh { "信息" } else { "INFO" }.to_owned(),
        "debug" => if is_zh { "调试" } else { "DEBUG" }.to_owned(),
        other => other.to_ascii_uppercase(),
    }
}

fn log_inspector_content(entry: &DiagnosticEntry, on_close: Option<Box<dyn Fn()>>) -> AnyElement {
    let app = use_app();
    let is_zh = app.is_zh();
    let tone = level_tone(&entry.level);
    let lbl = level_label(&entry.level, is_zh);
    let target = extract_log_target(&entry.message);
    let msg_copy = entry.message.clone();
    let app_copy = app.clone();

    let mut header_right =
        view()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .child(badge(None, tone, lbl.clone()));
    if let Some(close_fn) = on_close {
        header_right = header_right.child(icon_button(
            Some("dialog-close"),
            IconName::X,
            app.t("关闭详情", "Close details"),
            true,
            Palette::MUTED,
            false,
            move || close_fn(),
        ));
    }

    let max_h = (window().height.0 * 0.28).clamp(120.0, 240.0);
    view()
        .w_full()
        .flex_col()
        .gap(px(spacing::MD))
        .child(section_header(
            app.t("日志详情", "Log details"),
            None,
            Some(header_right.into_element()),
        ))
        .child(well(
            scroll()
                .max_h(px(max_h))
                .child(view().p(px(12.0)).child(code_block(entry.message.clone())))
                .into_element(),
        ))
        .child(list_surface(
            None,
            vec![
                view()
                    .p(px(spacing::MD))
                    .flex_col()
                    .gap(px(spacing::SM))
                    .child(detail(
                        app.t("时间", "Time"),
                        format_timestamp(&entry.timestamp),
                        None,
                        false,
                    ))
                    .child(separator())
                    .child(detail(
                        app.t("级别", "Level"),
                        format!("{lbl} ({})", entry.level.to_ascii_uppercase()),
                        Some(tone),
                        false,
                    ))
                    .child(separator())
                    .child(detail(
                        app.t("模块", "Module"),
                        extract_log_module(&entry.message, is_zh),
                        None,
                        false,
                    ))
                    .child(separator())
                    .child(detail(
                        app.t("关联目标", "Target"),
                        target.as_deref().unwrap_or("—"),
                        None,
                        target.as_ref().is_some_and(|t| t.len() > 24),
                    ))
                    .into_element(),
            ],
        ))
        .child(actions_row(
            true,
            vec![action_button(
                ActionProps::new(app.t("复制此条日志", "Copy log entry"), move || {
                    let notice = app_copy.t("已复制日志", "Log copied");
                    app_copy.copy_text(&msg_copy, &notice);
                })
                .id("log-inspector-copy")
                .small()
                .tone(ActionTone::Secondary)
                .icon(IconName::Copy),
            )],
        ))
        .into_element()
}

pub fn logs_page() -> AnyElement {
    let app = use_app();
    let query = signal(String::new());
    let level = signal("all".to_owned());
    let history = signal(false);
    let selected = signal(None::<DiagnosticEntry>);
    let last_intent = signal(app.log_recording_intent_signal().get_untracked());

    let app_sync = app.clone();
    effect(move || {
        let enabled = app_sync
            .client()
            .logs()
            .map(|d| d.recording.enabled)
            .unwrap_or(false);
        app_sync.log_recording_signal().set(enabled);
    });

    let app_intent = app.clone();
    effect(move || {
        let intent = app_intent.log_recording_intent_signal().get();
        if intent != last_intent.get_untracked() {
            last_intent.set(intent);
            let next_enabled = !app_intent
                .client()
                .logs()
                .map(|d| d.recording.enabled)
                .unwrap_or(false);
            let app_run = app_intent.clone();
            app_intent.client().spawn_task(async move {
                let res: Option<LogRecordingStatus> = app_run
                    .client()
                    .run_typed(
                        "logs.setRecording",
                        json!({ "enabled": next_enabled }),
                        None,
                    )
                    .await;
                if let Some(status) = res {
                    app_run.log_recording_signal().set(status.enabled);
                    app_run.client().push_notice(if status.enabled {
                        app_run.t("已开始记录日志", "Log recording started")
                    } else {
                        app_run.t("已停止记录日志", "Log recording stopped")
                    });
                }
            });
        }
    });

    let app_sheet = app.clone();
    let log_sheet = dynamic(move || {
        let layout = app_sheet.route_layout(Page::Logs);
        if layout.master_detail {
            return None;
        }
        let entry = selected.get()?;
        let is_zh = app_sheet.is_zh();
        let sub = format!(
            "{} · {}",
            format_timestamp(&entry.timestamp),
            level_label(&entry.level, is_zh)
        );
        Some(dialog_overlay(
            app_sheet.t("日志详情", "Log details"),
            Some(sub),
            480.0,
            move || selected.set(None),
            vec![log_inspector_content(&entry, None)],
            None,
        ))
    });

    let app_tabs_bar = app.clone();
    let app_search_bar = app.clone();
    let app_level_bar = app.clone();
    let app_status_bar = app.clone();
    let app_layout_x = app.clone();
    let app_layout_t = app.clone();

    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_col()
                .px(move || px(app_layout_x.route_layout(Page::Logs).inset))
                .pt(move || px(app_layout_t.route_layout(Page::Logs).inset))
                .pb(px(spacing::MD))
                .gap(px(12.0))
                .child(
                    view()
                        .w_full()
                        .flex_col()
                        .gap(px(10.0))
                        .child(dynamic(move || {
                            let layout = app_tabs_bar.route_layout(Page::Logs);
                            let show_history = history.get();
                            let archive_count = app_tabs_bar
                                .client()
                                .logs()
                                .map(|d| d.recording.archives.len())
                                .unwrap_or(0);
                            let app_tab = app_tabs_bar.clone();
                            segmented_tabs(
                                "logs-tab",
                                if show_history { "history" } else { "current" },
                                false,
                                is_desktop() && layout.usable >= 720.0,
                                vec![
                                    TabOption {
                                        value: "current".to_owned(),
                                        label: app_tabs_bar.t("当前日志", "Current logs"),
                                        count: None,
                                    },
                                    TabOption {
                                        value: "history".to_owned(),
                                        label: app_tabs_bar.t("历史归档", "Archives"),
                                        count: Some(archive_count),
                                    },
                                ],
                                Rc::new(move |val| {
                                    let is_hist = val == "history";
                                    history.set(is_hist);
                                    if is_hist {
                                        app_tab.client().refresh_domains(&[RuntimeDomain::Logs]);
                                    }
                                }),
                            )
                        }))
                        .child(dynamic(move || {
                            let logs_domain = app_status_bar.client().logs();
                            let recording = logs_domain
                                .as_ref()
                                .map(|d| d.recording.clone())
                                .unwrap_or_default();
                            let show_history = history.get();
                            let q_str = query.get();
                            let lv_str = level.get();
                            let is_filtered = !q_str.is_empty() || lv_str != "all";
                            let row_count = logs_domain
                                .as_ref()
                                .map(|d| {
                                    d.entries
                                        .iter()
                                        .filter(|e| {
                                            let sanitized = DiagnosticEntry {
                                                level: e.level.clone(),
                                                message: sanitize_display_text(&e.message),
                                                timestamp: e.timestamp.clone(),
                                            };
                                            matches_log(&sanitized, &q_str, &lv_str)
                                        })
                                        .count()
                                })
                                .unwrap_or(0);
                            let mut status_row = view()
                                .min_h(px(22.0))
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap(px(6.0))
                                .px(px(2.0))
                                .child(view().w(px(8.0)).h(px(8.0)).rounded(px(radius::FULL)).bg(
                                    if recording.enabled {
                                        Palette::SUCCESS
                                    } else {
                                        Palette::FAINT
                                    },
                                ))
                                .child(
                                    text(if recording.enabled {
                                        app_status_bar.t("正在记录并按天保存", "Recording daily")
                                    } else {
                                        app_status_bar.t("日志记录已关闭", "Log recording off")
                                    })
                                    .text_size(px(font_note()))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(Palette::MUTED),
                                )
                                .child(
                                    text("·")
                                        .text_size(px(font_note()))
                                        .text_color(Palette::FAINT),
                                )
                                .child(
                                    text(format!(
                                        "{} {}",
                                        recording.archives.len(),
                                        app_status_bar.t("个日志文件", "log files")
                                    ))
                                    .text_size(px(font_note()))
                                    .text_color(Palette::MUTED)
                                    .tabular_nums(),
                                )
                                .child(view().flex_1());
                            if !show_history {
                                status_row = status_row.child(
                                    text(format!(
                                        "{} {}",
                                        row_count,
                                        app_status_bar.t("条", "entries")
                                    ))
                                    .text_size(px(font_note()))
                                    .text_color(Palette::MUTED)
                                    .tabular_nums(),
                                );
                                if is_filtered {
                                    status_row = status_row.child(action_button(
                                        ActionProps::new(
                                            app_status_bar.t("清除筛选", "Clear filters"),
                                            move || {
                                                batch(|| {
                                                    query.set(String::new());
                                                    level.set("all".to_owned());
                                                });
                                            },
                                        )
                                        .id("logs-clear-filters")
                                        .tone(ActionTone::Link)
                                        .small(),
                                    ));
                                }
                            }
                            status_row
                        }))
                        .child(when(
                            move || !history.get(),
                            move || {
                                search_field(
                                    "logs-search",
                                    app_search_bar.t(
                                        "搜索关键词、地址或错误",
                                        "Search keyword, host or error",
                                    ),
                                    move || query.get(),
                                    move |v| query.set(v),
                                )
                            },
                        ))
                        .child(when(
                            move || !history.get(),
                            move || {
                                let app_lv = app_level_bar.clone();
                                dynamic(move || {
                                    let layout = app_lv.route_layout(Page::Logs);
                                    let lv_str = level.get();
                                    segmented_tabs(
                                        "logs-level",
                                        &lv_str,
                                        true,
                                        is_desktop() && layout.usable >= 720.0,
                                        vec![
                                            TabOption {
                                                value: "all".to_owned(),
                                                label: app_lv.t("全部", "All"),
                                                count: None,
                                            },
                                            TabOption {
                                                value: "info".to_owned(),
                                                label: app_lv.t("信息", "Info"),
                                                count: None,
                                            },
                                            TabOption {
                                                value: "warn".to_owned(),
                                                label: app_lv.t("警告", "Warn"),
                                                count: None,
                                            },
                                            TabOption {
                                                value: "error".to_owned(),
                                                label: app_lv.t("错误", "Error"),
                                                count: None,
                                            },
                                            TabOption {
                                                value: "debug".to_owned(),
                                                label: app_lv.t("调试", "Debug"),
                                                count: None,
                                            },
                                        ],
                                        Rc::new(move |v| level.set(v)),
                                    )
                                })
                            },
                        )),
                )
                .child(dynamic(move || {
                    let layout = app.route_layout(Page::Logs);
                    let is_zh = app.is_zh();
                    let logs_domain = app.client().logs();
                    let recording = logs_domain
                        .as_ref()
                        .map(|d| d.recording.clone())
                        .unwrap_or_default();
                    let q_str = query.get();
                    let lv_str = level.get();
                    let show_history = history.get();
                    let sel_entry = selected.get();

                    let rows: Vec<DiagnosticEntry> = logs_domain
                        .as_ref()
                        .map(|d| {
                            d.entries
                                .iter()
                                .map(|e| DiagnosticEntry {
                                    level: e.level.clone(),
                                    message: sanitize_display_text(&e.message),
                                    timestamp: e.timestamp.clone(),
                                })
                                .filter(|e| matches_log(e, &q_str, &lv_str))
                                .collect()
                        })
                        .unwrap_or_default();

                    let is_filtered = !q_str.is_empty() || lv_str != "all";
                    let split_pad = !is_desktop() && layout.master_detail;
                    let active_log = sel_entry.clone().or_else(|| {
                        if split_pad {
                            rows.last().cloned()
                        } else {
                            None
                        }
                    });
                    let show_desktop_inspector =
                        is_desktop() && layout.master_detail && sel_entry.is_some();

                    let log_stream_el: AnyElement = if rows.is_empty() {
                        let clear_btn = if is_filtered {
                            Some(action_button(
                                ActionProps::new(
                                    app.t("清除筛选", "Clear filters"),
                                    move || {
                                        batch(|| {
                                            query.set(String::new());
                                            level.set("all".to_owned());
                                        });
                                    },
                                )
                                .small()
                                .tone(ActionTone::Secondary),
                            ))
                        } else {
                            None
                        };
                        view()
                            .test_id("logs-list")
                            .flex_1()
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(Palette::BORDER)
                            .bg(Palette::PANEL)
                            .items_center()
                            .justify_center()
                            .child(empty_state(
                                IconName::ScrollText,
                                if is_filtered {
                                    app.t("没有匹配日志", "No matching logs")
                                } else {
                                    app.t("暂无日志", "No logs")
                                },
                                if is_filtered {
                                    app.t("调整筛选条件后继续查看。", "Adjust filters to continue.")
                                } else if recording.enabled {
                                    app.t(
                                        "连接事件将显示在这里。",
                                        "Connection events appear here.",
                                    )
                                } else {
                                    app.t(
                                        "开启日志记录后，连接事件将显示在这里。",
                                        "Start recording to view connection events here.",
                                    )
                                },
                                clear_btn,
                            ))
                            .into_element()
                    } else {
                        let row_views: Vec<AnyElement> = rows
                            .iter()
                            .map(|entry| {
                                let is_sel = active_log.as_ref().is_some_and(|a| {
                                    a.timestamp == entry.timestamp && a.message == entry.message
                                }) && (sel_entry.is_some() || split_pad);
                                let e_click = entry.clone();
                                let one_line: String = entry
                                    .message
                                    .replace(['\n', '\r'], " ")
                                    .chars()
                                    .take(200)
                                    .collect();
                                let lv_lbl = level_label(&entry.level, is_zh);
                                let lv_tn = level_tone(&entry.level);
                                view()
                                    .test_id(&format!("log-row-{}", entry.timestamp))
                                    .role(AccessibilityRole::Button)
                                    .label(format!(
                                        "{} {}",
                                        lv_lbl,
                                        format_timestamp(&entry.timestamp)
                                    ))
                                    .min_h(px(46.0))
                                    .px(px(14.0))
                                    .py(px(10.0))
                                    .flex_row()
                                    .items_start()
                                    .gap(px(10.0))
                                    .border_b_1()
                                    .border_b_color(Palette::LINE)
                                    .bg(if is_sel {
                                        Palette::accent_fill()
                                    } else {
                                        AdaptiveColor::TRANSPARENT
                                    })
                                    .cursor_pointer()
                                    .hover(move |s| if is_sel { s } else { s.bg(Palette::hover()) })
                                    .on_press(move || selected.set(Some(e_click.clone())))
                                    .child(
                                        text(format_log_time(&entry.timestamp))
                                            .flex_shrink_0()
                                            .font_family("monospace")
                                            .text_size(px(12.5))
                                            .line_height(px(20.0))
                                            .tabular_nums()
                                            .text_color(Palette::FAINT),
                                    )
                                    .child(badge(None, lv_tn, lv_lbl))
                                    .child(
                                        text(one_line)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .number_of_lines(2u32)
                                            .font_family("monospace")
                                            .text_size(px(13.5))
                                            .line_height(px(20.0))
                                            .text_color(Palette::CODE),
                                    )
                                    .into_element()
                            })
                            .collect();
                        scroll()
                            .test_id("logs-list")
                            .flex_1()
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(Palette::BORDER)
                            .bg(Palette::PANEL)
                            .overflow_hidden()
                            .child(view().w_full().flex_col().children(row_views))
                            .into_element()
                    };

                    let archive_list_el: AnyElement = if recording.archives.is_empty() {
                        view()
                            .test_id("logs-archives-list")
                            .flex_1()
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(Palette::BORDER)
                            .bg(Palette::PANEL)
                            .items_center()
                            .justify_center()
                            .child(empty_state(
                                IconName::History,
                                app.t("暂无历史归档", "No log archives"),
                                app.t(
                                    "开启记录后按日保存的日志会显示在这里。",
                                    "Daily log files appear here after recording starts.",
                                ),
                                None,
                            ))
                            .into_element()
                    } else {
                        let busy = app.client().pending() > 0;
                        let items: Vec<AnyElement> = recording
                            .archives
                            .iter()
                            .map(|arch| {
                                let fname = arch.file_name.clone();
                                let fname_exp = fname.clone();
                                let app_exp = app.clone();
                                let fname_del = fname.clone();
                                let app_del = app.clone();
                                let ts = format_timestamp(&arch.updated_at);
                                let meta_ts = if ts == "—" {
                                    if arch.date.is_empty() {
                                        "—"
                                    } else {
                                        arch.date.as_str()
                                    }
                                } else {
                                    ts.as_str()
                                };
                                let menu = menu_trigger_button(
                                    format!("archive-menu-{fname}"),
                                    fname.clone(),
                                    if arch.active {
                                        Some(app.t("当前正在写入", "Currently recording"))
                                    } else {
                                        None
                                    },
                                    vec![
                                        MenuCommand {
                                            id: format!("archive-export-{fname}"),
                                            label: app.t("导出日志文件…", "Export log…"),
                                            icon: IconName::Download,
                                            danger: false,
                                            disabled: busy,
                                            disabled_reason: None,
                                            run: Rc::new(move || {
                                                let notice = app_exp.t(
                                                    &format!("日志已导出：{fname_exp}"),
                                                    &format!("Log exported: {fname_exp}"),
                                                );
                                                let client = app_exp.client().clone();
                                                let name = fname_exp.clone();
                                                app_exp.client().spawn_task(async move {
                                                    client
                                                        .export_log(&name, None, Some(notice))
                                                        .await;
                                                });
                                            }),
                                        },
                                        MenuCommand {
                                            id: format!("archive-delete-{fname}"),
                                            label: app.t("删除归档…", "Delete archive…"),
                                            icon: IconName::Trash2,
                                            danger: true,
                                            disabled: arch.active || busy,
                                            disabled_reason: if arch.active {
                                                Some(app.t("正在写入，不可删除", "Active file"))
                                            } else {
                                                None
                                            },
                                            run: Rc::new(move || {
                                                let title = app_del.t(
                                                    &format!("删除“{fname_del}”？"),
                                                    &format!("Delete “{fname_del}”?"),
                                                );
                                                let notice = app_del.t(
                                                    &format!("日志已删除：{fname_del}"),
                                                    &format!("Log deleted: {fname_del}"),
                                                );
                                                let client = app_del.client().clone();
                                                let name = fname_del.clone();
                                                app_del.request_confirm(ConfirmRequest {
                                                    title,
                                                    description: None,
                                                    action_label: app_del
                                                        .t("删除日志", "Delete log"),
                                                    cancel_label: app_del.t("取消", "Cancel"),
                                                    danger: true,
                                                    on_confirm: Rc::new(move || {
                                                        let client = client.clone();
                                                        let client_sp = client.clone();
                                                        let name = name.clone();
                                                        let notice = notice.clone();
                                                        client_sp.spawn_task(async move {
                                                            client
                                                                .run_raw(
                                                                    "logs.deleteArchive",
                                                                    json!({ "fileName": name }),
                                                                    Some(notice),
                                                                )
                                                                .await;
                                                        });
                                                    }),
                                                });
                                            }),
                                        },
                                    ],
                                );

                                let mut title_row = view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .child(
                                        text(fname)
                                            .flex_shrink(1.0)
                                            .min_w(px(0.0))
                                            .number_of_lines(1u32)
                                            .text_size(px(font_sm()))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::TEXT),
                                    );
                                if arch.active {
                                    title_row = title_row.child(badge(
                                        None,
                                        StatusTone::Brand,
                                        app.t("正在写入", "Recording"),
                                    ));
                                }

                                view()
                                    .min_h(px(56.0))
                                    .px(px(14.0))
                                    .py(px(10.0))
                                    .gap(px(spacing::MD))
                                    .flex_row()
                                    .items_center()
                                    .border_b_1()
                                    .border_b_color(Palette::LINE)
                                    .bg(Palette::PANEL)
                                    .child(icon_tile(IconName::FileText, false))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(title_row)
                                            .child(
                                                text(format!(
                                                    "{} · {meta_ts}",
                                                    format_bytes(arch.bytes as f64)
                                                ))
                                                .number_of_lines(1u32)
                                                .text_size(px(font_note()))
                                                .text_color(Palette::MUTED)
                                                .tabular_nums(),
                                            ),
                                    )
                                    .child(menu)
                                    .into_element()
                            })
                            .collect();
                        scroll()
                            .test_id("logs-archives-list")
                            .flex_1()
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(Palette::BORDER)
                            .bg(Palette::PANEL)
                            .overflow_hidden()
                            .child(view().w_full().flex_col().children(items))
                            .into_element()
                    };

                    let content_area: AnyElement = if show_history {
                        archive_list_el
                    } else if show_desktop_inspector || split_pad {
                        let inspector_el = match active_log {
                            Some(entry) => view()
                                .test_id("logs-inspector")
                                .w(px(330.0))
                                .flex_shrink_0()
                                .rounded(px(radius_card()))
                                .border_curve(BorderCurve::Continuous)
                                .border_1()
                                .border_color(Palette::BORDER)
                                .bg(Palette::PANEL)
                                .overflow_hidden()
                                .child(scroll().flex_1().child(view().p(px(spacing::LG)).child(
                                    log_inspector_content(
                                        &entry,
                                        sel_entry.map(|_| {
                                            Box::new(move || selected.set(None)) as Box<dyn Fn()>
                                        }),
                                    ),
                                )))
                                .into_element(),
                            None => view()
                                .w(px(330.0))
                                .flex_shrink_0()
                                .child(list_surface(
                                    None,
                                    vec![empty_state(
                                        IconName::ScrollText,
                                        app.t("未选择日志", "No log selected"),
                                        app.t(
                                            "在左侧点按任一条日志以查看详情。",
                                            "Select a log entry on the left to inspect.",
                                        ),
                                        None,
                                    )],
                                ))
                                .into_element(),
                        };
                        view()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex_row()
                            .gap(px(layout.gap))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_col()
                                    .child(log_stream_el),
                            )
                            .child(inspector_el)
                            .into_element()
                    } else {
                        log_stream_el
                    };

                    content_area
                })),
        )
        .child(log_sheet)
        .into_element()
}
