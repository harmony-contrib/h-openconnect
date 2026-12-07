use std::rc::Rc;

use nsh_core::prelude::*;
use serde_json::json;

use crate::model::{LanguagePreference, ThemePreference};
use crate::ui::context::{Page, use_app};
use crate::ui::controls::{
    ActionProps, ActionTone, action_button, actions_row, external_link, radio_group,
};
use crate::ui::icons::{IconName, icon};
use crate::ui::surface::{
    ListRowProps, body_container, card, detail, hint, list_row, list_surface, section_header,
    separator,
};
use crate::ui::tokens::{Palette, font_sm, radius_card, spacing};

const REPO_URL: &str = "https://github.com/harmony-contrib/h-openconnect";
const LICENSE_URL: &str = "https://github.com/harmony-contrib/h-openconnect/blob/main/LICENSE";
const OPENCONNECT_URL: &str = "https://www.infradead.org/openconnect/";
const OPENCONNECT_LICENSE_URL: &str = "https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html";
const NSH_URL: &str = "https://github.com/longbridge/nsh";

fn theme_options_section() -> AnyElement {
    let app = use_app();
    let prefs = app.client().preferences();
    let app_set = app.clone();

    view()
        .w_full()
        .flex_col()
        .gap(px(spacing::SM))
        .child(section_header(app.t("外观主题", "Appearance"), None, None))
        .child(list_surface(
            None,
            vec![radio_group(
                "pref-theme",
                prefs.theme.as_str(),
                vec![
                    ("system".to_owned(), app.t("跟随系统", "System")),
                    ("light".to_owned(), app.t("浅色", "Light")),
                    ("dark".to_owned(), app.t("深色", "Dark")),
                ],
                Rc::new(move |val| {
                    let prev = app_set.client().preferences();
                    let next_theme = ThemePreference::from_str_value(&val);
                    let mut updated = prev.clone();
                    updated.theme = next_theme;
                    app_set.client().set_preferences_local(updated);
                    let client = app_set.client().clone();
                    app_set.client().spawn_task(async move {
                        let res = client
                            .run_raw("preferences.set", json!({ "theme": next_theme }), None)
                            .await;
                        if res.is_none() {
                            client.set_preferences_local(prev);
                        }
                    });
                }),
            )],
        ))
        .child(view().px(px(spacing::XS)).child(hint(app.t(
            "选择「跟随系统」时，界面会自动适配设备的浅色与深色模式。",
            "When set to System, the interface follows your device appearance automatically.",
        ))))
        .into_element()
}

fn language_options_section() -> AnyElement {
    let app = use_app();
    let prefs = app.client().preferences();
    let app_set = app.clone();

    view()
        .w_full()
        .flex_col()
        .gap(px(spacing::SM))
        .child(section_header(
            app.t("显示语言", "Display language"),
            None,
            None,
        ))
        .child(list_surface(
            None,
            vec![radio_group(
                "pref-language",
                prefs.language.as_str(),
                vec![
                    ("system".to_owned(), app.t("跟随系统", "System")),
                    ("zh-CN".to_owned(), "简体中文".to_owned()),
                    ("en".to_owned(), "English".to_owned()),
                ],
                Rc::new(move |val| {
                    let prev = app_set.client().preferences();
                    let next_lang = LanguagePreference::from_str_value(&val);
                    let mut updated = prev.clone();
                    updated.language = next_lang;
                    app_set.client().set_preferences_local(updated);
                    let client = app_set.client().clone();
                    app_set.client().spawn_task(async move {
                        let res = client
                            .run_raw("preferences.set", json!({ "language": next_lang }), None)
                            .await;
                        if res.is_none() {
                            client.set_preferences_local(prev);
                        }
                    });
                }),
            )],
        ))
        .child(view().px(px(spacing::XS)).child(hint(app.t(
            "切换语言后界面文案将立即更新，无需重启应用。",
            "Interface copy updates immediately without restarting the app.",
        ))))
        .into_element()
}

pub fn settings_page() -> AnyElement {
    let app = use_app();

    scroll()
        .test_id("settings-scroll")
        .flex_1()
        .child(dynamic(move || {
            let layout = app.route_layout(Page::Settings);
            if layout.sidebar {
                return body_container(vec![theme_options_section(), language_options_section()]);
            }

            let prefs = app.client().preferences();
            let about = app.client().about();
            let theme_summary = match prefs.theme {
                ThemePreference::Light => app.t("浅色", "Light"),
                ThemePreference::Dark => app.t("深色", "Dark"),
                ThemePreference::System => app.t("跟随系统", "System"),
            };
            let lang_summary = match prefs.language {
                LanguagePreference::ZhCn => "简体中文".to_owned(),
                LanguagePreference::En => "English".to_owned(),
                LanguagePreference::System => app.t("跟随系统", "System"),
            };
            let app_version = about
                .map(|a| a.app_version)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "2.1.0".to_owned());

            let app_theme = app.clone();
            let mut r_theme = ListRowProps::new(app.t("主题", "Theme"));
            r_theme.id = Some("settings-open-theme".to_owned());
            r_theme.icon = Some(IconName::Palette);
            r_theme.value = Some(theme_summary);
            r_theme.chevron = true;
            r_theme.divider = true;
            r_theme.on_press = Some(Box::new(move || app_theme.navigate(Page::Theme, None)));

            let app_lang = app.clone();
            let mut r_lang = ListRowProps::new(app.t("语言", "Language"));
            r_lang.id = Some("settings-open-language".to_owned());
            r_lang.icon = Some(IconName::Globe);
            r_lang.value = Some(lang_summary);
            r_lang.chevron = true;
            r_lang.on_press = Some(Box::new(move || app_lang.navigate(Page::Language, None)));

            let app_logs = app.clone();
            let mut r_logs = ListRowProps::new(app.t("日志", "Logs"));
            r_logs.id = Some("settings-open-logs".to_owned());
            r_logs.icon = Some(IconName::FileText);
            r_logs.chevron = true;
            r_logs.divider = true;
            r_logs.on_press = Some(Box::new(move || app_logs.navigate(Page::Logs, None)));

            let app_about = app.clone();
            let mut r_about = ListRowProps::new(app.t("关于", "About"));
            r_about.id = Some("settings-open-about".to_owned());
            r_about.icon = Some(IconName::Info);
            r_about.value = Some(app_version);
            r_about.tabular = true;
            r_about.chevron = true;
            r_about.on_press = Some(Box::new(move || app_about.navigate(Page::About, None)));

            body_container(vec![
                view()
                    .flex_col()
                    .gap(px(spacing::SM))
                    .child(section_header(app.t("偏好", "Preferences"), None, None))
                    .child(list_surface(
                        None,
                        vec![list_row(r_theme), list_row(r_lang)],
                    ))
                    .into_element(),
                view()
                    .flex_col()
                    .gap(px(spacing::SM))
                    .child(section_header(app.t("更多", "More"), None, None))
                    .child(list_surface(
                        None,
                        vec![list_row(r_logs), list_row(r_about)],
                    ))
                    .into_element(),
            ])
        }))
        .into_element()
}

pub fn theme_settings_page() -> AnyElement {
    scroll()
        .test_id("theme-settings-scroll")
        .flex_1()
        .child(dynamic(move || {
            body_container(vec![theme_options_section()])
        }))
        .into_element()
}

pub fn language_settings_page() -> AnyElement {
    scroll()
        .test_id("language-settings-scroll")
        .flex_1()
        .child(dynamic(move || {
            body_container(vec![language_options_section()])
        }))
        .into_element()
}

pub fn about_page() -> AnyElement {
    let app = use_app();

    scroll()
        .test_id("about-scroll")
        .flex_1()
        .child(dynamic(move || {
            let about = app.client().about();
            let app_version = about
                .as_ref()
                .map(|a| a.app_version.clone())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "2.1.0".to_owned());
            let oc_version = about
                .as_ref()
                .and_then(|a| a.openconnect_version.clone())
                .filter(|v| !v.is_empty());

            let copy_payload = match &oc_version {
                Some(oc) => format!("H-OpenConnect {app_version}\nOpenConnect {oc}"),
                None => format!("H-OpenConnect {app_version}"),
            };

            let app_copy = app.clone();
            let mut version_children = vec![detail(
                app.t("应用版本", "App version"),
                app_version,
                None,
                false,
            )];
            if let Some(oc) = oc_version {
                version_children.push(separator());
                version_children.push(detail(app.t("协议核心", "Protocol core"), oc, None, false));
            }
            version_children.push(actions_row(
                true,
                vec![action_button(
                    ActionProps::new(
                        app.t("复制版本信息", "Copy version info"),
                        move || {
                            let msg = app_copy.t("版本信息已复制", "Version info copied");
                            app_copy.copy_text(&copy_payload, &msg);
                        },
                    )
                    .id("about-copy-version")
                    .tone(ActionTone::Secondary)
                    .small()
                    .icon(IconName::Copy),
                )],
            ));

            let app_priv = app.clone();
            body_container(vec![
                view()
                    .w_full()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .pt(px(8.0))
                    .pb(px(12.0))
                    .child(
                        view()
                            .w(px(56.0))
                            .h(px(56.0))
                            .border_1()
                            .border_color(Palette::BORDER)
                            .bg(Palette::RAISED)
                            .rounded(px(radius_card()))
                            .border_curve(BorderCurve::Continuous)
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::ConcentricPortal, 34.0, Palette::ACCENT)),
                    )
                    .child(
                        text("H-OpenConnect")
                            .text_size(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::TEXT),
                    )
                    .child(hint(app.t(
                        "HarmonyOS 原生 AnyConnect 客户端",
                        "Native AnyConnect client for HarmonyOS",
                    )))
                    .into_element(),
                card(
                    Some("about-version-card"),
                    Some(app.t("版本", "Version").into()),
                    None,
                    None,
                    version_children,
                ),
                card(
                    Some("about-oss-card"),
                    Some(app.t("开源致谢", "Open source acknowledgements").into()),
                    None,
                    None,
                    vec![
                        view()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                text("H-OpenConnect")
                                    .text_size(px(font_sm()))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(Palette::TEXT),
                            )
                            .child(actions_row(
                                true,
                                vec![
                                    external_link(
                                        "about-link-repo",
                                        app.t("源代码", "Source code"),
                                        REPO_URL,
                                    ),
                                    external_link(
                                        "about-link-license",
                                        "MIT / Apache-2.0",
                                        LICENSE_URL,
                                    ),
                                ],
                            ))
                            .into_element(),
                        separator(),
                        view()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                text("OpenConnect")
                                    .text_size(px(font_sm()))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(Palette::TEXT),
                            )
                            .child(actions_row(
                                true,
                                vec![
                                    external_link(
                                        "about-link-openconnect",
                                        app.t("项目主页", "Homepage"),
                                        OPENCONNECT_URL,
                                    ),
                                    external_link(
                                        "about-link-openconnect-license",
                                        "LGPL-2.1",
                                        OPENCONNECT_LICENSE_URL,
                                    ),
                                ],
                            ))
                            .into_element(),
                        separator(),
                        view()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                text("Native Shell")
                                    .text_size(px(font_sm()))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(Palette::TEXT),
                            )
                            .child(actions_row(
                                true,
                                vec![external_link(
                                    "about-link-nsh",
                                    app.t("源代码", "Source code"),
                                    NSH_URL,
                                )],
                            ))
                            .into_element(),
                    ],
                ),
                card(
                    Some("about-privacy-card"),
                    Some(app.t("隐私与数据", "Privacy and data").into()),
                    None,
                    None,
                    vec![action_button(
                        ActionProps::new(app.t("隐私说明", "Privacy notice"), move || {
                            app_priv.navigate(Page::Privacy, None);
                        })
                        .id("about-open-privacy")
                        .tone(ActionTone::Secondary)
                        .icon(IconName::ShieldCheck),
                    )],
                ),
            ])
        }))
        .into_element()
}

pub fn privacy_page() -> AnyElement {
    let app = use_app();

    scroll()
        .test_id("privacy-scroll")
        .flex_1()
        .child(dynamic(move || {
            let points = [
                app.t(
                    "所有服务器配置、证书文件与偏好设置仅保存在本机，不会上传至任何第三方服务器。",
                    "All server profiles, certificates, and preferences stay on your device and are never uploaded to third-party servers.",
                ),
                app.t(
                    "发起连接时，应用仅直接与您配置的服务器及企业单点登录页面通信。",
                    "When connecting, the app communicates only with the server and sign-in portal you configure.",
                ),
                app.t(
                    "日志记录默认关闭；开启后仅按日保存在本机，您可随时导出或删除历史归档。",
                    "Log recording is off by default. When enabled, daily logs stay on your device and can be exported or deleted at any time.",
                ),
                app.t(
                    "应用不包含广告、统计追踪或遥测上报。",
                    "This app contains no ads, analytics tracking, or telemetry.",
                ),
            ];
            let mut items = Vec::new();
            for (idx, line) in points.into_iter().enumerate() {
                items.push(
                    text(line)
                        .select_text()
                        .text_size(px(14.0))
                        .line_height(px(22.0))
                        .text_color(Palette::TEXT)
                        .into_element(),
                );
                if idx + 1 < 4 {
                    items.push(separator());
                }
            }
            body_container(vec![card(
                None,
                Some(app.t("隐私与数据处理", "Privacy and data handling").into()),
                None,
                None,
                items,
            )])
        }))
        .into_element()
}
