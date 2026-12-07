use nsh_core::canvas::{LineCap, LineJoin};
use nsh_core::prelude::*;

use crate::locale::format_rate;
use crate::model::TrafficSample;
use crate::ui::tokens::{Palette, font_note, font_xs, radius, spacing};

pub fn traffic_chart(
    samples: Vec<TrafficSample>,
    download_label: String,
    upload_label: String,
) -> AnyElement {
    let height = 140.0f32;
    let width_sig = signal(320.0f32);
    let mut peak = 1024.0f64;
    for s in &samples {
        if s.rx_bytes_per_sec > peak {
            peak = s.rx_bytes_per_sec;
        }
        if s.tx_bytes_per_sec > peak {
            peak = s.tx_bytes_per_sec;
        }
    }
    let max_rate = peak * 1.15;

    let legend = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(spacing::SM))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(14.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            view()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded(px(radius::FULL))
                                .bg(Palette::CHART_DOWNLOAD),
                        )
                        .child(
                            text(download_label)
                                .text_size(px(font_note()))
                                .text_color(Palette::MUTED),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            view()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded(px(radius::FULL))
                                .bg(Palette::CHART_UPLOAD),
                        )
                        .child(
                            text(upload_label)
                                .text_size(px(font_note()))
                                .text_color(Palette::MUTED),
                        ),
                ),
        )
        .child(
            text(format_rate(max_rate))
                .text_size(px(font_xs()))
                .text_color(Palette::FAINT)
                .tabular_nums(),
        );

    let plot = canvas(move || {
        let w = width_sig.get().max(1.0);
        let h = height;
        let pad_top = 8.0f32;
        let pad_bottom = 6.0f32;
        let plot_h = (h - pad_top - pad_bottom).max(1.0);

        let line_col = color(Palette::LINE);
        let dl_col = color(Palette::CHART_DOWNLOAD);
        let ul_col = color(Palette::CHART_UPLOAD);

        let mut p = Painter::new().stroke_color(line_col).line_width(1.0f32);
        for i in 0..=2 {
            let y = pad_top + plot_h * (i as f32) / 2.0;
            p = p.begin_path().move_to(0.0f32, y).line_to(w, y).stroke();
        }

        if !samples.is_empty() {
            let slots = samples.len().max(2);
            let draw_series = |mut painter: Painter,
                               pick: fn(&TrafficSample) -> f64,
                               series_col: Hsla,
                               fill_alpha: f32|
             -> Painter {
                let mut fill_p = painter
                    .save()
                    .global_alpha(fill_alpha)
                    .fill_color(series_col);
                fill_p = fill_p.begin_path();
                for (i, sample) in samples.iter().enumerate() {
                    let x = if samples.len() == 1 {
                        w
                    } else {
                        (i as f32 / (slots - 1) as f32) * w
                    };
                    let ratio = (pick(sample) / max_rate).clamp(0.0, 1.0) as f32;
                    let y = pad_top + plot_h * (1.0 - ratio);
                    if i == 0 {
                        fill_p = fill_p.move_to(x, pad_top + plot_h).line_to(x, y);
                    } else {
                        fill_p = fill_p.line_to(x, y);
                    }
                }
                let last_x = if samples.len() == 1 {
                    w
                } else {
                    ((samples.len() - 1) as f32 / (slots - 1) as f32) * w
                };
                painter = fill_p
                    .line_to(last_x, pad_top + plot_h)
                    .close_path()
                    .fill()
                    .restore();

                let mut stroke_p = painter
                    .stroke_color(series_col)
                    .line_width(2.0f32)
                    .line_cap(LineCap::Round)
                    .line_join(LineJoin::Round)
                    .begin_path();
                for (i, sample) in samples.iter().enumerate() {
                    let x = if samples.len() == 1 {
                        w
                    } else {
                        (i as f32 / (slots - 1) as f32) * w
                    };
                    let ratio = (pick(sample) / max_rate).clamp(0.0, 1.0) as f32;
                    let y = pad_top + plot_h * (1.0 - ratio);
                    if i == 0 {
                        stroke_p = stroke_p.move_to(x, y);
                    } else {
                        stroke_p = stroke_p.line_to(x, y);
                    }
                }
                stroke_p.stroke()
            };

            p = draw_series(p, |s| s.rx_bytes_per_sec, dl_col, 0.16);
            p = draw_series(p, |s| s.tx_bytes_per_sec, ul_col, 0.12);
        }
        p
    })
    .w_full()
    .h(px(height))
    .rounded(px(radius::MD))
    .on_layout(move |b: &Bounds<Points>| {
        if b.size.width.0 > 1.0 {
            width_sig.set(b.size.width.0);
        }
    });

    view()
        .w_full()
        .flex_col()
        .gap(px(spacing::SM))
        .child(legend)
        .child(plot)
        .into_element()
}
