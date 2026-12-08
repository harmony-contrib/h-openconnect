use std::rc::Rc;

use nsh_core::element::input;
use nsh_core::prelude::*;

use crate::ui::context::{ConfirmRequest, use_app};
use crate::ui::icons::{IconName, icon};
use crate::ui::tokens::{
    Palette, StatusTone, control_field, control_height, control_small, font_note, font_sm, font_xs,
    pointer, radius, radius_card, radius_control, spacing,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTone {
    Primary,
    Secondary,
    Stop,
    Danger,
    Link,
}

pub struct ActionProps {
    pub id: Option<String>,
    pub label: String,
    pub tone: ActionTone,
    pub small: bool,
    pub full_width: bool,
    pub icon: Option<IconName>,
    pub loading: bool,
    pub disabled: bool,
    pub on_press: Box<dyn Fn()>,
}

impl ActionProps {
    pub fn new(label: impl Into<String>, on_press: impl Fn() + 'static) -> Self {
        Self {
            id: None,
            label: label.into(),
            tone: ActionTone::Secondary,
            small: false,
            full_width: false,
            icon: None,
            loading: false,
            disabled: false,
            on_press: Box::new(on_press),
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn tone(mut self, tone: ActionTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn icon(mut self, ic: IconName) -> Self {
        self.icon = Some(ic);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub fn action_button(props: ActionProps) -> AnyElement {
    let disabled = props.disabled || props.loading;
    let h = if props.small {
        control_small()
    } else {
        control_height()
    };
    let (bg, hover_bg, active_bg, border_col, fg) = match props.tone {
        ActionTone::Primary => (
            Palette::BRAND_FILL,
            Palette::BRAND_FILL,
            Palette::BRAND_BORDER,
            Palette::BRAND_BORDER,
            Palette::PRIMARY_TEXT,
        ),
        ActionTone::Stop => (
            Palette::STOP_FILL,
            Palette::STOP_HOVER,
            Palette::STOP_PRESSED,
            Palette::STOP_BORDER,
            Palette::ON_STOP,
        ),
        ActionTone::Danger => (
            Palette::danger_fill(),
            Palette::danger_fill(),
            Palette::danger_fill(),
            Palette::DANGER,
            Palette::DANGER,
        ),
        ActionTone::Link => (
            AdaptiveColor::TRANSPARENT,
            Palette::hover(),
            Palette::SOFT,
            AdaptiveColor::TRANSPARENT,
            Palette::ACCENT,
        ),
        ActionTone::Secondary => (
            Palette::RAISED,
            Palette::RAISED_HOVER,
            Palette::RAISED_PRESSED,
            Palette::BORDER,
            Palette::TEXT,
        ),
    };

    let mut btn = view()
        .role(AccessibilityRole::Button)
        .label(props.label.clone())
        .disabled(disabled)
        .min_h(px(h))
        .px(px(if props.tone == ActionTone::Link {
            6.0
        } else if props.small {
            10.0
        } else {
            16.0
        }))
        .when(props.full_width, |v| v.w_full())
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .bg(bg)
        .when(props.tone != ActionTone::Link, |v| {
            v.border_1().border_color(border_col)
        })
        .opacity(if disabled { 0.5 } else { 1.0 })
        .cursor_pointer()
        .when(!disabled, |v| {
            v.hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(active_bg))
        })
        .on_press(move || {
            if !disabled {
                (props.on_press)();
            }
        });

    if let Some(ref id) = props.id {
        btn = btn.test_id(id);
    }

    if props.loading {
        btn = btn.child(icon(
            IconName::LoaderCircle,
            if props.small { 14.0 } else { 16.0 },
            fg,
        ));
    } else if let Some(ic) = props.icon {
        btn = btn.child(icon(ic, if props.small { 14.0 } else { 16.0 }, fg));
    }

    btn = btn.child(
        text(props.label)
            .number_of_lines(1u32)
            .text_size(px(if props.small { font_note() } else { font_sm() }))
            .font_weight(
                if props.tone == ActionTone::Primary || props.tone == ActionTone::Stop {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                },
            )
            .text_color(fg),
    );

    btn.into_element()
}

pub fn actions_row(align_start: bool, children: Vec<AnyElement>) -> AnyElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .when(align_start, |v| v.justify_start())
        .when(!align_start, |v| v.justify_end())
        .gap(px(spacing::SM))
        .children(children)
        .into_element()
}

pub fn icon_button(
    id: Option<&str>,
    ic: IconName,
    label_text: impl Into<String>,
    small: bool,
    icon_color: AdaptiveColor,
    disabled: bool,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let dim = if small {
        if pointer() { 26.0 } else { 34.0 }
    } else if pointer() {
        30.0
    } else {
        40.0
    };
    let mut btn = view()
        .role(AccessibilityRole::Button)
        .label(label_text.into())
        .disabled(disabled)
        .w(px(dim))
        .h(px(dim))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .items_center()
        .justify_center()
        .opacity(if disabled { 0.45 } else { 1.0 })
        .cursor_pointer()
        .when(!disabled, |v| {
            v.hover(|s| s.bg(Palette::hover()))
                .active(|s| s.bg(Palette::SOFT))
        })
        .on_press(move || {
            if !disabled {
                on_press();
            }
        })
        .child(icon(ic, if small { 16.0 } else { 18.0 }, icon_color));
    if let Some(id_str) = id {
        btn = btn.test_id(id_str);
    }
    btn.into_element()
}

pub fn external_link(id: &str, label_text: impl Into<String>, href: &'static str) -> AnyElement {
    let app = use_app();
    let label_str: String = label_text.into();
    let url = href.to_owned();
    action_button(
        ActionProps::new(label_str, move || {
            let client = app.client().clone();
            let target = url.clone();
            app.client().spawn_task(async move {
                client.open_external_url(&target).await;
            });
        })
        .id(id)
        .small()
        .tone(ActionTone::Secondary)
        .icon(IconName::ExternalLink),
    )
}

pub fn toggle_row(
    id: &str,
    label_text: impl Into<String>,
    description: Option<String>,
    value: bool,
    on_change: impl Fn(bool) + 'static,
) -> AnyElement {
    let label_str: String = label_text.into();
    let mut left = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(
            text(label_str.clone())
                .text_size(px(font_sm()))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::TEXT),
        );
    if let Some(desc) = description {
        left = left.child(
            text(desc)
                .text_size(px(font_note()))
                .line_height(px(18.0))
                .text_color(Palette::MUTED),
        );
    }

    let knob = view()
        .w(px(20.0))
        .h(px(20.0))
        .rounded(px(radius::FULL))
        .bg(Palette::KNOB)
        .border_1()
        .border_color(if value {
            Palette::BRAND_BORDER
        } else {
            Palette::FIELD_BORDER
        });

    let track = view()
        .w(px(44.0))
        .h(px(26.0))
        .px(px(2.0))
        .rounded(px(radius::FULL))
        .border_1()
        .border_color(if value {
            Palette::BRAND_BORDER
        } else {
            Palette::TRACK_BORDER
        })
        .bg(if value {
            Palette::BRAND_FILL
        } else {
            Palette::TRACK
        })
        .flex_row()
        .items_center()
        .when(value, |v| v.justify_end())
        .when(!value, |v| v.justify_start())
        .flex_shrink_0()
        .child(knob);

    view()
        .test_id(id)
        .role(AccessibilityRole::Switch)
        .label(label_str)
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(spacing::MD))
        .cursor_pointer()
        .on_press(move || on_change(!value))
        .child(left)
        .child(track)
        .into_element()
}

pub fn check_row(
    id: &str,
    label_text: impl Into<String>,
    description: Option<String>,
    value: bool,
    on_change: impl Fn(bool) + 'static,
) -> AnyElement {
    let label_str: String = label_text.into();
    let box_dim = if pointer() { 18.0 } else { 22.0 };
    let mut checkbox = view()
        .w(px(box_dim))
        .h(px(box_dim))
        .rounded(px(6.0))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(if value {
            Palette::BRAND_BORDER
        } else {
            Palette::FIELD_BORDER
        })
        .bg(if value {
            Palette::BRAND_FILL
        } else {
            Palette::FIELD
        })
        .items_center()
        .justify_center()
        .flex_shrink_0();
    if value {
        checkbox = checkbox.child(icon(IconName::Check, 13.0, Palette::PRIMARY_TEXT));
    }

    let mut right = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(
            text(label_str.clone())
                .text_size(px(font_sm()))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::TEXT),
        );
    if let Some(desc) = description {
        right = right.child(
            text(desc)
                .text_size(px(font_note()))
                .line_height(px(18.0))
                .text_color(Palette::MUTED),
        );
    }

    view()
        .test_id(id)
        .role(AccessibilityRole::Checkbox)
        .label(label_str)
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(spacing::MD))
        .py(px(2.0))
        .cursor_pointer()
        .on_press(move || on_change(!value))
        .child(checkbox)
        .child(right)
        .into_element()
}

pub fn radio_group(
    id_prefix: &str,
    value: &str,
    options: Vec<(String, String)>,
    on_change: Rc<dyn Fn(String)>,
) -> AnyElement {
    let total = options.len();
    let rows: Vec<AnyElement> = options
        .into_iter()
        .enumerate()
        .map(|(idx, (opt_val, opt_label))| {
            let selected = opt_val == value;
            let handler = on_change.clone();
            let chosen = opt_val.clone();
            let mut row = view()
                .test_id(&format!("{id_prefix}-{opt_val}"))
                .role(AccessibilityRole::Radio)
                .label(opt_label.clone())
                .w_full()
                .min_h(px(if pointer() { 40.0 } else { 52.0 }))
                .px(px(16.0))
                .py(px(10.0))
                .relative()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(spacing::MD))
                .bg(if selected {
                    Palette::accent_fill()
                } else {
                    AdaptiveColor::TRANSPARENT
                })
                .cursor_pointer()
                .hover(move |s| if selected { s } else { s.bg(Palette::hover()) })
                .on_press(move || handler(chosen.clone()))
                .child(
                    text(opt_label)
                        .flex_1()
                        .text_size(px(font_sm()))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(Palette::TEXT),
                )
                .child(
                    view()
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(px(radius::FULL))
                        .border_1()
                        .border_color(if selected {
                            Palette::ACCENT
                        } else {
                            Palette::FIELD_BORDER
                        })
                        .items_center()
                        .justify_center()
                        .when(selected, |v| {
                            v.child(
                                view()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .rounded(px(radius::FULL))
                                    .bg(Palette::ACCENT),
                            )
                        }),
                );
            if idx + 1 < total {
                row = row.child(
                    view()
                        .pointer_events(PointerEvents::None)
                        .absolute()
                        .left(px(16.0))
                        .right(px(16.0))
                        .bottom(px(0.0))
                        .h(px(1.0))
                        .bg(Palette::LINE),
                );
            }
            row.into_element()
        })
        .collect();
    view().w_full().flex_col().children(rows).into_element()
}

pub struct FieldProps {
    pub id: String,
    pub label: String,
    pub placeholder: String,
    pub value: Rc<dyn Fn() -> String>,
    pub password: bool,
    pub readonly: bool,
    pub keyboard_type: KeyboardType,
    pub on_change: Box<dyn Fn(String)>,
    pub on_submit: Option<Box<dyn Fn()>>,
}

impl FieldProps {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
        on_change: impl Fn(String) + 'static,
    ) -> Self {
        let initial = value.into();
        Self::reactive(id, label, move || initial.clone(), on_change)
    }

    pub fn reactive(
        id: impl Into<String>,
        label: impl Into<String>,
        value: impl Fn() -> String + 'static,
        on_change: impl Fn(String) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: String::new(),
            value: Rc::new(value),
            password: false,
            readonly: false,
            keyboard_type: KeyboardType::Default,
            on_change: Box::new(on_change),
            on_submit: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    pub fn keyboard_type(mut self, kt: KeyboardType) -> Self {
        self.keyboard_type = kt;
        self
    }

    pub fn on_submit(mut self, f: impl Fn() + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }
}

pub fn text_field(props: FieldProps) -> AnyElement {
    let reveal = signal(false);
    let is_password = props.password;
    let placeholder_col = color(Palette::FAINT);
    let on_change = Rc::new(props.on_change);
    let on_submit = props.on_submit.map(Rc::new);

    let val_fn = props.value;
    let mut inp = input()
        .test_id(&props.id)
        .value(move || val_fn())
        .placeholder(props.placeholder)
        .placeholder_color(placeholder_col)
        .readonly(props.readonly)
        .keyboard_type(props.keyboard_type)
        .auto_capitalize(AutoCapitalize::None)
        .auto_correct(false)
        .masked(move || is_password && !reveal.get())
        .flex_1()
        .min_w(px(0.0))
        .h(px(control_field() - 2.0))
        .text_size(px(font_sm()))
        .text_color(Palette::TEXT)
        .on_change(move |val: &str| {
            on_change(val.to_owned());
        });

    if let Some(submit_fn) = on_submit {
        inp = inp.on_submit(move |_: &str| {
            submit_fn();
        });
    }

    let mut box_row = view()
        .w_full()
        .min_h(px(control_field()))
        .px(px(12.0))
        .flex_row()
        .items_center()
        .gap(px(spacing::SM))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(Palette::FIELD_BORDER)
        .bg(if props.readonly {
            Palette::INSET
        } else {
            Palette::FIELD
        })
        .child(inp);

    if is_password {
        box_row = box_row.child(
            view()
                .role(AccessibilityRole::Button)
                .label("Toggle password visibility")
                .w(px(28.0))
                .h(px(28.0))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_press(move || reveal.set(!reveal.get_untracked()))
                .child(dynamic(move || {
                    icon(
                        if reveal.get() {
                            IconName::EyeOff
                        } else {
                            IconName::Eye
                        },
                        16.0,
                        Palette::MUTED,
                    )
                })),
        );
    }

    let mut col = view().w_full().flex_col().gap(px(spacing::XS));
    if !props.label.is_empty() {
        col = col.child(
            text(props.label)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::TEXT),
        );
    }
    col.child(box_row).into_element()
}

pub fn search_field(
    id: &str,
    placeholder_text: impl Into<String>,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(String) + 'static,
) -> AnyElement {
    let placeholder_col = color(Palette::FAINT);
    let val_rc: Rc<dyn Fn() -> String> = Rc::new(value);
    let val_inp = val_rc.clone();
    let val_clear = val_rc.clone();
    let cb = Rc::new(on_change);
    let cb_clear = cb.clone();
    let clear_id = format!("{id}-clear");

    view()
        .w_full()
        .min_h(px(if pointer() { 32.0 } else { 40.0 }))
        .px(px(10.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(Palette::FIELD_BORDER)
        .bg(Palette::FIELD)
        .child(icon(IconName::Search, 15.0, Palette::MUTED))
        .child(
            input()
                .test_id(id)
                .value(move || val_inp())
                .placeholder(placeholder_text.into())
                .placeholder_color(placeholder_col)
                .auto_capitalize(AutoCapitalize::None)
                .auto_correct(false)
                .flex_1()
                .min_w(px(0.0))
                .h(px(if pointer() { 30.0 } else { 38.0 }))
                .text_size(px(font_note()))
                .text_color(Palette::TEXT)
                .on_change(move |v: &str| cb(v.to_owned())),
        )
        .child(dynamic(move || {
            if val_clear().is_empty() {
                return None;
            }
            let cb_c = cb_clear.clone();
            Some(icon_button(
                Some(&clear_id),
                IconName::X,
                "Clear",
                true,
                Palette::MUTED,
                false,
                move || cb_c(String::new()),
            ))
        }))
        .into_element()
}

pub struct TabOption {
    pub value: String,
    pub label: String,
    pub count: Option<usize>,
}

pub fn segmented_tabs(
    id_prefix: &str,
    selected: &str,
    small: bool,
    inline: bool,
    options: Vec<TabOption>,
    on_change: Rc<dyn Fn(String)>,
) -> AnyElement {
    let item_h = if small {
        if pointer() { 24.0 } else { 32.0 }
    } else if pointer() {
        30.0
    } else {
        36.0
    };

    let tabs: Vec<AnyElement> = options
        .into_iter()
        .map(|opt| {
            let is_active = opt.value == selected;
            let val = opt.value.clone();
            let cb = on_change.clone();
            let display = match opt.count {
                Some(n) => format!("{} ({n})", opt.label),
                None => opt.label.clone(),
            };
            view()
                .test_id(&format!("{id_prefix}-{}", opt.value))
                .role(AccessibilityRole::Tab)
                .label(display.clone())
                .when(!inline, |v| v.flex_1())
                .min_h(px(item_h))
                .px(px(if small { 10.0 } else { 12.0 }))
                .rounded(px(radius_control() - 2.0))
                .border_curve(BorderCurve::Continuous)
                .bg(if is_active {
                    Palette::PANEL
                } else {
                    AdaptiveColor::TRANSPARENT
                })
                .when(is_active, |v| v.border_1().border_color(Palette::BORDER))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_press(move || cb(val.clone()))
                .child(
                    text(display)
                        .number_of_lines(1u32)
                        .text_size(px(if small { font_xs() } else { font_note() }))
                        .font_weight(if is_active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .tabular_nums()
                        .text_color(if is_active {
                            Palette::TEXT
                        } else {
                            Palette::MUTED
                        }),
                )
                .into_element()
        })
        .collect();

    view()
        .when(!inline, |v| v.w_full())
        .p(px(3.0))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .bg(Palette::SOFT)
        .border_1()
        .border_color(Palette::LINE)
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .children(tabs)
        .into_element()
}

/// Interactive dropdown/picker rendered via a clean modal selector overlay.
pub fn select_field(
    id: &str,
    label_text: &str,
    hide_label: bool,
    current_value: String,
    options: Vec<(String, String)>,
    on_change: Rc<dyn Fn(String)>,
) -> AnyElement {
    let open = signal(false);
    let current_label = options
        .iter()
        .find(|(v, _)| *v == current_value)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| current_value.clone());

    let trigger_id = id.to_owned();
    let title_str = label_text.to_owned();
    let cur_for_modal = current_value.clone();
    let opts_for_modal = options.clone();

    let trigger = view()
        .test_id(&trigger_id)
        .role(AccessibilityRole::Button)
        .label(format!("{label_text}: {current_label}"))
        .w_full()
        .min_h(px(control_field()))
        .px(px(12.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(spacing::SM))
        .rounded(px(radius_control()))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(Palette::FIELD_BORDER)
        .bg(Palette::FIELD)
        .cursor_pointer()
        .hover(|s| s.bg(Palette::RAISED_HOVER))
        .on_press(move || open.set(true))
        .child(
            text(current_label)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1u32)
                .text_size(px(font_sm()))
                .text_color(Palette::TEXT),
        )
        .child(icon(IconName::ChevronDown, 16.0, Palette::MUTED));

    let id_prefix = trigger_id.clone();
    let modal = when(
        move || open.get(),
        move || {
            let cb = on_change.clone();
            let opts = opts_for_modal.clone();
            let cur = cur_for_modal.clone();
            let pfx = id_prefix.clone();
            let title = title_str.clone();
            dialog_overlay(
                title,
                None,
                380.0,
                move || open.set(false),
                vec![radio_group(
                    &format!("{pfx}-opt"),
                    &cur,
                    opts,
                    Rc::new(move |selected| {
                        open.set(false);
                        cb(selected);
                    }),
                )],
                None,
            )
        },
    );

    let mut col = view().w_full().flex_col().gap(px(spacing::XS));
    if !hide_label && !label_text.is_empty() {
        col = col.child(
            text(label_text.to_owned())
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::TEXT),
        );
    }
    col.child(trigger).child(modal).into_element()
}

pub struct MenuCommand {
    pub id: String,
    pub label: String,
    pub icon: IconName,
    pub danger: bool,
    pub disabled: bool,
    pub disabled_reason: Option<String>,
    pub run: Rc<dyn Fn()>,
}

pub fn menu_trigger_button(
    id: String,
    title: String,
    subtitle: Option<String>,
    commands: Vec<MenuCommand>,
) -> AnyElement {
    let open = signal(false);
    let btn = icon_button(
        Some(&id),
        IconName::Ellipsis,
        title.clone(),
        true,
        Palette::MUTED,
        false,
        move || open.set(true),
    );

    let sheet = when(
        move || open.get(),
        move || {
            let items: Vec<AnyElement> = commands
                .iter()
                .map(|cmd| {
                    let fg = if cmd.danger {
                        Palette::DANGER
                    } else {
                        Palette::TEXT
                    };
                    let disabled = cmd.disabled;
                    let runner = cmd.run.clone();
                    let mut row = view()
                        .test_id(&cmd.id)
                        .role(AccessibilityRole::Button)
                        .label(cmd.label.clone())
                        .disabled(disabled)
                        .w_full()
                        .min_h(px(44.0))
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(radius_control()))
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .opacity(if disabled { 0.45 } else { 1.0 })
                        .cursor_pointer()
                        .when(!disabled, |v| {
                            v.hover(|s| s.bg(Palette::hover()))
                                .active(|s| s.bg(Palette::SOFT))
                        })
                        .on_press(move || {
                            if !disabled {
                                open.set(false);
                                runner();
                            }
                        })
                        .child(icon(cmd.icon, 16.0, fg))
                        .child(
                            text(cmd.label.clone())
                                .flex_1()
                                .text_size(px(font_sm()))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg),
                        );
                    if let Some(ref reason) = cmd.disabled_reason {
                        row = row.child(
                            text(reason.clone())
                                .text_size(px(font_xs()))
                                .text_color(Palette::MUTED),
                        );
                    }
                    row.into_element()
                })
                .collect();

            dialog_overlay(
                title.clone(),
                subtitle.clone(),
                360.0,
                move || open.set(false),
                vec![
                    view()
                        .w_full()
                        .flex_col()
                        .gap(px(4.0))
                        .children(items)
                        .into_element(),
                ],
                None,
            )
        },
    );

    view()
        .flex_row()
        .items_center()
        .child(btn)
        .child(sheet)
        .into_element()
}

pub fn dialog_overlay(
    title: String,
    subtitle: Option<String>,
    max_width: f32,
    on_close: impl Fn() + 'static,
    body_children: Vec<AnyElement>,
    footer: Option<AnyElement>,
) -> AnyElement {
    let close_rc: Rc<dyn Fn()> = Rc::new(on_close);
    let close_cancel = close_rc.clone();
    let close_scrim = close_rc.clone();
    let close_x = close_rc.clone();

    let mut header_col = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(2.0))
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .text_size(px(17.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Palette::TEXT),
        );
    if let Some(sub) = subtitle {
        header_col = header_col.child(
            text(sub)
                .text_size(px(font_note()))
                .text_color(Palette::MUTED),
        );
    }

    let mut panel = view()
        .w_full()
        .max_w(px(max_width))
        .max_h(px((window().height.0 - 64.0).max(260.0)))
        .p(px(spacing::LG))
        .gap(px(spacing::MD))
        .flex_col()
        .rounded(px(radius::SHEET))
        .border_curve(BorderCurve::Continuous)
        .bg(Palette::PANEL)
        .border_1()
        .border_color(Palette::BORDER)
        .child(
            view()
                .w_full()
                .flex_row()
                .items_start()
                .gap(px(spacing::SM))
                .child(header_col)
                .child(icon_button(
                    Some("dialog-close"),
                    IconName::X,
                    "Close",
                    true,
                    Palette::MUTED,
                    false,
                    move || close_x(),
                )),
        )
        .child(
            scroll().flex_shrink(1.0).child(
                view()
                    .w_full()
                    .flex_col()
                    .gap(px(spacing::MD))
                    .children(body_children),
            ),
        );

    if let Some(foot) = footer {
        panel = panel.child(foot);
    }

    overlay()
        .inset_0()
        .on_cancel(move || close_cancel())
        .child(
            view()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .p(px(spacing::LG))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .bg(Palette::scrim())
                        .on_press(move || close_scrim()),
                )
                .child(panel),
        )
        .into_element()
}

pub fn confirm_dialog_overlay() -> AnyElement {
    let app = use_app();
    let confirm_sig = app.confirm_signal();
    dynamic(move || {
        let Some(req): Option<ConfirmRequest> = confirm_sig.get() else {
            return None;
        };
        let app_close = app.clone();
        let app_cancel = app.clone();
        let app_ok = app.clone();
        let on_confirm = req.on_confirm.clone();
        let mut body = Vec::new();
        if let Some(desc) = req.description {
            body.push(
                text(desc)
                    .text_size(px(font_sm()))
                    .line_height(px(20.0))
                    .text_color(Palette::MUTED)
                    .into_element(),
            );
        }
        let footer = actions_row(
            false,
            vec![
                action_button(
                    ActionProps::new(req.cancel_label, move || app_cancel.close_confirm())
                        .id("confirm-cancel")
                        .tone(ActionTone::Secondary),
                ),
                action_button(
                    ActionProps::new(req.action_label, move || {
                        app_ok.close_confirm();
                        on_confirm();
                    })
                    .id("confirm-accept")
                    .tone(if req.danger {
                        ActionTone::Stop
                    } else {
                        ActionTone::Primary
                    }),
                ),
            ],
        );

        Some(dialog_overlay(
            req.title,
            None,
            400.0,
            move || app_close.close_confirm(),
            body,
            Some(footer),
        ))
    })
}

pub fn toast_viewport() -> AnyElement {
    let app = use_app();
    let toasts = app.toasts_signal();
    dynamic(move || {
        let items = toasts.get();
        if items.is_empty() {
            return None;
        }
        let cards: Vec<AnyElement> = items
            .into_iter()
            .map(|item| {
                let app_dismiss = app.clone();
                let id = item.id;
                let border = match item.tone {
                    StatusTone::Danger => Palette::DANGER,
                    StatusTone::Warning => Palette::WARNING,
                    _ => Palette::BORDER,
                };
                view()
                    .test_id(&format!("toast-{id}"))
                    .w_full()
                    .max_w(px(420.0))
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(radius_card()))
                    .border_curve(BorderCurve::Continuous)
                    .bg(Palette::POPOVER)
                    .border_1()
                    .border_color(border)
                    .flex_row()
                    .items_center()
                    .gap(px(spacing::SM))
                    .child(
                        view()
                            .w(px(8.0))
                            .h(px(8.0))
                            .rounded(px(radius::FULL))
                            .bg(item.tone.dot_color())
                            .flex_shrink_0(),
                    )
                    .child(
                        text(item.message)
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(font_note()))
                            .line_height(px(18.0))
                            .text_color(Palette::TEXT),
                    )
                    .child(icon_button(
                        None,
                        IconName::X,
                        app_dismiss.t("关闭通知", "Dismiss"),
                        true,
                        Palette::MUTED,
                        false,
                        move || app_dismiss.dismiss_toast(id),
                    ))
                    .into_element()
            })
            .collect();

        Some(
            overlay()
                .inset_0()
                .pointer_events(PointerEvents::BoxNone)
                .child(
                    view()
                        .absolute()
                        .left(px(spacing::LG))
                        .right(px(spacing::LG))
                        .bottom(px(spacing::LG + safe_area().bottom.0))
                        .items_center()
                        .gap(px(spacing::SM))
                        .pointer_events(PointerEvents::BoxNone)
                        .children(cards),
                )
                .into_element(),
        )
    })
}
