use nsh_core::prelude::*;

use crate::ui::context::{Page, use_app};
use crate::ui::icons::{IconName, icon_with_stroke};
use crate::ui::tokens::{Palette, StatusTone, chrome, radius, spacing};

#[derive(Clone, Copy)]
pub struct NavDestination {
    pub page: Page,
    pub zh: &'static str,
    pub en: &'static str,
    pub icon: IconName,
    pub keybinding: &'static str,
    pub test_id: &'static str,
}

pub const DESKTOP_PRIMARY: [NavDestination; 4] = [
    NavDestination {
        page: Page::Home,
        zh: "概览",
        en: "Overview",
        icon: IconName::ShieldCheck,
        keybinding: "mod+1",
        test_id: "nav-home",
    },
    NavDestination {
        page: Page::Profiles,
        zh: "配置",
        en: "Connections",
        icon: IconName::Server,
        keybinding: "mod+2",
        test_id: "nav-profiles",
    },
    NavDestination {
        page: Page::Statistics,
        zh: "统计",
        en: "Statistics",
        icon: IconName::Activity,
        keybinding: "mod+3",
        test_id: "nav-statistics",
    },
    NavDestination {
        page: Page::Logs,
        zh: "日志",
        en: "Logs",
        icon: IconName::FileText,
        keybinding: "mod+4",
        test_id: "nav-logs",
    },
];

pub const DESKTOP_SETTINGS: NavDestination = NavDestination {
    page: Page::Settings,
    zh: "设置",
    en: "Settings",
    icon: IconName::Settings,
    keybinding: "mod+,",
    test_id: "nav-settings",
};

pub fn desktop_navigation(
    current_page: Page,
    version: String,
    status_label: String,
    status_tone: StatusTone,
    expanded: bool,
) -> AnyElement {
    let app = use_app();
    let active_dest = current_page.primary_destination();
    let desktop = is_desktop();

    let make_item = |dest: NavDestination| -> AnyElement {
        let selected = active_dest == dest.page;
        let label = app.t(dest.zh, dest.en);
        let app_nav = app.clone();
        let target_page = dest.page;

        let mut btn = view()
            .test_id(dest.test_id)
            .role(AccessibilityRole::Tab)
            .label(label.clone())
            .min_h(px(if desktop {
                if expanded { 30.0 } else { 36.0 }
            } else if expanded {
                38.0
            } else {
                42.0
            }))
            .px(px(if expanded {
                if desktop { 8.0 } else { spacing::MD }
            } else {
                0.0
            }))
            .flex_row()
            .items_center()
            .when(expanded, |v| v.justify_start())
            .when(!expanded, |v| v.justify_center())
            .gap(px(if desktop { 9.0 } else { 10.0 }))
            .rounded(px(if desktop { 7.0 } else { 9.0 }))
            .border_curve(BorderCurve::Continuous)
            .border_1()
            .border_color(if selected {
                Palette::BORDER
            } else {
                AdaptiveColor::TRANSPARENT
            })
            .bg(if selected {
                Palette::SIDEBAR_ACCENT
            } else {
                AdaptiveColor::TRANSPARENT
            })
            .cursor_pointer()
            .when(!selected, |v| v.hover(|s| s.bg(Palette::hover())))
            .active(|s| s.bg(Palette::SOFT))
            .on_press(move || app_nav.switch_workspace(target_page))
            .child(icon_with_stroke(
                dest.icon,
                if desktop && expanded { 16.0 } else { 18.0 },
                if selected {
                    Palette::TEXT
                } else {
                    Palette::MUTED
                },
                if selected { 2.1 } else { 1.85 },
            ));

        if expanded {
            btn = btn.child(
                text(label)
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(1u32)
                    .text_color(if selected {
                        Palette::TEXT
                    } else {
                        Palette::MUTED
                    })
                    .text_size(px(if desktop { 13.0 } else { 14.0 }))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    }),
            );
            if desktop {
                btn = btn.child(
                    text(key_label(dest.keybinding))
                        .text_size(px(11.0))
                        .text_color(Palette::FAINT)
                        .tabular_nums(),
                );
            }
        }
        btn.into_element()
    };

    let app_toggle = app.clone();
    let mut toggle_btn = view()
        .test_id("desktop-toggle-sidebar")
        .role(AccessibilityRole::Button)
        .label(if expanded {
            app.t("收起导航栏", "Collapse sidebar")
        } else {
            app.t("展开导航栏", "Expand sidebar")
        })
        .min_h(px(if desktop { 34.0 } else { 40.0 }))
        .px(px(if expanded { 8.0 } else { 0.0 }))
        .flex_row()
        .items_center()
        .when(expanded, |v| v.justify_start())
        .when(!expanded, |v| v.justify_center())
        .gap(px(9.0))
        .rounded(px(if desktop { 6.0 } else { 9.0 }))
        .border_curve(BorderCurve::Continuous)
        .cursor_pointer()
        .hover(|s| s.bg(Palette::hover()))
        .active(|s| s.bg(Palette::SOFT))
        .on_press(move || app_toggle.toggle_sidebar());

    if expanded {
        toggle_btn = toggle_btn
            .child(
                view()
                    .w(px(26.0))
                    .h(px(26.0))
                    .rounded(px(8.0))
                    .border_curve(BorderCurve::Continuous)
                    .border_1()
                    .border_color(Palette::BORDER)
                    .bg(Palette::RAISED)
                    .items_center()
                    .justify_center()
                    .child(icon_with_stroke(
                        IconName::ConcentricPortal,
                        17.0,
                        Palette::ACCENT,
                        1.9,
                    )),
            )
            .child(
                text("H-OpenConnect")
                    .flex_1()
                    .number_of_lines(1u32)
                    .text_color(Palette::TEXT)
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD),
            );
    }
    toggle_btn = toggle_btn.child(icon_with_stroke(
        IconName::PanelLeft,
        if expanded { 16.0 } else { 18.0 },
        Palette::MUTED,
        if expanded { 2.0 } else { 1.85 },
    ));

    let primary_items: Vec<AnyElement> = DESKTOP_PRIMARY.into_iter().map(make_item).collect();

    let mut sidebar = view()
        .test_id("desktop-sidebar")
        .w(px(if expanded { 232.0 } else { 64.0 }))
        .flex_col()
        .bg(Palette::SIDEBAR)
        .border_r_1()
        .border_r_color(Palette::SIDEBAR_BORDER)
        .child(
            view()
                .min_h(px(chrome::TOOLBAR))
                .px(px(8.0))
                .justify_center()
                .child(toggle_btn),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .flex_1()
                    .flex_col()
                    .px(px(8.0))
                    .pt(px(6.0))
                    .pb(px(10.0))
                    .gap(px(spacing::MD))
                    .child(view().flex_col().gap(px(2.0)).children(primary_items))
                    .child(view().flex_1().min_h(px(8.0)))
                    .child(
                        view()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                view()
                                    .h(px(1.0))
                                    .mx(px(if expanded { 4.0 } else { 8.0 }))
                                    .bg(Palette::SIDEBAR_BORDER),
                            )
                            .child(make_item(DESKTOP_SETTINGS)),
                    ),
            ),
        );

    if expanded {
        let ver_text = if version.starts_with('v') {
            version
        } else {
            format!("v{version}")
        };
        sidebar = sidebar.child(
            view()
                .px(px(14.0))
                .py(px(10.0))
                .border_t_1()
                .border_t_color(Palette::SIDEBAR_BORDER)
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            view()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded(px(radius::FULL))
                                .bg(status_tone.dot_color()),
                        )
                        .child(
                            text(status_label)
                                .test_id("desktop-sidebar-status")
                                .flex_shrink(1.0)
                                .min_w(px(0.0))
                                .number_of_lines(1u32)
                                .text_size(px(12.0))
                                .text_color(Palette::MUTED),
                        ),
                )
                .child(
                    text(ver_text)
                        .flex_shrink(1.0)
                        .min_w(px(0.0))
                        .number_of_lines(1u32)
                        .text_size(px(12.0))
                        .text_color(Palette::MUTED)
                        .tabular_nums(),
                ),
        );
    }

    sidebar.into_element()
}
