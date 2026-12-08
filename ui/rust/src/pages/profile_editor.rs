use std::collections::BTreeSet;
use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::locale::file_basename;
use crate::model::{
    AuthFieldChoice, AuthGroupDiscovery, AuthMethod, ConnectionProfile, SoftwareToken,
    SplitTunnelMode,
};
use crate::ui::context::use_app;
use crate::ui::controls::{
    ActionProps, ActionTone, FieldProps, action_button, actions_row, check_row, select_field,
    text_field,
};
use crate::ui::icons::{IconName, icon, spinner};
use crate::ui::surface::{body_container, card, hint, separator};
use crate::ui::tokens::{Palette, control_field, radius_control, spacing};

fn server_looks_ready(server: &str) -> bool {
    let s = server.trim();
    s.len() >= 3 && !s.chars().any(char::is_whitespace) && !s.ends_with('.') && !s.ends_with('/')
}

pub fn profile_editor_page(profile_id: Option<String>) -> AnyElement {
    let app = use_app();

    let existing = profile_id.as_deref().and_then(|id| {
        app.client()
            .profiles()
            .and_then(|d| d.profiles.into_iter().find(|p| p.id == id))
    });
    let initial = existing.unwrap_or_default();
    let initial_for_guard = initial.clone();
    let initial_for_discard = initial.clone();

    let page_owner = Owner::current();
    let draft = signal(initial);
    let show_advanced = signal(false);
    let group_choices = signal(Vec::<AuthFieldChoice>::new());
    let group_loading = signal(false);
    let group_hint = signal(String::new());
    let saved_clean = signal(false);
    let discover_seq = signal(0u64);

    {
        let app_g = app.clone();
        app.set_draft_guard(
            Rc::new(move || {
                !saved_clean.get_untracked() && draft.get_untracked() != initial_for_guard
            }),
            Rc::new(move || draft.set(initial_for_discard.clone())),
        );
        cleanup(move || {
            app_g.clear_draft_guard();
        });
    }

    let reset_discovered_groups: Rc<dyn Fn()> = Rc::new(move || {
        discover_seq.set(discover_seq.get_untracked() + 1);
        batch(|| {
            group_loading.set(false);
            group_choices.set(Vec::new());
            group_hint.set(String::new());
        });
    });

    let discover_groups: Rc<dyn Fn()> = {
        let app_dg = app.clone();
        Rc::new(move || {
            if group_loading.get_untracked() {
                return;
            }
            let snapshot = draft.get_untracked();
            if !server_looks_ready(&snapshot.server) {
                app_dg.client().push_warning(app_dg.t(
                    "请先填写有效的服务器地址",
                    "Enter a valid server address first",
                ));
                return;
            }
            let seq = discover_seq.get_untracked() + 1;
            discover_seq.set(seq);
            group_loading.set(true);
            group_hint.set(String::new());
            let app_res = app_dg.clone();
            let po_dg = page_owner;
            app_dg.client().spawn_task(async move {
                let result: Option<AuthGroupDiscovery> = app_res
                    .client()
                    .run_typed(
                        "profiles.discoverGroups",
                        json!({ "profile": snapshot }),
                        None,
                    )
                    .await;
                if !po_dg.is_live() || discover_seq.get_untracked() != seq {
                    return;
                }
                group_loading.set(false);
                let Some(result) = result else {
                    return;
                };
                let mut seen = BTreeSet::new();
                let choices: Vec<AuthFieldChoice> = result
                    .groups
                    .into_iter()
                    .filter(|g| {
                        let key = g.name.trim().to_owned();
                        !key.is_empty() && seen.insert(key)
                    })
                    .collect();
                group_choices.set(choices.clone());
                if choices.is_empty() {
                    group_hint.set(app_res.t(
                        "该服务器未返回可选分组，留空将使用默认分组。",
                        "No selectable groups returned; leave empty to use the server default.",
                    ));
                    return;
                }
                let current_group = draft.get_untracked().group.trim().to_owned();
                let matched = choices
                    .iter()
                    .find(|g| g.name == current_group || g.label.trim() == current_group);
                if let Some(m) = matched {
                    let chosen = m.name.clone();
                    draft.update(|d| d.group = chosen);
                    group_hint.set(app_res.t(
                        &format!("已加载 {} 个可选分组。", choices.len()),
                        &format!("Loaded {} available groups.", choices.len()),
                    ));
                } else {
                    let fallback = result
                        .selected
                        .as_deref()
                        .and_then(|sel| choices.iter().find(|g| g.name == sel))
                        .or_else(|| choices.first());
                    if let Some(fb) = fallback {
                        let chosen = fb.name.clone();
                        draft.update(|d| d.group = chosen);
                        group_hint.set(if !current_group.is_empty() {
                            app_res.t(
                                "原分组不可用，已切换为服务器默认分组。",
                                "Previous group was unavailable; switched to server default.",
                            )
                        } else {
                            app_res.t(
                                &format!("已加载 {} 个可选分组。", choices.len()),
                                &format!("Loaded {} available groups.", choices.len()),
                            )
                        });
                    }
                }
            });
        })
    };

    let save_action: Rc<dyn Fn()> = {
        let app_save = app.clone();
        Rc::new(move || {
            let current = draft.get_untracked();
            if current.name.trim().is_empty() || current.server.trim().is_empty() {
                app_save.client().push_error(app_save.t(
                    "请填写配置名称和服务器地址",
                    "Name and server address are required",
                ));
                return;
            }
            let notice = app_save.t("配置已保存", "Connection saved");
            let app_done = app_save.clone();
            let po_save = page_owner;
            app_save.client().spawn_task(async move {
                let res = app_done
                    .client()
                    .run_raw("profiles.save", json!({ "profile": current }), Some(notice))
                    .await;
                if res.is_some() {
                    if po_save.is_live() {
                        saved_clean.set(true);
                    }
                    app_done.clear_draft_guard();
                    app_done.back();
                }
            });
        })
    };

    let pick_cert_field = move |kind: &'static str, apply: fn(&mut ConnectionProfile, String)| {
        let client = app.client().clone();
        let po_cert = page_owner;
        app.client().spawn_task(async move {
            if let Some(path) = client.pick_cert_file(kind).await
                && po_cert.is_live()
            {
                draft.update(|d| apply(d, path));
            }
        });
    };

    let app_ui = use_app();

    // Structural memos so typing into text fields NEVER rebuilds the form or
    // unmounts focused `<input>` elements.
    let auth_method_memo = computed(move || draft.get().auth_method);
    let token_mode_memo = computed(move || draft.get().software_token);
    let server_ready_memo = computed(move || server_looks_ready(&draft.get().server));
    let has_cert_memo = computed(move || !draft.get().certificate.is_empty());
    let has_key_memo = computed(move || !draft.get().private_key.is_empty());
    let has_ca_memo = computed(move || !draft.get().ca_certificate.is_empty());

    let app_basic = app_ui.clone();
    let app_adv = app_ui.clone();
    let app_foot = app_ui.clone();
    let pick_cert_basic = pick_cert_field.clone();
    let pick_cert_adv = pick_cert_field.clone();

    let reset_srv = reset_discovered_groups.clone();
    let reset_auth = reset_discovered_groups.clone();

    let basic_card = card(
        None,
        Some(app_basic.t("基本信息", "Connection").into()),
        None,
        None,
        vec![
            text_field(
                FieldProps::reactive(
                    "editor-name",
                    app_basic.t("名称", "Name"),
                    move || draft.get().name,
                    move |v| draft.update(|d| d.name = v),
                )
                .placeholder(app_basic.t("例如：公司总部", "e.g. Corporate HQ")),
            ),
            text_field(
                FieldProps::reactive(
                    "editor-server",
                    app_basic.t("服务器地址", "Server address"),
                    move || draft.get().server,
                    move |v| {
                        draft.update(|d| d.server = v);
                        reset_srv();
                    },
                )
                .placeholder("gateway.example.com")
                .keyboard_type(KeyboardType::Url),
            ),
            dynamic({
                let app_m = app_basic.clone();
                let reset_a = reset_auth.clone();
                move || {
                    let method = auth_method_memo.get();
                    let ra = reset_a.clone();
                    select_field(
                        "editor-auth-method",
                        &app_m.t("认证方式", "Sign-in method"),
                        false,
                        method.as_str().to_owned(),
                        vec![
                            ("password".to_owned(), app_m.t("账号密码", "Password")),
                            ("certificate".to_owned(), app_m.t("客户端证书", "Certificate")),
                            (
                                "passwordAndCertificate".to_owned(),
                                app_m.t("密码与证书", "Password + Certificate"),
                            ),
                            (
                                "saml".to_owned(),
                                app_m.t("网页单点登录 (SAML)", "Web SSO (SAML)"),
                            ),
                        ],
                        Rc::new(move |v| {
                            let next = AuthMethod::from_str_value(&v);
                            draft.update(|d| {
                                d.auth_method = next;
                                if next == AuthMethod::Saml {
                                    d.external_browser_auth = true;
                                }
                            });
                            ra();
                        }),
                    )
                }
            }),
            dynamic({
                let app_creds = app_basic.clone();
                let pick = pick_cert_basic.clone();
                move || {
                    let method = auth_method_memo.get();
                    let needs_password = matches!(
                        method,
                        AuthMethod::Password | AuthMethod::PasswordAndCertificate
                    );
                    let needs_cert = matches!(
                        method,
                        AuthMethod::Certificate | AuthMethod::PasswordAndCertificate
                    );
                    let mut els: Vec<AnyElement> = Vec::new();
                    if needs_password {
                        els.push(text_field(
                            FieldProps::reactive(
                                "editor-username",
                                app_creds.t("用户名", "Username"),
                                move || draft.get().username,
                                move |v| draft.update(|d| d.username = v),
                            )
                            .placeholder(app_creds.t("输入账号", "Enter username")),
                        ));
                        els.push(text_field(
                            FieldProps::reactive(
                                "editor-password",
                                app_creds.t("密码", "Password"),
                                move || draft.get().password,
                                move |v| draft.update(|d| d.password = v),
                            )
                            .placeholder(app_creds.t("输入密码", "Enter password"))
                            .password(true),
                        ));
                    }
                    if needs_cert {
                        let pick_c = pick.clone();
                        let app_c = app_creds.clone();
                        els.push(
                            view()
                                .flex_col()
                                .gap(px(spacing::SM))
                                .child(text_field(
                                    FieldProps::reactive(
                                        "editor-cert",
                                        app_creds.t("客户端证书", "Client certificate"),
                                        move || file_basename(&draft.get().certificate),
                                        |_| {},
                                    )
                                    .placeholder(app_creds.t(
                                        "选择 PEM / P12 证书文件",
                                        "Choose PEM / P12 file",
                                    ))
                                    .readonly(true),
                                ))
                                .child(dynamic(move || {
                                    let mut cert_btns = vec![action_button(
                                        ActionProps::new(
                                            app_c.t("选择证书文件", "Choose certificate"),
                                            {
                                                let p = pick_c.clone();
                                                move || p("certificate", |d, path| d.certificate = path)
                                            },
                                        )
                                        .id("editor-pick-cert")
                                        .small()
                                        .tone(ActionTone::Secondary)
                                        .icon(IconName::Folder),
                                    )];
                                    if has_cert_memo.get() {
                                        cert_btns.push(action_button(
                                            ActionProps::new(app_c.t("清除", "Clear"), move || {
                                                draft.update(|d| d.certificate.clear());
                                            })
                                            .small()
                                            .tone(ActionTone::Secondary),
                                        ));
                                    }
                                    actions_row(true, cert_btns)
                                }))
                                .into_element(),
                        );

                        let pick_k = pick.clone();
                        let app_k = app_creds.clone();
                        els.push(
                            view()
                                .flex_col()
                                .gap(px(spacing::SM))
                                .child(text_field(
                                    FieldProps::reactive(
                                        "editor-key",
                                        app_creds.t("私钥文件（可选）", "Private key (optional)"),
                                        move || file_basename(&draft.get().private_key),
                                        |_| {},
                                    )
                                    .placeholder(app_creds.t(
                                        "独立私钥文件（如未内嵌于证书中）",
                                        "Separate key file if needed",
                                    ))
                                    .readonly(true),
                                ))
                                .child(dynamic(move || {
                                    let mut key_btns = vec![action_button(
                                        ActionProps::new(app_k.t("选择私钥", "Choose key"), {
                                            let p = pick_k.clone();
                                            move || p("private_key", |d, path| d.private_key = path)
                                        })
                                        .id("editor-pick-key")
                                        .small()
                                        .tone(ActionTone::Secondary)
                                        .icon(IconName::Key),
                                    )];
                                    if has_key_memo.get() {
                                        key_btns.push(action_button(
                                            ActionProps::new(app_k.t("清除", "Clear"), move || {
                                                draft.update(|d| d.private_key.clear());
                                            })
                                            .small()
                                            .tone(ActionTone::Secondary),
                                        ));
                                    }
                                    actions_row(true, key_btns)
                                }))
                                .into_element(),
                        );

                        els.push(text_field(
                            FieldProps::reactive(
                                "editor-key-pass",
                                app_creds.t("证书密码（可选）", "Certificate passphrase (optional)"),
                                move || draft.get().key_password,
                                move |v| draft.update(|d| d.key_password = v),
                            )
                            .password(true),
                        ));
                    }
                    if els.is_empty() {
                        None
                    } else {
                        Some(view().w_full().flex_col().gap(px(spacing::MD)).children(els))
                    }
                }
            }),
            // Auth group input or select + explicit refresh button.
            view()
                .w_full()
                .flex_col()
                .gap(px(spacing::XS))
                .child(dynamic({
                    let app_gl = app_basic.clone();
                    move || {
                        let has_choices = !group_choices.get().is_empty();
                        text(if has_choices {
                            app_gl.t("认证分组", "Group")
                        } else {
                            app_gl.t("认证分组（可选）", "Group (optional)")
                        })
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Palette::TEXT)
                    }
                }))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(px(spacing::SM))
                        .child(view().flex_1().min_w(px(0.0)).child(dynamic({
                            let app_gi = app_basic.clone();
                            move || {
                                let choices = group_choices.get();
                                if !choices.is_empty() {
                                    let opts: Vec<(String, String)> = choices
                                        .iter()
                                        .map(|g| {
                                            let lbl = if g.label.is_empty() {
                                                g.name.clone()
                                            } else {
                                                g.label.clone()
                                            };
                                            (g.name.clone(), lbl)
                                        })
                                        .collect();
                                    let cur_group = draft.get().group;
                                    select_field(
                                        "editor-group-select",
                                        &app_gi.t("认证分组", "Group"),
                                        true,
                                        cur_group,
                                        opts,
                                        Rc::new(move |v| draft.update(|d| d.group = v)),
                                    )
                                } else {
                                    text_field(
                                        FieldProps::reactive(
                                            "editor-group",
                                            "",
                                            move || draft.get().group,
                                            move |v| draft.update(|d| d.group = v),
                                        )
                                        .placeholder(app_gi.t(
                                            "留空使用服务器默认分组",
                                            "Leave empty for server default",
                                        )),
                                    )
                                }
                            }
                        })))
                        .child(dynamic({
                            let app_rb = app_basic.clone();
                            let dg_cb = discover_groups.clone();
                            move || {
                                let g_loading = group_loading.get();
                                let refresh_disabled = g_loading || !server_ready_memo.get();
                                let dg_run = dg_cb.clone();
                                view()
                                    .test_id("editor-refresh-groups")
                                    .role(AccessibilityRole::Button)
                                    .label(app_rb.t("刷新认证分组", "Refresh authentication groups"))
                                    .disabled(refresh_disabled)
                                    .w(px(control_field()))
                                    .h(px(control_field()))
                                    .flex_shrink_0()
                                    .rounded(px(radius_control()))
                                    .border_curve(BorderCurve::Continuous)
                                    .border_1()
                                    .border_color(Palette::BORDER)
                                    .bg(Palette::RAISED)
                                    .items_center()
                                    .justify_center()
                                    .opacity(if g_loading {
                                        1.0
                                    } else if refresh_disabled {
                                        0.45
                                    } else {
                                        1.0
                                    })
                                    .cursor_pointer()
                                    .when(!refresh_disabled, |v| {
                                        v.hover(|s| s.bg(Palette::RAISED_HOVER))
                                            .active(|s| s.bg(Palette::RAISED_PRESSED))
                                    })
                                    .on_press(move || {
                                        if !refresh_disabled {
                                            dg_run();
                                        }
                                    })
                                    .child(if g_loading {
                                        spinner(
                                            if is_desktop() { 14.0 } else { 17.0 },
                                            Palette::TEXT,
                                        )
                                    } else {
                                        icon(
                                            IconName::RefreshCw,
                                            if is_desktop() { 14.0 } else { 17.0 },
                                            Palette::TEXT,
                                        )
                                    })
                            }
                        })),
                )
                .child(dynamic({
                    let app_gh = app_basic.clone();
                    move || {
                        let g_loading = group_loading.get();
                        let g_hint = group_hint.get();
                        let group_help = if g_loading {
                            app_gh.t("正在获取服务器分组…", "Fetching server groups…")
                        } else if !g_hint.is_empty() {
                            g_hint
                        } else {
                            app_gh.t(
                                "完成认证方式与账号信息后点击右侧刷新加载分组，留空则使用默认分组。",
                                "Fill sign-in details then tap refresh to load groups, or leave empty for default.",
                            )
                        };
                        hint(group_help)
                    }
                }))
                .into_element(),
            separator(),
            dynamic({
                let app_c = app_basic.clone();
                move || {
                    check_row(
                        "editor-force-global",
                        app_c.t("全局路由", "Full tunnel"),
                        Some(app_c.t(
                            "忽略服务器下发的分流规则，转发全部流量",
                            "Route all device traffic through this connection",
                        )),
                        draft.get().force_global,
                        move |v| draft.update(|d| d.force_global = v),
                    )
                }
            }),
            dynamic({
                let app_c = app_basic.clone();
                move || {
                    check_row(
                        "editor-connect-on-demand",
                        app_c.t("断开后自动重连", "Reconnect automatically"),
                        None,
                        draft.get().connect_on_demand,
                        move |v| draft.update(|d| d.connect_on_demand = v),
                    )
                }
            }),
            dynamic({
                let app_c = app_basic.clone();
                move || {
                    check_row(
                        "editor-favorite",
                        app_c.t("收藏此配置", "Favorite"),
                        None,
                        draft.get().favorite,
                        move |v| draft.update(|d| d.favorite = v),
                    )
                }
            }),
        ],
    );

    let adv_card = dynamic(move || {
        let adv_open = show_advanced.get();
        let adv_children: Vec<AnyElement> = if !adv_open {
            vec![hint(app_adv.t(
                "包含证书校验、分流网段、动态令牌、MTU、代理与应用过滤设置。",
                "Certificate trust, split routing, TOTP token, MTU, proxy, and app filters.",
            ))]
        } else {
            let pick_ca = pick_cert_adv.clone();
            let app_ca = app_adv.clone();
            let app_sm = app_adv.clone();
            let app_tm = app_adv.clone();
            let app_ts = app_adv.clone();
            vec![
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-strict-trust",
                            a.t("严格验证服务器证书", "Strict certificate verification"),
                            None,
                            draft.get().strict_certificate_trust,
                            move |v| draft.update(|d| d.strict_certificate_trust = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-block-untrusted",
                            a.t("拒绝不受信任的服务器", "Block untrusted servers"),
                            None,
                            draft.get().block_untrusted_servers,
                            move |v| draft.update(|d| d.block_untrusted_servers = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-use-dtls",
                            a.t("启用 DTLS 加速", "Enable DTLS transport"),
                            None,
                            draft.get().use_dtls,
                            move |v| draft.update(|d| d.use_dtls = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-allow-lan",
                            a.t("允许局域网直连", "Allow local LAN access"),
                            None,
                            draft.get().allow_local_lan,
                            move |v| draft.update(|d| d.allow_local_lan = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-external-browser",
                            a.t("允许网页单点登录", "Allow web single sign-on"),
                            None,
                            draft.get().external_browser_auth,
                            move |v| draft.update(|d| d.external_browser_auth = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-require-pfs",
                            a.t("要求前向保密 (PFS)", "Require Perfect Forward Secrecy"),
                            None,
                            draft.get().require_pfs,
                            move |v| draft.update(|d| d.require_pfs = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-fips",
                            a.t("FIPS 模式", "FIPS mode"),
                            None,
                            draft.get().fips_mode,
                            move |v| draft.update(|d| d.fips_mode = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-legacy-crypto",
                            a.t("兼容旧版加密算法", "Allow legacy cryptography"),
                            None,
                            draft.get().allow_insecure_crypto,
                            move |v| draft.update(|d| d.allow_insecure_crypto = v),
                        )
                    }
                }),
                dynamic({
                    let a = app_adv.clone();
                    move || {
                        check_row(
                            "editor-disable-xml-post",
                            a.t("禁用 XML POST", "Disable XML POST"),
                            None,
                            draft.get().disable_xml_post,
                            move |v| draft.update(|d| d.disable_xml_post = v),
                        )
                    }
                }),
                separator(),
                dynamic(move || {
                    select_field(
                        "editor-split-mode",
                        &app_sm.t("分流模式", "Split-tunnel mode"),
                        false,
                        draft.get().split_tunnel_mode.as_str().to_owned(),
                        vec![
                            ("auto".to_owned(), app_sm.t("跟随服务器", "Automatic")),
                            (
                                "onVpnDns".to_owned(),
                                app_sm.t("自定义网段 + 隧道 DNS", "Custom routes + tunnel DNS"),
                            ),
                            (
                                "onUplinkDns".to_owned(),
                                app_sm.t("自定义网段 + 本地 DNS", "Custom routes + local DNS"),
                            ),
                        ],
                        Rc::new(move |v| {
                            let mode = SplitTunnelMode::from_str_value(&v);
                            draft.update(|d| d.split_tunnel_mode = mode);
                        }),
                    )
                }),
                text_field(
                    FieldProps::reactive(
                        "editor-split-networks",
                        app_adv.t("分流网段 (CIDR)", "Split-tunnel networks (CIDR)"),
                        move || draft.get().split_tunnel_networks,
                        move |v| draft.update(|d| d.split_tunnel_networks = v),
                    )
                    .placeholder("10.0.0.0/8, 192.168.10.0/24"),
                ),
                separator(),
                dynamic(move || {
                    select_field(
                        "editor-token-mode",
                        &app_tm.t("动态令牌", "Software token"),
                        false,
                        token_mode_memo.get().as_str().to_owned(),
                        vec![
                            ("disabled".to_owned(), app_tm.t("关闭", "Disabled")),
                            ("totp".to_owned(), "TOTP".to_owned()),
                        ],
                        Rc::new(move |v| {
                            let tok = SoftwareToken::from_str_value(&v);
                            draft.update(|d| d.software_token = tok);
                        }),
                    )
                }),
                dynamic(move || {
                    if token_mode_memo.get() == SoftwareToken::Totp {
                        Some(text_field(
                            FieldProps::reactive(
                                "editor-token-secret",
                                app_ts.t("令牌密钥", "Token secret"),
                                move || draft.get().token_string,
                                move |v| draft.update(|d| d.token_string = v),
                            )
                            .password(true),
                        ))
                    } else {
                        None
                    }
                }),
                separator(),
                view()
                    .flex_col()
                    .gap(px(spacing::SM))
                    .child(text_field(
                        FieldProps::reactive(
                            "editor-ca-cert",
                            app_adv.t("自定义 CA 证书", "Custom CA certificate"),
                            move || file_basename(&draft.get().ca_certificate),
                            |_| {},
                        )
                        .readonly(true),
                    ))
                    .child(dynamic(move || {
                        let mut ca_btns = vec![action_button(
                            ActionProps::new(
                                app_ca.t("选择 CA 证书", "Choose CA certificate"),
                                {
                                    let p = pick_ca.clone();
                                    move || p("ca_certificate", |d, path| d.ca_certificate = path)
                                },
                            )
                            .id("editor-pick-ca")
                            .small()
                            .tone(ActionTone::Secondary)
                            .icon(IconName::Folder),
                        )];
                        if has_ca_memo.get() {
                            ca_btns.push(action_button(
                                ActionProps::new(app_ca.t("清除", "Clear"), move || {
                                    draft.update(|d| d.ca_certificate.clear());
                                })
                                .small()
                                .tone(ActionTone::Secondary),
                            ));
                        }
                        actions_row(true, ca_btns)
                    }))
                    .into_element(),
                text_field(
                    FieldProps::reactive(
                        "editor-cert-hash",
                        app_adv.t("服务器证书指纹", "Server certificate pin"),
                        move || draft.get().server_cert_hash,
                        move |v| draft.update(|d| d.server_cert_hash = v),
                    )
                    .placeholder("pin-sha256:..."),
                ),
                text_field(
                    FieldProps::reactive(
                        "editor-backup-servers",
                        app_adv.t("备用服务器", "Backup servers"),
                        move || draft.get().backup_servers,
                        move |v| draft.update(|d| d.backup_servers = v),
                    )
                    .placeholder("backup1.example.com, backup2.example.com"),
                ),
                text_field(
                    FieldProps::reactive(
                        "editor-http-proxy",
                        app_adv.t("HTTP 代理", "HTTP proxy"),
                        move || draft.get().http_proxy,
                        move |v| draft.update(|d| d.http_proxy = v),
                    )
                    .placeholder("http://proxy.example.com:8080")
                    .keyboard_type(KeyboardType::Url),
                ),
                text_field(FieldProps::reactive(
                    "editor-sni",
                    "TLS SNI",
                    move || draft.get().sni,
                    move |v| draft.update(|d| d.sni = v),
                )),
                text_field(
                    FieldProps::reactive(
                        "editor-mtu",
                        "MTU",
                        move || {
                            let m = draft.get().mtu;
                            if m > 0 { m.to_string() } else { String::new() }
                        },
                        move |v| {
                            let n = v.trim().parse::<u32>().unwrap_or(0);
                            draft.update(|d| d.mtu = n);
                        },
                    )
                    .placeholder(app_adv.t("自动 (576–1500)", "Auto (576–1500)"))
                    .keyboard_type(KeyboardType::Numeric),
                ),
                text_field(
                    FieldProps::reactive(
                        "editor-dpd",
                        app_adv.t("保活探测间隔（秒）", "Dead-peer detection (seconds)"),
                        move || {
                            let d = draft.get().dpd_seconds;
                            if d > 0 { d.to_string() } else { String::new() }
                        },
                        move |v| {
                            let n = v.trim().parse::<u32>().unwrap_or(0);
                            draft.update(|d| d.dpd_seconds = n);
                        },
                    )
                    .placeholder(app_adv.t("默认", "Default"))
                    .keyboard_type(KeyboardType::Numeric),
                ),
                text_field(
                    FieldProps::reactive(
                        "editor-trusted-apps",
                        app_adv.t("仅代理以下应用（包名）", "Only tunnel these apps"),
                        move || draft.get().trusted_applications,
                        move |v| draft.update(|d| d.trusted_applications = v),
                    )
                    .placeholder("com.example.app"),
                ),
                text_field(
                    FieldProps::reactive(
                        "editor-blocked-apps",
                        app_adv.t("排除以下应用（包名）", "Exclude these apps"),
                        move || draft.get().blocked_applications,
                        move |v| draft.update(|d| d.blocked_applications = v),
                    )
                    .placeholder("com.example.local"),
                ),
                text_field(FieldProps::reactive(
                    "editor-user-agent",
                    app_adv.t("自定义 User-Agent", "Custom User-Agent"),
                    move || draft.get().user_agent,
                    move |v| draft.update(|d| d.user_agent = v),
                )),
                text_field(FieldProps::reactive(
                    "editor-client-version",
                    app_adv.t("上报客户端版本", "Reported client version"),
                    move || draft.get().client_version,
                    move |v| draft.update(|d| d.client_version = v),
                )),
                text_field(FieldProps::reactive(
                    "editor-reported-os",
                    app_adv.t("上报系统标识", "Reported platform"),
                    move || draft.get().reported_os,
                    move |v| draft.update(|d| d.reported_os = v),
                )),
            ]
        };

        card(
            None,
            Some(app_adv.t("高级选项", "Advanced options").into()),
            None,
            Some(action_button(
                ActionProps::new(
                    if adv_open {
                        app_adv.t("收起", "Hide")
                    } else {
                        app_adv.t("展开", "Show")
                    },
                    move || show_advanced.set(!show_advanced.get_untracked()),
                )
                .id("editor-toggle-advanced")
                .small()
                .tone(ActionTone::Secondary),
            )),
            adv_children,
        )
    });

    let footer_actions = dynamic(move || {
        let app_cancel = app_foot.clone();
        let save_cb = save_action.clone();
        actions_row(
            false,
            vec![
                action_button(
                    ActionProps::new(app_foot.t("取消", "Cancel"), move || {
                        app_cancel.back();
                    })
                    .id("editor-cancel")
                    .tone(ActionTone::Secondary),
                ),
                action_button(
                    ActionProps::new(app_foot.t("保存配置", "Save"), move || save_cb())
                        .id("editor-save")
                        .tone(ActionTone::Primary)
                        .icon(IconName::Check)
                        .loading(app_foot.client().is_pending("profiles.save")),
                ),
            ],
        )
    });

    scroll()
        .test_id("profile-editor-scroll")
        .flex_1()
        .child(body_container(vec![basic_card, adv_card, footer_actions]))
        .into_element()
}
