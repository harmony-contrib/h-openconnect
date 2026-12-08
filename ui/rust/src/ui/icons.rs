use std::f32::consts::TAU;

use nsh_core::canvas::{LineCap, LineJoin};
use nsh_core::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    ConcentricPortal,
    Server,
    Activity,
    FileText,
    ScrollText,
    Settings,
    Power,
    ShieldCheck,
    Key,
    Globe,
    Plus,
    Star,
    StarFilled,
    Search,
    RefreshCw,
    ChevronRight,
    ChevronDown,
    ArrowLeft,
    ArrowUp,
    ArrowDown,
    Ellipsis,
    Check,
    X,
    Download,
    FilePenLine,
    Trash2,
    History,
    Palette,
    Info,
    ExternalLink,
    Eye,
    EyeOff,
    LoaderCircle,
    TriangleAlert,
    PanelLeft,
    Copy,
    Play,
    Stop,
    Folder,
    Database,
    QrCode,
    ScanLine,
}

fn draw_icon_shapes(mut p: Painter, name: IconName) -> Painter {
    let circle = |p: Painter, cx: f32, cy: f32, r: f32| -> Painter {
        p.begin_path()
            .arc(cx, cy, r, 0.0f32, TAU)
            .close_path()
            .stroke()
    };
    let filled_circle = |p: Painter, cx: f32, cy: f32, r: f32| -> Painter {
        p.begin_path()
            .arc(cx, cy, r, 0.0f32, TAU)
            .close_path()
            .fill()
    };
    let round_rect_stroke = |p: Painter, x: f32, y: f32, w: f32, h: f32, r: f32| -> Painter {
        p.begin_path()
            .round_rect(bounds(point(px(x), px(y)), size(px(w), px(h))), px(r))
            .stroke()
    };

    match name {
        IconName::ConcentricPortal => {
            p = p
                .stroke_svg("M 18.39 6.47 A 8.6 8.6 0 1 0 18.39 17.53")
                .stroke_svg("M 15.71 8.72 A 5.1 5.1 0 1 0 15.71 15.28");
            p = circle(p, 11.8, 12.0, 1.65);
            p.stroke_svg("M 13.45 12 H 20.6")
        }
        IconName::Server => {
            p = round_rect_stroke(p, 2.0, 2.0, 20.0, 8.0, 2.0);
            p = round_rect_stroke(p, 2.0, 14.0, 20.0, 8.0, 2.0);
            p.stroke_svg("M6 6h.01").stroke_svg("M6 18h.01")
        }
        IconName::Activity => p.stroke_svg(
            "M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2",
        ),
        IconName::FileText => p
            .stroke_svg("M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z")
            .stroke_svg("M14 2v5a1 1 0 0 0 1 1h5")
            .stroke_svg("M10 9H8")
            .stroke_svg("M16 13H8")
            .stroke_svg("M16 17H8"),
        IconName::ScrollText => p
            .stroke_svg("M15 12h-5")
            .stroke_svg("M15 8h-5")
            .stroke_svg("M19 17V5a2 2 0 0 0-2-2H4")
            .stroke_svg("M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3"),
        IconName::Settings => {
            p = p.stroke_svg("M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915");
            circle(p, 12.0, 12.0, 3.0)
        }
        IconName::Power => p
            .stroke_svg("M12 2v10")
            .stroke_svg("M18.4 6.6a9 9 0 1 1-12.77.04"),
        IconName::ShieldCheck => p
            .stroke_svg("M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z")
            .stroke_svg("m9 12 2 2 4-4"),
        IconName::Key => {
            p = p
                .stroke_svg("m15.5 7.5 2.3 2.3a1 1 0 0 0 1.4 0l2.1-2.1a1 1 0 0 0 0-1.4L19 4")
                .stroke_svg("m21 2-9.6 9.6");
            circle(p, 7.5, 15.5, 5.5)
        }
        IconName::Globe => {
            p = circle(p, 12.0, 12.0, 10.0);
            p.stroke_svg("M2 12h20")
                .stroke_svg("M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z")
        }
        IconName::Plus => p.stroke_svg("M5 12h14").stroke_svg("M12 5v14"),
        IconName::Star => p.stroke_svg("M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"),
        IconName::StarFilled => {
            let d = "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z";
            p.fill_svg(d).stroke_svg(d)
        }
        IconName::Search => {
            p = p.stroke_svg("m21 21-4.34-4.34");
            circle(p, 11.0, 11.0, 8.0)
        }
        IconName::RefreshCw => p
            .stroke_svg("M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8")
            .stroke_svg("M21 3v5h-5")
            .stroke_svg("M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16")
            .stroke_svg("M8 16H3v5"),
        IconName::ChevronRight => p.stroke_svg("m9 18 6-6-6-6"),
        IconName::ChevronDown => p.stroke_svg("m6 9 6 6 6-6"),
        IconName::ArrowLeft => p.stroke_svg("m12 19-7-7 7-7").stroke_svg("M19 12H5"),
        IconName::ArrowUp => p.stroke_svg("m5 12 7-7 7 7").stroke_svg("M12 19V5"),
        IconName::ArrowDown => p.stroke_svg("M12 5v14").stroke_svg("m19 12-7 7-7-7"),
        IconName::Ellipsis => {
            p = filled_circle(p, 12.0, 12.0, 1.3);
            p = filled_circle(p, 19.0, 12.0, 1.3);
            filled_circle(p, 5.0, 12.0, 1.3)
        }
        IconName::Check => p.stroke_svg("M20 6 9 17l-5-5"),
        IconName::X => p.stroke_svg("M18 6 6 18").stroke_svg("m6 6 12 12"),
        IconName::Download => p
            .stroke_svg("M12 15V3")
            .stroke_svg("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4")
            .stroke_svg("m7 10 5 5 5-5"),
        IconName::FilePenLine => p
            .stroke_svg("M14.364 13.634a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506l4.013-4.009a1 1 0 0 0-3.004-3.004z")
            .stroke_svg("M14.487 7.858A1 1 0 0 1 14 7V2")
            .stroke_svg("M20 19.645V20a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l2.516 2.516")
            .stroke_svg("M8 18h1"),
        IconName::Trash2 => p
            .stroke_svg("M10 11v6")
            .stroke_svg("M14 11v6")
            .stroke_svg("M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6")
            .stroke_svg("M3 6h18")
            .stroke_svg("M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"),
        IconName::History => p
            .stroke_svg("M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8")
            .stroke_svg("M3 3v5h5")
            .stroke_svg("M12 7v5l4 2"),
        IconName::Palette => {
            p = p.stroke_svg("M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z");
            p = filled_circle(p, 13.5, 6.5, 0.8);
            p = filled_circle(p, 17.5, 10.5, 0.8);
            p = filled_circle(p, 6.5, 12.5, 0.8);
            filled_circle(p, 8.5, 7.5, 0.8)
        }
        IconName::Info => {
            p = circle(p, 12.0, 12.0, 10.0);
            p.stroke_svg("M12 16v-4").stroke_svg("M12 8h.01")
        }
        IconName::ExternalLink => p
            .stroke_svg("M15 3h6v6")
            .stroke_svg("M10 14 21 3")
            .stroke_svg("M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"),
        IconName::Eye => {
            p = p.stroke_svg("M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0");
            circle(p, 12.0, 12.0, 3.0)
        }
        IconName::EyeOff => p
            .stroke_svg("M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49")
            .stroke_svg("M14.084 14.158a3 3 0 0 1-4.242-4.242")
            .stroke_svg("M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143")
            .stroke_svg("m2 2 20 20"),
        IconName::LoaderCircle => p.stroke_svg("M21 12a9 9 0 1 1-6.219-8.56"),
        IconName::TriangleAlert => p
            .stroke_svg("m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3")
            .stroke_svg("M12 9v4")
            .stroke_svg("M12 17h.01"),
        IconName::PanelLeft => {
            p = round_rect_stroke(p, 3.0, 3.0, 18.0, 18.0, 2.0);
            p.stroke_svg("M9 3v18")
        }
        IconName::Copy => {
            p = round_rect_stroke(p, 8.0, 8.0, 14.0, 14.0, 2.0);
            p.stroke_svg("M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2")
        }
        IconName::Play => p.stroke_svg(
            "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z",
        ),
        IconName::Stop => p
            .begin_path()
            .round_rect(bounds(point(px(6.0), px(6.0)), size(px(12.0), px(12.0))), px(2.4))
            .fill(),
        IconName::Folder => p.stroke_svg(
            "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
        ),
        IconName::Database => p
            .begin_path()
            .ellipse(
                point(px(12.0), px(5.0)),
                size(px(9.0), px(3.0)),
                radians(0.0),
                radians(0.0),
                radians(TAU),
                false,
            )
            .stroke()
            .stroke_svg("M3 5V19A9 3 0 0 0 21 19V5")
            .stroke_svg("M3 12A9 3 0 0 0 21 12"),
        IconName::QrCode => {
            p = round_rect_stroke(p, 3.0, 3.0, 5.0, 5.0, 1.0);
            p = round_rect_stroke(p, 16.0, 3.0, 5.0, 5.0, 1.0);
            p = round_rect_stroke(p, 3.0, 16.0, 5.0, 5.0, 1.0);
            p.stroke_svg("M21 16h-3a2 2 0 0 0-2 2v3")
                .stroke_svg("M21 21v.01")
                .stroke_svg("M12 7v3a2 2 0 0 1-2 2H7")
                .stroke_svg("M3 12h.01")
                .stroke_svg("M12 3h.01")
                .stroke_svg("M12 16v.01")
                .stroke_svg("M16 12h1")
                .stroke_svg("M21 12v.01")
                .stroke_svg("M12 21v-1")
        }
        IconName::ScanLine => p
            .stroke_svg("M3 7V5a2 2 0 0 1 2-2h2")
            .stroke_svg("M17 3h2a2 2 0 0 1 2 2v2")
            .stroke_svg("M21 17v2a2 2 0 0 1-2 2h-2")
            .stroke_svg("M7 21H5a2 2 0 0 1-2-2v-2")
            .stroke_svg("M7 12h10"),
    }
}

pub fn icon(name: IconName, icon_size: f32, adaptive: AdaptiveColor) -> AnyElement {
    icon_with_stroke(name, icon_size, adaptive, 1.9)
}

/// Continuously rotating loading indicator driven by NSH's native UI-thread
/// animation graph (`bind_rotate` 0° -> 360° linear loop). Respects system
/// reduce-motion preference and stops automatically when unmounted.
pub fn spinner(icon_size: f32, adaptive: AdaptiveColor) -> AnyElement {
    let angle = animated_value(0.0);
    let anim = Animation::timing(&angle, 360.0, Timing::new(900.0, Easing::Linear))
        .looped(None)
        .reset_before_iteration(true);

    let anim_eff = anim.clone();
    let angle_eff = angle.clone();
    effect(move || {
        if reduce_motion() {
            anim_eff.stop();
            angle_eff.set(0.0);
        } else {
            let _ = anim_eff.start();
        }
    });

    let anim_clean = anim.clone();
    cleanup(move || {
        anim_clean.stop();
    });

    view()
        .role(AccessibilityRole::Progressbar)
        .w(px(icon_size))
        .h(px(icon_size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .bind_rotate(&angle)
        .child(icon(IconName::LoaderCircle, icon_size, adaptive))
        .into_element()
}

pub fn icon_with_stroke(
    name: IconName,
    icon_size: f32,
    adaptive: AdaptiveColor,
    stroke_width: f32,
) -> AnyElement {
    let scale = icon_size / 24.0;
    canvas(move || {
        let resolved = color(adaptive);
        let p = Painter::new()
            .save()
            .scale(scale, scale)
            .stroke_color(resolved)
            .fill_color(resolved)
            .line_width(stroke_width)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round);
        draw_icon_shapes(p, name).restore()
    })
    .w(px(icon_size))
    .h(px(icon_size))
    .flex_shrink_0()
    .pointer_events(PointerEvents::None)
    .into_element()
}

pub fn reactive_icon(
    name: impl Fn() -> IconName + 'static,
    icon_size: f32,
    adaptive: impl Fn() -> AdaptiveColor + 'static,
    stroke_width: impl Fn() -> f32 + 'static,
) -> AnyElement {
    let scale = icon_size / 24.0;
    canvas(move || {
        let resolved = color(adaptive());
        let p = Painter::new()
            .save()
            .scale(scale, scale)
            .stroke_color(resolved)
            .fill_color(resolved)
            .line_width(stroke_width())
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round);
        draw_icon_shapes(p, name()).restore()
    })
    .w(px(icon_size))
    .h(px(icon_size))
    .flex_shrink_0()
    .pointer_events(PointerEvents::None)
    .into_element()
}
