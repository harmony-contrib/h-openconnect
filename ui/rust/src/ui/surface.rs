use nsh_core::prelude::*;

use crate::locale::split_rate;
use crate::ui::context::use_app;
use crate::ui::icons::{IconName, icon};
use crate::ui::tokens::{
    Palette, StatusTone, control_row, font_note, font_section, font_sm, font_xl, font_xs, pointer,
    radius, radius_card, spacing,
};

pub fn body_container(children: Vec<AnyElement>) -> AnyElement {
    let app_px = use_app();
    let app_pt = app_px.clone();
    view()
        .w_full()
        .flex_col()
        .px(move || px(app_px.layout().inset))
        .pt(move || px(app_pt.layout().inset))
        .pb(px(spacing::XL))
        .gap(px(spacing::SECTION))
        .children(children)
        .into_element()
}

pub fn separator() -> AnyElement {
    view().w_full().h(px(1.0)).bg(Palette::LINE).into_element()
}

pub fn hint(message: impl IntoReactive<SharedString>) -> AnyElement {
    text(message)
        .text_size(px(font_note()))
        .line_height(px(18.0))
        .text_color(Palette::MUTED)
        .into_element()
}

pub fn section_header(
    title: impl IntoReactive<SharedString>,
    meta: Option<Box<dyn Fn() -> Option<String>>>,
    right: Option<AnyElement>,
) -> AnyElement {
    let mut row = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(spacing::SM))
        .px(px(spacing::XS))
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .flex_1()
                .min_w(px(0.0))
                .text_color(Palette::TEXT)
                .text_size(px(font_section()))
                .line_height(px(if pointer() { 18.0 } else { 20.0 }))
                .font_weight(FontWeight::SEMIBOLD),
        );
    if let Some(meta_fn) = meta {
        row = row.child(dynamic(move || {
            meta_fn().map(|m| {
                text(m)
                    .text_color(Palette::MUTED)
                    .text_size(px(font_note()))
                    .line_height(px(18.0))
                    .tabular_nums()
            })
        }));
    }
    if let Some(el) = right {
        row = row.child(el);
    }
    row.into_element()
}

pub fn card(
    test_id: Option<&str>,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    right: Option<AnyElement>,
    children: Vec<AnyElement>,
) -> AnyElement {
    let mut root = view().min_w(px(0.0)).flex_col().gap(px(spacing::SM));
    if let Some(id) = test_id {
        root = root.test_id(id);
    }
    if title.is_some() || subtitle.is_some() || right.is_some() {
        let mut head = view()
            .flex_row()
            .items_end()
            .gap(px(spacing::SM))
            .px(px(spacing::XS));
        let mut title_col = view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap(px(spacing::XS));
        let has_sub = subtitle.is_some();
        if let Some(t) = title {
            title_col = title_col.child(
                text(t)
                    .role(AccessibilityRole::Header)
                    .text_color(Palette::TEXT)
                    .text_size(px(font_section()))
                    .line_height(px(if has_sub {
                        22.0
                    } else if pointer() {
                        18.0
                    } else {
                        20.0
                    }))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        }
        if let Some(sub) = subtitle {
            title_col = title_col.child(hint(sub));
        }
        head = head.child(title_col);
        if let Some(r) = right {
            head = head.child(r);
        }
        root = root.child(head);
    }

    let box_view = view()
        .min_w(px(0.0))
        .flex_col()
        .p(px(spacing::LG))
        .gap(px(spacing::MD))
        .rounded(px(radius_card()))
        .border_curve(BorderCurve::Continuous)
        .bg(Palette::PANEL)
        .border_1()
        .border_color(Palette::BORDER)
        .children(children);

    root.child(box_view).into_element()
}

pub fn list_surface(test_id: Option<&str>, children: Vec<AnyElement>) -> AnyElement {
    let mut v = view()
        .min_w(px(0.0))
        .flex_col()
        .rounded(px(radius_card()))
        .border_curve(BorderCurve::Continuous)
        .bg(Palette::PANEL)
        .border_1()
        .border_color(Palette::BORDER)
        .overflow_hidden()
        .children(children);
    if let Some(id) = test_id {
        v = v.test_id(id);
    }
    v.into_element()
}

pub fn icon_tile(name: IconName, selected: bool) -> AnyElement {
    let ic_color = if selected {
        Palette::ACCENT
    } else {
        Palette::TEXT
    };
    view()
        .w(px(28.0))
        .h(px(28.0))
        .rounded(px(if pointer() { 7.0 } else { 8.0 }))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(Palette::BORDER)
        .bg(Palette::RAISED)
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(icon(name, 16.0, ic_color))
        .into_element()
}

pub struct ListRowProps {
    pub id: Option<String>,
    pub icon: Option<IconName>,
    pub title: String,
    pub subtitle: Option<String>,
    pub value: Option<String>,
    pub tabular: bool,
    pub chevron: bool,
    pub selected: bool,
    pub disabled: bool,
    pub divider: bool,
    pub badge: Option<AnyElement>,
    pub trailing: Option<AnyElement>,
    pub on_press: Option<Box<dyn Fn()>>,
}

impl ListRowProps {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            icon: None,
            title: title.into(),
            subtitle: None,
            value: None,
            tabular: false,
            chevron: false,
            selected: false,
            disabled: false,
            divider: false,
            badge: None,
            trailing: None,
            on_press: None,
        }
    }
}

pub fn list_row(props: ListRowProps) -> AnyElement {
    let selected = props.selected;
    let disabled = props.disabled;
    let mut row = view()
        .min_h(px(control_row()))
        .px(px(if pointer() { 14.0 } else { 16.0 }))
        .py(px(if pointer() { 6.0 } else { 12.0 }))
        .relative()
        .flex_row()
        .items_center()
        .gap(px(if pointer() { 10.0 } else { spacing::MD }))
        .bg(if selected {
            Palette::accent_fill()
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .opacity(if disabled { 0.45 } else { 1.0 });

    if let Some(ref id) = props.id {
        row = row.test_id(id);
    }

    if props.divider {
        row = row.child(
            view()
                .pointer_events(PointerEvents::None)
                .absolute()
                .left(px(if pointer() { 14.0 } else { 16.0 }))
                .right(px(if pointer() { 14.0 } else { 16.0 }))
                .bottom(px(0.0))
                .h(px(1.0))
                .bg(Palette::LINE),
        );
    }

    if let Some(ic) = props.icon {
        row = row.child(icon_tile(ic, selected));
    }

    let mut title_line = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .min_w(px(0.0))
        .child(
            text(props.title.clone())
                .flex_shrink(1.0)
                .min_w(px(72.0))
                .number_of_lines(1u32)
                .text_color(Palette::TEXT)
                .text_size(px(font_sm()))
                .line_height(px(20.0))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                }),
        );
    if let Some(b) = props.badge {
        title_line = title_line.child(b);
    }

    let mut mid = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(title_line);
    if let Some(sub) = props.subtitle {
        mid = mid.child(
            text(sub)
                .min_w(px(0.0))
                .number_of_lines(1u32)
                .text_color(Palette::MUTED)
                .text_size(px(font_note()))
                .line_height(px(18.0)),
        );
    }
    row = row.child(mid);

    if props.value.is_some() || props.trailing.is_some() || props.chevron {
        let mut right = view()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .flex_shrink_0();
        if let Some(val) = props.value {
            let mut vt = text(val)
                .min_w(px(0.0))
                .flex_shrink(1.0)
                .number_of_lines(1u32)
                .text_size(px(font_note()))
                .line_height(px(18.0))
                .text_color(Palette::MUTED);
            if props.tabular {
                vt = vt.tabular_nums();
            }
            right = right.child(vt);
        }
        if let Some(tr) = props.trailing {
            right = right.child(tr);
        }
        if props.chevron {
            right = right.child(icon(IconName::ChevronRight, 16.0, Palette::FAINT));
        }
        row = row.child(right);
    }

    if let Some(handler) = props.on_press {
        row = row
            .role(AccessibilityRole::Button)
            .label(props.title)
            .disabled(disabled)
            .cursor_pointer()
            .when(!disabled && !selected, |v| {
                v.hover(|s| s.bg(Palette::hover()))
            })
            .when(!disabled, |v| v.active(|s| s.bg(Palette::SOFT)))
            .on_press(move || {
                if !disabled {
                    handler();
                }
            });
    }

    row.into_element()
}

pub fn badge(test_id: Option<&str>, tone: StatusTone, label_text: impl Into<String>) -> AnyElement {
    let label_str: String = label_text.into();
    let mut v = view()
        .self_start()
        .flex_shrink_0()
        .min_h(px(24.0))
        .rounded(px(12.0))
        .border_curve(BorderCurve::Continuous)
        .px(px(9.0))
        .py(px(2.0))
        .bg(tone.background())
        .justify_center()
        .accessible(true)
        .label(label_str.clone())
        .accessibility_description(label_str.clone())
        .child(
            text(label_str)
                .number_of_lines(1u32)
                .text_size(px(font_xs()))
                .line_height(px(16.0))
                .font_weight(FontWeight::MEDIUM)
                .tabular_nums()
                .text_color(tone.badge_text_color()),
        );
    if let Some(id) = test_id {
        v = v.test_id(id);
    }
    v.into_element()
}

pub fn alert(
    test_id: Option<&str>,
    tone: StatusTone,
    title: Option<String>,
    body: String,
    dismiss: Option<(String, String, bool, Box<dyn Fn()>)>,
) -> AnyElement {
    let mut col = view().flex_1().min_w(px(0.0)).flex_col().gap(px(2.0));
    let mut alert_desc = String::new();
    if let Some(t) = title {
        alert_desc = t.clone();
        col = col.child(
            text(t)
                .text_size(px(font_note()))
                .line_height(px(18.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tone.text_color()),
        );
    }
    if alert_desc.is_empty() {
        alert_desc = body.clone();
    }
    col = col.child(
        text(body)
            .text_size(px(font_note()))
            .line_height(px(18.0))
            .text_color(Palette::TEXT),
    );

    let mut row = view()
        .w_full()
        .flex_row()
        .items_start()
        .gap(px(spacing::SM))
        .px(px(spacing::MD))
        .py(px(10.0))
        .rounded(px(radius::LG))
        .border_curve(BorderCurve::Continuous)
        .bg(tone.background())
        .accessibility_description(alert_desc)
        .child(
            view()
                .mt(px(1.0))
                .child(icon(IconName::TriangleAlert, 16.0, tone.text_color())),
        )
        .child(col);

    if let Some(id) = test_id {
        row = row.test_id(id);
    }

    if let Some((btn_id, btn_label, loading, on_dismiss)) = dismiss {
        let btn = view()
            .test_id(&btn_id)
            .role(AccessibilityRole::Button)
            .label(btn_label)
            .disabled(loading)
            .w(px(28.0))
            .h(px(28.0))
            .rounded(px(radius::SM))
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(Palette::hover()))
            .on_press(move || {
                if !loading {
                    on_dismiss();
                }
            })
            .child(icon(
                if loading {
                    IconName::LoaderCircle
                } else {
                    IconName::X
                },
                15.0,
                Palette::MUTED,
            ));
        row = row.child(btn);
    }

    row.into_element()
}

pub fn detail(
    label_text: impl Into<String>,
    value_text: impl Into<String>,
    tone: Option<StatusTone>,
    stacked: bool,
) -> AnyElement {
    let narrow = stacked || font_scale() > 1.3 || window().width.0 < 360.0;
    let val_color = tone.map(StatusTone::text_color).unwrap_or(Palette::TEXT);
    let label_el = text(label_text.into())
        .min_w(px(0.0))
        .when(!narrow, |t| t.flex_1())
        .text_size(px(font_note()))
        .line_height(px(20.0))
        .text_color(Palette::MUTED);
    let val_el = text(value_text.into())
        .select_text()
        .min_w(px(0.0))
        .text_size(px(font_sm()))
        .line_height(px(20.0))
        .font_weight(FontWeight::MEDIUM)
        .tabular_nums()
        .text_color(val_color)
        .when(!narrow, |t| t.text_right())
        .when(narrow, |t| t.text_left());

    if narrow {
        view()
            .min_w(px(0.0))
            .w_full()
            .flex_col()
            .gap(px(4.0))
            .min_h(px(28.0))
            .child(label_el)
            .child(val_el)
            .into_element()
    } else {
        view()
            .min_w(px(0.0))
            .w_full()
            .flex_row()
            .gap(px(12.0))
            .min_h(px(28.0))
            .items_start()
            .child(label_el)
            .child(
                view()
                    .flex_grow(2.0)
                    .min_w(px(0.0))
                    .flex_row()
                    .justify_end()
                    .child(val_el),
            )
            .into_element()
    }
}

pub fn empty_state(
    ic: IconName,
    title: impl Into<String>,
    body: impl Into<String>,
    action: Option<AnyElement>,
) -> AnyElement {
    let mut col = view()
        .w_full()
        .p(px(32.0))
        .gap(px(spacing::SM))
        .flex_col()
        .items_center()
        .child(
            view()
                .w(px(44.0))
                .h(px(44.0))
                .border_1()
                .border_color(Palette::BORDER)
                .bg(Palette::RAISED)
                .rounded(px(13.0))
                .border_curve(BorderCurve::Continuous)
                .items_center()
                .justify_center()
                .mb(px(spacing::XS))
                .child(icon(ic, 20.0, Palette::MUTED)),
        )
        .child(
            text(title.into())
                .text_color(Palette::TEXT)
                .text_size(px(font_sm()))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text(body.into())
                .text_color(Palette::MUTED)
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_center()
                .max_w(px(280.0)),
        );
    if let Some(el) = action {
        col = col.child(view().mt(px(4.0)).child(el));
    }
    col.into_element()
}

pub fn speed_grid(upload_bps: f64, download_bps: f64, connected: bool) -> AnyElement {
    let app = use_app();
    let stacked = window().width.0 < 340.0 || font_scale() > 1.35;
    let (up_amt, up_unit) = split_rate(if connected { upload_bps } else { 0.0 });
    let (down_amt, down_unit) = split_rate(if connected { download_bps } else { 0.0 });

    let make_cell =
        |upload: bool, amount: String, unit: String, with_divider: bool| -> AnyElement {
            let mut cell = view()
                .when(!stacked, |v| v.flex_1())
                .min_w(px(0.0))
                .px(px(14.0))
                .py(px(12.0))
                .flex_col()
                .gap(px(4.0));
            if with_divider {
                if stacked {
                    cell = cell.border_t_1().border_t_color(Palette::LINE);
                } else {
                    cell = cell.border_l_1().border_l_color(Palette::LINE);
                }
            }
            cell.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(icon(
                        if upload {
                            IconName::ArrowUp
                        } else {
                            IconName::ArrowDown
                        },
                        14.0,
                        if upload {
                            Palette::CHART_UPLOAD
                        } else {
                            Palette::CHART_DOWNLOAD
                        },
                    ))
                    .child(
                        text(if upload {
                            app.t("上传", "Upload")
                        } else {
                            app.t("下载", "Download")
                        })
                        .text_size(px(font_note()))
                        .line_height(px(18.0))
                        .text_color(Palette::MUTED),
                    ),
            )
            .child(
                view()
                    .flex_row()
                    .items_baseline()
                    .gap(px(4.0))
                    .min_w(px(0.0))
                    .child(
                        text(amount)
                            .number_of_lines(1u32)
                            .flex_shrink(1.0)
                            .text_size(px(font_xl()))
                            .line_height(px(26.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::TEXT)
                            .tabular_nums(),
                    )
                    .child(
                        text(unit)
                            .text_size(px(font_note()))
                            .line_height(px(18.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Palette::MUTED),
                    ),
            )
            .into_element()
        };

    view()
        .min_w(px(0.0))
        .when(stacked, |v| v.flex_col())
        .when(!stacked, |v| v.flex_row())
        .rounded(px(radius_card()))
        .border_curve(BorderCurve::Continuous)
        .bg(Palette::PANEL)
        .border_1()
        .border_color(Palette::BORDER)
        .overflow_hidden()
        .child(make_cell(true, up_amt, up_unit, false))
        .child(make_cell(false, down_amt, down_unit, true))
        .into_element()
}

pub fn well(child: AnyElement) -> AnyElement {
    view()
        .min_w(px(0.0))
        .rounded(px(radius::LG))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(Palette::LINE)
        .bg(Palette::INSET)
        .overflow_hidden()
        .child(child)
        .into_element()
}

pub fn code_block(content: String) -> AnyElement {
    text(content)
        .select_text()
        .font_family("monospace")
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(Palette::CODE)
        .into_element()
}

pub fn loading_view(label_text: String) -> AnyElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(spacing::SM))
        .p(px(spacing::XL))
        .child(icon(IconName::LoaderCircle, 20.0, Palette::MUTED))
        .child(
            text(label_text)
                .text_size(px(font_note()))
                .text_color(Palette::MUTED),
        )
        .into_element()
}
