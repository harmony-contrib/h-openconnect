use std::collections::BTreeMap;
use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::locale::sanitize_display_text;
use crate::model::{AuthChallenge, AuthFieldKind, AuthFieldValue};
use crate::ui::context::use_app;
use crate::ui::controls::{
    ActionProps, ActionTone, FieldProps, action_button, actions_row, dialog_overlay, select_field,
    text_field,
};
use crate::ui::icons::{IconName, icon};
use crate::ui::surface::alert;
use crate::ui::tokens::{Palette, StatusTone, font_note, radius, spacing};

pub fn auth_challenge_overlay() -> AnyElement {
    let app = use_app();
    let seeded_id = signal(None::<u64>);
    let values = signal(BTreeMap::<String, String>::new());

    let app_seed = app.clone();
    effect(move || {
        let active = app_seed.client().status().and_then(|s| s.pending_auth);
        match active {
            None => {
                if seeded_id.get_untracked().is_some() {
                    seeded_id.set(None);
                    values.set(BTreeMap::new());
                }
            }
            Some(ch) => {
                if seeded_id.get_untracked() != Some(ch.id) {
                    let mut next = BTreeMap::new();
                    for f in &ch.fields {
                        if f.kind == AuthFieldKind::Hidden {
                            continue;
                        }
                        next.insert(f.key.key_string(), f.value.clone());
                    }
                    values.set(next);
                    seeded_id.set(Some(ch.id));
                }
            }
        }
    });

    dynamic(move || {
        let Some(active): Option<AuthChallenge> =
            app.client().status().and_then(|s| s.pending_auth)
        else {
            return None;
        };

        let profiles_data = app.client().profiles();
        let active_id = profiles_data
            .as_ref()
            .and_then(|p| p.active_connection_id.clone())
            .or_else(|| app.client().config().and_then(|c| c.active_connection_id))
            .unwrap_or_default();
        let active_server = profiles_data
            .as_ref()
            .and_then(|p| p.profiles.iter().find(|item| item.id == active_id))
            .map(|p| p.server.clone())
            .unwrap_or_default();

        let step = if active.round > 1 {
            app.t(
                &format!("第 {} 步验证", active.round),
                &format!("Step {}", active.round),
            )
        } else {
            String::new()
        };
        let subtitle = match (active_server.is_empty(), step.is_empty()) {
            (false, false) => Some(format!("{active_server} · {step}")),
            (false, true) => Some(active_server),
            (true, false) => Some(step),
            (true, true) => None,
        };

        let submit_action: Rc<dyn Fn()> = {
            let app_sub = app.clone();
            let ch = active.clone();
            Rc::new(move || {
                let current_values = values.get_untracked();
                let mut payload_values = Vec::new();
                for field in &ch.fields {
                    if field.kind == AuthFieldKind::Hidden {
                        continue;
                    }
                    let val = current_values
                        .get(&field.key.key_string())
                        .cloned()
                        .unwrap_or_default();
                    if field.required && val.trim().is_empty() {
                        app_sub.client().push_error(app_sub.t(
                            "请填写所有必填验证项",
                            "Please complete all required fields",
                        ));
                        return;
                    }
                    if !val.trim().is_empty() {
                        payload_values.push(AuthFieldValue {
                            key: field.key.clone(),
                            value: val,
                        });
                    }
                }
                if payload_values.is_empty() {
                    app_sub.client().push_error(
                        app_sub.t("请输入验证信息", "Please enter your verification response"),
                    );
                    return;
                }
                let client = app_sub.client().clone();
                let ch_id = ch.id;
                app_sub.client().spawn_task(async move {
                    client
                        .run_raw(
                            "auth.submit",
                            json!({ "id": ch_id, "values": payload_values }),
                            None,
                        )
                        .await;
                });
            })
        };

        let cancel_action: Rc<dyn Fn()> = {
            let app_cancel = app.clone();
            Rc::new(move || {
                let client = app_cancel.client().clone();
                app_cancel.client().spawn_task(async move {
                    client.run_raw("auth.cancel", json!({}), None).await;
                });
            })
        };

        let mut form_children: Vec<AnyElement> = Vec::new();
        if let Some(ref err) = active.error {
            let clean = sanitize_display_text(err);
            if !clean.is_empty() {
                form_children.push(alert(None, StatusTone::Danger, None, clean, None));
            }
        }

        let prompt_lines: Vec<String> = [active.banner.as_deref(), active.message.as_deref()]
            .into_iter()
            .flatten()
            .map(sanitize_display_text)
            .filter(|s| !s.trim().is_empty())
            .collect();
        if !prompt_lines.is_empty() {
            let line_els: Vec<AnyElement> = prompt_lines
                .into_iter()
                .map(|line| {
                    text(line)
                        .text_size(px(font_note()))
                        .line_height(px(18.0))
                        .text_color(Palette::TEXT)
                        .into_element()
                })
                .collect();
            form_children.push(
                view()
                    .test_id("auth-prompt-banner")
                    .flex_row()
                    .items_start()
                    .gap(px(spacing::SM))
                    .px(px(spacing::MD))
                    .py(px(10.0))
                    .rounded(px(radius::LG))
                    .border_curve(BorderCurve::Continuous)
                    .bg(Palette::accent_fill())
                    .child(view().mt(px(1.0)).child(icon(
                        IconName::ShieldCheck,
                        16.0,
                        Palette::ACCENT,
                    )))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_col()
                            .gap(px(spacing::XS))
                            .children(line_els),
                    )
                    .into_element(),
            );
        }

        for field in active
            .fields
            .iter()
            .filter(|f| f.kind != AuthFieldKind::Hidden)
        {
            let key_str = field.key.key_string();
            let raw_label = if field.label.is_empty() {
                field.name.as_str()
            } else {
                field.label.as_str()
            };
            let label = sanitize_display_text(raw_label);
            let k_read = key_str.clone();
            let k_upd = key_str.clone();

            if field.kind == AuthFieldKind::Select && !field.choices.is_empty() {
                let opts: Vec<(String, String)> = field
                    .choices
                    .iter()
                    .map(|c| {
                        let lbl = if c.label.is_empty() {
                            c.name.as_str()
                        } else {
                            c.label.as_str()
                        };
                        (c.name.clone(), sanitize_display_text(lbl))
                    })
                    .collect();
                let opt_idx = field.key.option_index;
                form_children.push(dynamic(move || {
                    let val = values.get().get(&k_read).cloned().unwrap_or_default();
                    let k_set = k_upd.clone();
                    select_field(
                        &format!("auth-select-{opt_idx}"),
                        &label,
                        false,
                        val,
                        opts.clone(),
                        Rc::new(move |next| {
                            let k = k_set.clone();
                            values.update(|m| {
                                m.insert(k, next);
                            });
                        }),
                    )
                }));
            } else {
                let submit_cb = submit_action.clone();
                let is_secret =
                    matches!(field.kind, AuthFieldKind::Password | AuthFieldKind::Token);
                form_children.push(text_field(
                    FieldProps::reactive(
                        format!("auth-field-{}", field.key.option_index),
                        label,
                        move || values.get().get(&k_read).cloned().unwrap_or_default(),
                        move |next| {
                            let k = k_upd.clone();
                            values.update(|m| {
                                m.insert(k, next);
                            });
                        },
                    )
                    .password(is_secret)
                    .on_submit(move || submit_cb()),
                ));
            }
        }

        let cancel_btn_cb = cancel_action.clone();
        let close_cb = cancel_action.clone();
        let submit_btn_cb = submit_action.clone();
        let footer = actions_row(
            false,
            vec![
                action_button(
                    ActionProps::new(app.t("取消", "Cancel"), move || cancel_btn_cb())
                        .id("auth-cancel")
                        .tone(ActionTone::Secondary),
                ),
                action_button(
                    ActionProps::new(app.t("提交验证", "Verify"), move || submit_btn_cb())
                        .id("auth-submit")
                        .tone(ActionTone::Primary)
                        .icon(IconName::Check)
                        .loading(app.client().is_pending("auth.submit")),
                ),
            ],
        );

        Some(dialog_overlay(
            app.t("身份验证", "Verification"),
            subtitle,
            460.0,
            move || close_cb(),
            vec![
                view()
                    .test_id("auth-challenge-form")
                    .w_full()
                    .flex_col()
                    .gap(px(spacing::MD))
                    .children(form_children)
                    .into_element(),
            ],
            Some(footer),
        ))
    })
}
