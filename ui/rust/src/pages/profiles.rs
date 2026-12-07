use std::collections::BTreeMap;
use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::model::{
    AuthMethod, ConnectionLifecycle, ConnectionProfile, EncodedQrData, QrImageData,
};
use crate::ui::context::{ConfirmRequest, Page, use_app};
use crate::ui::controls::{
    ActionProps, ActionTone, MenuCommand, TabOption, action_button, actions_row, dialog_overlay,
    icon_button, menu_trigger_button, search_field, segmented_tabs,
};
use crate::ui::icons::{IconName, icon};
use crate::ui::surface::{
    ListRowProps, alert, badge, body_container, card, detail, empty_state, list_row, list_surface,
    separator,
};
use crate::ui::tokens::{Palette, StatusTone, font_note, font_sm, radius, radius_card, spacing};

fn auth_method_label(method: AuthMethod, is_zh: bool) -> &'static str {
    match method {
        AuthMethod::Certificate => {
            if is_zh {
                "客户端证书"
            } else {
                "Certificate"
            }
        }
        AuthMethod::PasswordAndCertificate => {
            if is_zh {
                "密码与证书"
            } else {
                "Password + Cert"
            }
        }
        AuthMethod::Saml => {
            if is_zh {
                "网页单点登录"
            } else {
                "Web SSO"
            }
        }
        AuthMethod::Password => {
            if is_zh {
                "账号密码"
            } else {
                "Password"
            }
        }
    }
}

pub fn profiles_page() -> AnyElement {
    let app = use_app();
    let page_owner = Owner::current();
    let query = signal(String::new());
    let tab = signal("all".to_owned());
    let inspected_id = signal(String::new());
    let qr_target = signal(None::<ConnectionProfile>);
    let qr_image = signal(None::<QrImageData>);
    let qr_loading = signal(false);
    let qr_seq = signal(0u64);
    let optimistic_active_id = signal(None::<String>);
    let optimistic_favorites = signal(BTreeMap::<String, bool>::new());

    let open_qr_export: Rc<dyn Fn(ConnectionProfile)> = {
        let app_qr = app.clone();
        Rc::new(move |profile: ConnectionProfile| {
            if qr_loading.get_untracked() {
                return;
            }
            let seq = qr_seq.get_untracked() + 1;
            qr_seq.set(seq);
            qr_loading.set(true);
            let client = app_qr.client().clone();
            let po_qr = page_owner;
            app_qr.client().spawn_task(async move {
                let encoded: Option<EncodedQrData> = client
                    .run_typed("profiles.encodeQr", json!({ "id": profile.id }), None)
                    .await;
                if !po_qr.is_live() || qr_seq.get_untracked() != seq {
                    return;
                }
                if let Some(enc) = encoded
                    && !enc.payload.is_empty()
                    && let Some(img) = client.generate_qr(&enc.payload).await
                    && po_qr.is_live()
                    && qr_seq.get_untracked() == seq
                {
                    batch(|| {
                        qr_image.set(Some(img));
                        qr_target.set(Some(profile));
                    });
                }
                if po_qr.is_live() && qr_seq.get_untracked() == seq {
                    qr_loading.set(false);
                }
            });
        })
    };

    let delete_profile: Rc<dyn Fn(ConnectionProfile)> = {
        let app_del = app.clone();
        Rc::new(move |profile: ConnectionProfile| {
            let title = app_del.t(
                &format!("删除“{}”？", profile.name),
                &format!("Delete “{}”?", profile.name),
            );
            let desc = app_del.t(
                "将移除此服务器配置及不再引用的本地证书副本。",
                "This removes the profile and any unreferenced certificate copies.",
            );
            let action_label = app_del.t("删除", "Delete");
            let cancel_label = app_del.t("取消", "Cancel");
            let notice = app_del.t("配置已删除", "Connection deleted");
            let client = app_del.client().clone();
            let id = profile.id.clone();
            app_del.request_confirm(ConfirmRequest {
                title,
                description: Some(desc),
                action_label,
                cancel_label,
                danger: true,
                on_confirm: Rc::new(move || {
                    let client = client.clone();
                    let client_sp = client.clone();
                    let id = id.clone();
                    let notice = notice.clone();
                    client_sp.spawn_task(async move {
                        client
                            .run_raw("profiles.delete", json!({ "id": id }), Some(notice))
                            .await;
                    });
                }),
            });
        })
    };

    let select_profile: Rc<dyn Fn(String, bool, String)> = {
        let app_sel = app.clone();
        Rc::new(
            move |target_id: String, live_or_busy: bool, current_active: String| {
                if target_id == current_active || live_or_busy {
                    return;
                }
                optimistic_active_id.set(Some(target_id.clone()));
                let client = app_sel.client().clone();
                let po_sel = page_owner;
                app_sel.client().spawn_task(async move {
                    client
                        .run_raw("profiles.select", json!({ "id": target_id }), None)
                        .await;
                    if po_sel.is_live()
                        && optimistic_active_id.get_untracked().as_deref()
                            == Some(target_id.as_str())
                    {
                        optimistic_active_id.set(None);
                    }
                });
            },
        )
    };

    let toggle_favorite: Rc<dyn Fn(ConnectionProfile, bool)> = {
        let app_fav = app.clone();
        Rc::new(move |profile: ConnectionProfile, next: bool| {
            let id = profile.id.clone();
            optimistic_favorites.update(|m| {
                m.insert(id.clone(), next);
            });
            let client = app_fav.client().clone();
            let po_fav = page_owner;
            app_fav.client().spawn_task(async move {
                client
                    .run_raw("profiles.toggleFavorite", json!({ "id": id }), None)
                    .await;
                if po_fav.is_live() {
                    optimistic_favorites.update(|m| {
                        m.remove(&id);
                    });
                }
            });
        })
    };

    let app_main = app.clone();
    let open_qr_main = open_qr_export.clone();
    let delete_main = delete_profile.clone();
    let select_main = select_profile.clone();
    let toggle_main = toggle_favorite.clone();

    let qr_modal = {
        let app_qr_modal = app.clone();
        dynamic(move || {
            let target = qr_target.get()?;
            let img = qr_image.get()?;
            let win_w = window().width.0;
            let qr_dim = (win_w - 104.0).clamp(160.0, 220.0);
            let app_save = app_qr_modal.clone();
            let target_name = target.name.clone();
            let png_b64 = img.png_base64.clone();
            let save_notice = app_qr_modal.t("二维码图片已保存", "QR image saved");

            Some(dialog_overlay(
                app_qr_modal.t("连接二维码", "Connection QR code"),
                Some(target.name),
                if is_desktop() { 400.0 } else { 440.0 },
                move || {
                    batch(|| {
                        qr_target.set(None);
                        qr_image.set(None);
                    });
                },
                vec![
                    view()
                        .w_full()
                        .flex_col()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            view()
                                .p(px(12.0))
                                .rounded(px(radius::LG))
                                .border_curve(BorderCurve::Continuous)
                                .bg(rgb(0xffffff))
                                .border_1()
                                .border_color(Palette::BORDER)
                                .child(
                                    image(img.source)
                                        .test_id("profile-qr-image")
                                        .w(px(qr_dim))
                                        .h(px(qr_dim)),
                                ),
                        )
                        .child(alert(
                            None,
                            StatusTone::Warning,
                            None,
                            app_qr_modal.t(
                                "此二维码包含已保存的凭据，请仅分享给可信对象。",
                                "This QR code contains saved credentials. Share only with trusted recipients.",
                            ),
                            None,
                        ))
                        .into_element(),
                ],
                Some(actions_row(
                    false,
                    vec![action_button(
                        ActionProps::new(
                            app_qr_modal.t("保存二维码图片", "Save QR image"),
                            move || {
                                let client = app_save.client().clone();
                                let n = target_name.clone();
                                let b = png_b64.clone();
                                let msg = save_notice.clone();
                                app_save.client().spawn_task(async move {
                                    client.export_qr(&n, &b, Some(msg)).await;
                                });
                            },
                        )
                        .id("export-profile-qr")
                        .tone(ActionTone::Primary)
                        .icon(IconName::Download)
                        .loading(app_qr_modal.client().is_pending("platform.exportQr")),
                    )],
                )),
            ))
        })
    };

    let has_profiles_memo = computed({
        let app_hp = app_main.clone();
        move || {
            app_hp
                .client()
                .profiles()
                .is_some_and(|d| !d.profiles.is_empty())
        }
    });
    let master_detail_memo = computed({
        let app_md = app_main.clone();
        move || app_md.route_layout(Page::Profiles).master_detail
    });

    let build_filter_bar = {
        let app_fb = app_main.clone();
        move || -> AnyElement {
            let app_tabs = app_fb.clone();
            let app_search = app_fb.clone();
            view()
                .flex_row()
                .items_center()
                .gap(px(spacing::SM))
                .flex_wrap()
                .child(dynamic(move || {
                    let profiles_data = app_tabs.client().profiles();
                    let profiles: Vec<ConnectionProfile> = profiles_data
                        .as_ref()
                        .map(|d| d.profiles.clone())
                        .unwrap_or_default();
                    let fav_overrides = optimistic_favorites.get();
                    let fav_count = profiles
                        .iter()
                        .filter(|item| {
                            fav_overrides
                                .get(&item.id)
                                .copied()
                                .unwrap_or(item.favorite)
                        })
                        .count();
                    let cur_tab = tab.get();
                    segmented_tabs(
                        "profiles-tab",
                        &cur_tab,
                        false,
                        is_desktop(),
                        vec![
                            TabOption {
                                value: "all".to_owned(),
                                label: app_tabs.t("全部", "All"),
                                count: Some(profiles.len()),
                            },
                            TabOption {
                                value: "favorites".to_owned(),
                                label: app_tabs.t("收藏", "Favorites"),
                                count: Some(fav_count),
                            },
                        ],
                        Rc::new(move |next| tab.set(next)),
                    )
                }))
                .child(view().flex_1().min_w(px(160.0)).child(search_field(
                    "profiles-search",
                    app_search.t("搜索名称或服务器", "Search name or server"),
                    move || query.get(),
                    move |v| query.set(v),
                )))
                .into_element()
        }
    };

    view()
        .flex_1()
        .flex_col()
        .child(
            scroll()
                .test_id("profiles-scroll")
                .flex_1()
                .child(dynamic(move || {
                    let is_master_detail = master_detail_memo.get();
                    let has_profiles = has_profiles_memo.get();
                    let layout = app_main.route_layout(Page::Profiles);

                    let list_body = dynamic({
                        let app_main = app_main.clone();
                        let open_qr_main = open_qr_main.clone();
                        let delete_main = delete_main.clone();
                        let select_main = select_main.clone();
                        let toggle_main = toggle_main.clone();
                        move || {
                            let status = app_main.client().status();
                            let profiles_data = app_main.client().profiles();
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
                                .unwrap_or_default();
                            let fav_overrides = optimistic_favorites.get();
                            let is_fav = |item: &ConnectionProfile| -> bool {
                                fav_overrides
                                    .get(&item.id)
                                    .copied()
                                    .unwrap_or(item.favorite)
                            };
                            let lifecycle = status
                                .as_ref()
                                .map(|s| s.lifecycle)
                                .unwrap_or(ConnectionLifecycle::Disconnected);
                            let live_or_busy = lifecycle.is_busy() || lifecycle.is_connected();
                            let layout = app_main.route_layout(Page::Profiles);

                            let q_raw = query.get();
                            let q_lower = q_raw.trim().to_ascii_lowercase();
                            let cur_tab = tab.get();
                            let fav_only = cur_tab == "favorites";

                            let filtered: Vec<ConnectionProfile> = profiles
                                .iter()
                                .filter(|item| {
                                    if fav_only && !is_fav(item) {
                                        return false;
                                    }
                                    if q_lower.is_empty() {
                                        return true;
                                    }
                                    item.name.to_ascii_lowercase().contains(&q_lower)
                                        || item.server.to_ascii_lowercase().contains(&q_lower)
                                        || item.group.to_ascii_lowercase().contains(&q_lower)
                                        || item.username.to_ascii_lowercase().contains(&q_lower)
                                })
                                .cloned()
                                .collect();

                            let cur_inspected = inspected_id.get();
                            let inspected = filtered
                                .iter()
                                .find(|p| p.id == cur_inspected)
                                .or_else(|| filtered.iter().find(|p| p.id == active_id))
                                .or_else(|| filtered.first())
                                .cloned();

                            let mut list_pane_children: Vec<AnyElement> = Vec::new();

                            let row_els: Vec<AnyElement> = if filtered.is_empty() {
                                let has_filter = !q_raw.is_empty() || fav_only;
                                let empty_btn = if has_filter {
                                    action_button(
                                        ActionProps::new(
                                            app_main.t("清除筛选", "Clear filters"),
                                            move || {
                                                batch(|| {
                                                    query.set(String::new());
                                                    tab.set("all".to_owned());
                                                });
                                            },
                                        )
                                        .small()
                                        .tone(ActionTone::Secondary),
                                    )
                                } else {
                                    let app_add = app_main.clone();
                                    action_button(
                                        ActionProps::new(
                                            app_main.t("新建连接", "New connection"),
                                            move || app_add.open_profile_editor(None),
                                        )
                                        .id("profiles-empty-add")
                                        .tone(ActionTone::Primary)
                                        .small()
                                        .icon(IconName::Plus),
                                    )
                                };
                                vec![empty_state(
                                    IconName::Server,
                                    if has_filter {
                                        app_main.t("没有匹配的配置", "No matching connections")
                                    } else {
                                        app_main.t("暂无连接配置", "No connections yet")
                                    },
                                    if has_filter {
                                        app_main.t(
                                            "调整搜索词或切换分类查看。",
                                            "Try a different filter.",
                                        )
                                    } else {
                                        app_main.t(
                                            "新建一个服务器配置以开始安全连接。",
                                            "Create a server profile to get started.",
                                        )
                                    },
                                    Some(empty_btn),
                                )]
                            } else {
                                let total = filtered.len();
                                filtered
                                    .iter()
                                    .enumerate()
                                    .map(|(idx, item)| {
                                        let is_active = item.id == active_id;
                                        let favored = is_fav(item);
                                        let is_inspected = layout.master_detail
                                            && inspected
                                                .as_ref()
                                                .is_some_and(|ins| ins.id == item.id);
                                        let locked = is_active && live_or_busy;

                                        let badge_el = if is_active {
                                            let (lbl, tone) = if lifecycle.is_connected() {
                                                (
                                                    app_main.t("已连接", "Connected"),
                                                    StatusTone::Success,
                                                )
                                            } else if lifecycle.is_reconnecting() {
                                                (
                                                    app_main.t("重连中", "Reconnecting"),
                                                    StatusTone::Warning,
                                                )
                                            } else {
                                                (app_main.t("当前", "Active"), StatusTone::Brand)
                                            };
                                            Some(badge(None, tone, lbl))
                                        } else if item.managed_by_server.is_some() {
                                            Some(badge(
                                                None,
                                                StatusTone::Neutral,
                                                app_main.t("服务器下发", "Managed"),
                                            ))
                                        } else {
                                            None
                                        };

                                        let mut cmds = Vec::new();
                                        {
                                            let sel = select_main.clone();
                                            let pid = item.id.clone();
                                            let aid = active_id.clone();
                                            cmds.push(MenuCommand {
                                                id: format!("profile-select-{}", item.id),
                                                label: app_main.t("设为当前连接", "Set as active"),
                                                icon: IconName::Check,
                                                danger: false,
                                                disabled: is_active || live_or_busy,
                                                disabled_reason: if live_or_busy {
                                                    Some(
                                                        app_main
                                                            .t("请先断开连接", "Disconnect first"),
                                                    )
                                                } else {
                                                    None
                                                },
                                                run: Rc::new(move || {
                                                    sel(pid.clone(), live_or_busy, aid.clone())
                                                }),
                                            });
                                        }
                                        {
                                            let app_ed = app_main.clone();
                                            let pid = item.id.clone();
                                            cmds.push(MenuCommand {
                                                id: format!("profile-edit-{}", item.id),
                                                label: app_main.t("编辑配置", "Edit"),
                                                icon: IconName::FilePenLine,
                                                danger: false,
                                                disabled: locked,
                                                disabled_reason: if locked {
                                                    Some(
                                                        app_main
                                                            .t("请先断开连接", "Disconnect first"),
                                                    )
                                                } else {
                                                    None
                                                },
                                                run: Rc::new(move || {
                                                    app_ed.open_profile_editor(Some(pid.clone()))
                                                }),
                                            });
                                        }
                                        {
                                            let tog = toggle_main.clone();
                                            let p = item.clone();
                                            cmds.push(MenuCommand {
                                                id: format!("profile-favorite-{}", item.id),
                                                label: if favored {
                                                    app_main.t("取消收藏", "Remove favorite")
                                                } else {
                                                    app_main.t("收藏", "Add to favorites")
                                                },
                                                icon: if favored {
                                                    IconName::StarFilled
                                                } else {
                                                    IconName::Star
                                                },
                                                danger: false,
                                                disabled: false,
                                                disabled_reason: None,
                                                run: Rc::new(move || tog(p.clone(), !favored)),
                                            });
                                        }
                                        if app_main.client().can_generate_qr() {
                                            let oq = open_qr_main.clone();
                                            let p = item.clone();
                                            cmds.push(MenuCommand {
                                                id: format!("profile-qr-{}", item.id),
                                                label: app_main.t("导出二维码…", "Export QR…"),
                                                icon: IconName::QrCode,
                                                danger: false,
                                                disabled: false,
                                                disabled_reason: None,
                                                run: Rc::new(move || oq(p.clone())),
                                            });
                                        }
                                        {
                                            let del = delete_main.clone();
                                            let p = item.clone();
                                            cmds.push(MenuCommand {
                                                id: format!("profile-delete-{}", item.id),
                                                label: app_main.t("删除配置…", "Delete…"),
                                                icon: IconName::Trash2,
                                                danger: true,
                                                disabled: locked,
                                                disabled_reason: if locked {
                                                    Some(
                                                        app_main
                                                            .t("请先断开连接", "Disconnect first"),
                                                    )
                                                } else {
                                                    None
                                                },
                                                run: Rc::new(move || del(p.clone())),
                                            });
                                        }

                                        let star_btn = {
                                            let tog = toggle_main.clone();
                                            let p = item.clone();
                                            icon_button(
                                                Some(&format!("profile-star-{}", item.id)),
                                                if favored {
                                                    IconName::StarFilled
                                                } else {
                                                    IconName::Star
                                                },
                                                if favored {
                                                    app_main.t("取消收藏", "Unfavorite")
                                                } else {
                                                    app_main.t("收藏", "Favorite")
                                                },
                                                true,
                                                if favored {
                                                    Palette::ACCENT
                                                } else {
                                                    Palette::FAINT
                                                },
                                                false,
                                                move || tog(p.clone(), !favored),
                                            )
                                        };

                                        let menu_btn = menu_trigger_button(
                                            format!("profile-menu-{}", item.id),
                                            item.name.clone(),
                                            Some(item.server.clone()),
                                            cmds,
                                        );

                                        let mut row = ListRowProps::new(item.name.clone());
                                        row.id = Some(format!("profile-row-{}", item.id));
                                        row.icon = Some(if favored {
                                            IconName::StarFilled
                                        } else {
                                            IconName::Server
                                        });
                                        row.subtitle = Some(item.server.clone());
                                        row.selected =
                                            is_inspected || (!layout.master_detail && is_active);
                                        row.divider = idx + 1 < total;
                                        row.badge = badge_el;
                                        row.trailing = Some(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(2.0))
                                                .child(star_btn)
                                                .child(menu_btn)
                                                .into_element(),
                                        );
                                        let pid = item.id.clone();
                                        let aid = active_id.clone();
                                        let sel = select_main.clone();
                                        let app_row = app_main.clone();
                                        let md = layout.master_detail;
                                        row.on_press = Some(Box::new(move || {
                                            if md {
                                                inspected_id.set(pid.clone());
                                            } else if !live_or_busy {
                                                sel(pid.clone(), live_or_busy, aid.clone());
                                            } else {
                                                app_row.open_profile_editor(Some(pid.clone()));
                                            }
                                        }));
                                        list_row(row)
                                    })
                                    .collect()
                            };

                            list_pane_children.push(list_surface(Some("profiles-list"), row_els));

                            if !layout.master_detail
                                && !profiles.is_empty()
                                && app_main.client().can_generate_qr()
                            {
                                let target_prof = profiles
                                    .iter()
                                    .find(|p| p.id == active_id)
                                    .or_else(|| profiles.first())
                                    .cloned();
                                if let Some(target) = target_prof {
                                    let oq = open_qr_main.clone();
                                    list_pane_children.push(
                                view()
                                    .test_id("profiles-qr-migration-card")
                                    .role(AccessibilityRole::Button)
                                    .label(app_main.t(
                                        "二维码快速迁移配置",
                                        "Quick QR migration",
                                    ))
                                    .flex_row()
                                    .items_center()
                                    .gap(px(spacing::MD))
                                    .px(px(spacing::LG))
                                    .py(px(14.0))
                                    .rounded(px(radius_card()))
                                    .border_curve(BorderCurve::Continuous)
                                    .border_1()
                                    .border_color(Palette::BORDER)
                                    .bg(Palette::PANEL)
                                    .cursor_pointer()
                                    .hover(|s| s.bg(Palette::hover()))
                                    .active(|s| s.bg(Palette::SOFT))
                                    .on_press(move || oq(target.clone()))
                                    .child(
                                        view()
                                            .w(px(48.0))
                                            .h(px(48.0))
                                            .rounded(px(radius::LG))
                                            .border_curve(BorderCurve::Continuous)
                                            .border_1()
                                            .border_color(Palette::LINE)
                                            .bg(Palette::INSET)
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .child(icon(IconName::QrCode, 26.0, Palette::TEXT)),
                                    )
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(
                                                text(app_main.t(
                                                    "二维码快速迁移配置",
                                                    "Quick QR migration",
                                                ))
                                                .number_of_lines(1u32)
                                                .text_size(px(font_sm()))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(Palette::TEXT),
                                            )
                                            .child(
                                                text(app_main.t(
                                                    "导出当前配置二维码，扫码即刻导入",
                                                    "Export active profile QR to scan and import",
                                                ))
                                                .number_of_lines(1u32)
                                                .text_size(px(font_note()))
                                                .text_color(Palette::MUTED),
                                            ),
                                    )
                                    .child(icon(IconName::ChevronRight, 16.0, Palette::FAINT))
                                    .into_element(),
                            );
                                }
                            }

                            view()
                                .w_full()
                                .flex_col()
                                .gap(px(spacing::MD))
                                .children(list_pane_children)
                        }
                    });

                    let mut left_children: Vec<AnyElement> = Vec::new();
                    if has_profiles {
                        left_children.push(build_filter_bar());
                    }
                    left_children.push(list_body);

                    let list_pane = view()
                        .w_full()
                        .flex_col()
                        .gap(px(spacing::MD))
                        .children(left_children)
                        .into_element();

                    if !is_master_detail {
                        return body_container(vec![list_pane]);
                    }

                    let detail_pane = dynamic({
                        let app_main = app_main.clone();
                        let open_qr_main = open_qr_main.clone();
                        let delete_main = delete_main.clone();
                        let select_main = select_main.clone();
                        move || {
                            let status = app_main.client().status();
                            let profiles_data = app_main.client().profiles();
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
                                .unwrap_or_default();
                            let fav_overrides = optimistic_favorites.get();
                            let is_fav = |item: &ConnectionProfile| -> bool {
                                fav_overrides
                                    .get(&item.id)
                                    .copied()
                                    .unwrap_or(item.favorite)
                            };
                            let lifecycle = status
                                .as_ref()
                                .map(|s| s.lifecycle)
                                .unwrap_or(ConnectionLifecycle::Disconnected);
                            let live_or_busy = lifecycle.is_busy() || lifecycle.is_connected();
                            let is_zh = app_main.is_zh();

                            let q_raw = query.get();
                            let q_lower = q_raw.trim().to_ascii_lowercase();
                            let fav_only = tab.get() == "favorites";
                            let filtered: Vec<ConnectionProfile> = profiles
                                .iter()
                                .filter(|item| {
                                    if fav_only && !is_fav(item) {
                                        return false;
                                    }
                                    if q_lower.is_empty() {
                                        return true;
                                    }
                                    item.name.to_ascii_lowercase().contains(&q_lower)
                                        || item.server.to_ascii_lowercase().contains(&q_lower)
                                        || item.group.to_ascii_lowercase().contains(&q_lower)
                                        || item.username.to_ascii_lowercase().contains(&q_lower)
                                })
                                .cloned()
                                .collect();
                            let cur_inspected = inspected_id.get();
                            let inspected = filtered
                                .iter()
                                .find(|p| p.id == cur_inspected)
                                .or_else(|| filtered.iter().find(|p| p.id == active_id))
                                .or_else(|| filtered.first())
                                .cloned();

                            match inspected {
                                None => list_surface(
                                    None,
                                    vec![empty_state(
                                        IconName::Server,
                                        app_main.t("未选择配置", "No connection selected"),
                                        app_main.t(
                                            "在左侧选择任一配置查看详情或编辑。",
                                            "Select a connection on the left to view or edit.",
                                        ),
                                        None,
                                    )],
                                ),
                                Some(item) => {
                                    let is_active = item.id == active_id;
                                    let locked = is_active && live_or_busy;
                                    let right_badge = if is_active {
                                        let (lbl, tone) = if lifecycle.is_connected() {
                                            (app_main.t("已连接", "Connected"), StatusTone::Success)
                                        } else if lifecycle.is_reconnecting() {
                                            (
                                                app_main.t("重连中", "Reconnecting"),
                                                StatusTone::Warning,
                                            )
                                        } else {
                                            (app_main.t("当前配置", "Active"), StatusTone::Brand)
                                        };
                                        Some(badge(None, tone, lbl))
                                    } else if is_fav(&item) {
                                        Some(badge(
                                            Some("detail-favorite-badge"),
                                            StatusTone::Brand,
                                            app_main.t("已收藏", "Favorite"),
                                        ))
                                    } else {
                                        None
                                    };

                                    let mut rows = vec![
                                        detail(
                                            app_main.t("认证方式", "Sign-in method"),
                                            auth_method_label(item.auth_method, is_zh),
                                            None,
                                            false,
                                        ),
                                        separator(),
                                        detail(
                                            app_main.t("认证分组", "Group"),
                                            if item.group.is_empty() {
                                                app_main.t("默认", "Default")
                                            } else {
                                                item.group.clone()
                                            },
                                            None,
                                            false,
                                        ),
                                        separator(),
                                        detail(
                                            app_main.t("用户名", "Username"),
                                            if item.username.is_empty() {
                                                "—".to_owned()
                                            } else {
                                                item.username.clone()
                                            },
                                            None,
                                            false,
                                        ),
                                        separator(),
                                        detail(
                                            app_main.t("路由策略", "Routing"),
                                            if item.force_global {
                                                app_main.t("全局路由", "Full tunnel")
                                            } else {
                                                app_main.t("自动分流", "Auto split")
                                            },
                                            None,
                                            false,
                                        ),
                                        separator(),
                                        detail(
                                            app_main.t("自动重连", "Auto reconnect"),
                                            if item.connect_on_demand {
                                                app_main.t("已开启", "Enabled")
                                            } else {
                                                app_main.t("已关闭", "Off")
                                            },
                                            None,
                                            false,
                                        ),
                                    ];
                                    if item.managed_by_server.is_some() {
                                        rows.push(separator());
                                        rows.push(detail(
                                            app_main.t("配置来源", "Source"),
                                            app_main.t("服务器下发", "Server-managed"),
                                            None,
                                            false,
                                        ));
                                    }
                                    rows.push(separator());

                                    let mut btns = Vec::new();
                                    if !is_active {
                                        let sel = select_main.clone();
                                        let pid = item.id.clone();
                                        let aid = active_id.clone();
                                        btns.push(action_button(
                                            ActionProps::new(
                                                app_main.t("设为当前", "Set active"),
                                                move || sel(pid.clone(), live_or_busy, aid.clone()),
                                            )
                                            .id("detail-select-profile")
                                            .tone(ActionTone::Primary)
                                            .small()
                                            .icon(IconName::Check)
                                            .disabled(live_or_busy),
                                        ));
                                    }
                                    {
                                        let app_ed = app_main.clone();
                                        let pid = item.id.clone();
                                        btns.push(action_button(
                                            ActionProps::new(
                                                app_main.t("编辑", "Edit"),
                                                move || {
                                                    app_ed.open_profile_editor(Some(pid.clone()));
                                                },
                                            )
                                            .id("detail-edit-profile")
                                            .tone(ActionTone::Secondary)
                                            .small()
                                            .icon(IconName::FilePenLine)
                                            .disabled(locked),
                                        ));
                                    }
                                    if app_main.client().can_generate_qr() {
                                        let oq = open_qr_main.clone();
                                        let p = item.clone();
                                        btns.push(action_button(
                                            ActionProps::new(
                                                app_main.t("二维码", "QR"),
                                                move || {
                                                    oq(p.clone());
                                                },
                                            )
                                            .id("detail-qr-profile")
                                            .tone(ActionTone::Secondary)
                                            .small()
                                            .icon(IconName::QrCode)
                                            .loading(qr_loading.get()),
                                        ));
                                    }
                                    {
                                        let del = delete_main.clone();
                                        let p = item.clone();
                                        btns.push(action_button(
                                            ActionProps::new(
                                                app_main.t("删除", "Delete"),
                                                move || {
                                                    del(p.clone());
                                                },
                                            )
                                            .id("detail-delete-profile")
                                            .tone(ActionTone::Danger)
                                            .small()
                                            .icon(IconName::Trash2)
                                            .disabled(locked),
                                        ));
                                    }
                                    rows.push(actions_row(true, btns));

                                    card(
                                        Some("profile-detail-card"),
                                        Some(item.name.into()),
                                        Some(item.server.into()),
                                        right_badge,
                                        rows,
                                    )
                                }
                            }
                        }
                    });

                    body_container(vec![
                        view()
                            .test_id("profiles-master-detail")
                            .w_full()
                            .flex_row()
                            .gap(px(layout.gap))
                            .items_start()
                            .child(
                                view()
                                    .w(px(layout.collection))
                                    .flex_shrink_0()
                                    .min_w(px(0.0))
                                    .child(list_pane),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(layout.detail_min))
                                    .child(detail_pane),
                            )
                            .into_element(),
                    ])
                })),
        )
        .child(qr_modal)
        .into_element()
}
