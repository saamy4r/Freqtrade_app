//! Cumulative profit chart, drawn inside the Stats hero.
//!
//! Inline SVG, no charting library. The server already computed the series
//! (`ft_server::compute::cumulative_series`), so this only has to turn numbers
//! into geometry.
//!
//! A step line rather than a smooth one, because that is what the data means:
//! cumulative profit changes discretely the moment a trade closes and is flat
//! in between. Interpolating would draw profit accruing at times when nothing
//! happened.
//!
//! The SVG stretches to its box (`preserveAspectRatio="none"`), so anything
//! that must stay round — the dots, the labels — is HTML positioned by
//! percentage over it rather than drawn inside it.

use dioxus::prelude::*;

use ft_types::api::{CumulativeSeries, SeriesUnit};

use crate::format::{self, Tone};

// Geometry in viewBox units; CSS scales the whole thing.
const W: f64 = 1000.0;
const H: f64 = 300.0;
const PAD_T: f64 = 14.0;
const PAD_B: f64 = 6.0;
const PLOT_H: f64 = H - PAD_T - PAD_B;
/// Share of the width given to the segment from the last closed trade to now.
const LIVE_SHARE: f64 = 0.14;

#[component]
pub fn ProfitChart(
    series: CumulativeSeries,
    /// Where the curve would be now if the open trades closed at the current
    /// price: realised profit plus unrealised P/L, in the series' own unit.
    /// Drawn as a dashed segment from the last closed trade. `None` when
    /// nothing is open.
    #[props(default)]
    live: Option<f64>,
) -> Element {
    // Width of the rendered element, needed to map a pointer position back to
    // a data index. The SVG scales, so CSS pixels and viewBox units differ.
    let mut rendered_width = use_signal(|| 0.0_f64);
    let mut hover = use_signal(|| None::<usize>);

    let points = series.points.clone();
    if points.len() < 2 {
        return rsx! {
            div { class: "spark spark--empty", "Not enough closed trades to plot yet." }
        };
    }

    let values: Vec<f64> = points.iter().map(|p| p.cumulative).collect();
    let last = *values.last().unwrap_or(&0.0);
    let data_min = values.iter().cloned().fold(f64::INFINITY, f64::min);
    let data_max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    // Zero is always in range, so the curve is read against break-even rather
    // than against whatever its own worst point happened to be. The live point
    // is in range too, so the dashed segment never runs off the card.
    let live_value = live.unwrap_or(last);
    let (min, max) = (data_min.min(0.0).min(live_value), data_max.max(0.0).max(live_value));
    let range = (max - min).max(f64::EPSILON);

    let n = points.len();
    // With a live point, the closed trades end short of the right edge and the
    // last stretch belongs to the dashed segment. A fixed share rather than one
    // more step: with hundreds of trades a single step is a pixel wide, and
    // the segment would be a vertical tick nobody notices.
    let closed_w = if live.is_some() { W * (1.0 - LIVE_SHARE) } else { W };
    let x_at = move |i: usize| {
        if i >= n {
            W
        } else {
            closed_w * (i as f64) / ((n - 1) as f64)
        }
    };
    let y_at = move |v: f64| PAD_T + PLOT_H * (1.0 - (v - min) / range);

    // Step-after: hold the previous value until the next trade closes.
    let mut line = String::with_capacity(n * 18);
    for (i, value) in values.iter().enumerate() {
        let (x, y) = (x_at(i), y_at(*value));
        if i == 0 {
            line.push_str(&format!("M{x:.1},{y:.1}"));
        } else {
            line.push_str(&format!("H{x:.1}V{y:.1}"));
        }
    }
    let area = format!("{line}V{H}H0Z");
    let zero_y = y_at(0.0);

    // From the last closed trade to "now": a straight dashed line, because
    // unlike the steps it is not a record of what happened, only where the
    // open trades stand.
    let (last_x, last_y) = (x_at(n - 1), y_at(last));
    let live_geometry = live.map(|v| {
        let (x, y) = (x_at(n), y_at(v));
        let path = format!("M{last_x:.1},{last_y:.1}L{x:.1},{y:.1}");
        let area = format!("{path}V{H}H{last_x:.1}Z");
        (x, y, path, area)
    });
    let unrealised = live.map(|v| v - last);
    let live_tone = Tone::of(unrealised.unwrap_or(0.0)).class();

    let pct = |y: f64| y / H * 100.0;
    let left = |x: f64| x / W * 100.0;

    let hovered = hover();

    let track = move |event: PointerEvent| {
        let width = *rendered_width.peek();
        if width <= 0.0 {
            return;
        }
        let x = (event.data.element_coordinates().x / width).clamp(0.0, 1.0) * W;
        // Past the midpoint of the live stretch, the pointer is on "now".
        let index = if live.is_some() && x > closed_w + (W - closed_w) / 2.0 {
            n
        } else {
            ((x / closed_w).min(1.0) * (n - 1) as f64).round() as usize
        };
        hover.set(Some(index));
    };

    let label = |v: f64| match series.unit {
        SeriesUnit::Percent => format::percent(v / 100.0),
        SeriesUnit::Currency => format::signed(v, 2),
    };

    // What the pointer is over: a closed-trade step, or the live point.
    let hover_info = hovered.and_then(|i| {
        if i < n {
            let p = points[i];
            Some((x_at(i), y_at(p.cumulative), label(p.cumulative), format::datetime(p.time)))
        } else {
            live.map(|v| (x_at(n), y_at(v), label(v), "Now, incl. open trades".to_owned()))
        }
    });

    rsx! {
        div { class: "spark",
            svg {
                class: "spark__svg",
                view_box: "0 0 {W} {H}",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "Cumulative profit: low {label(data_min)}, high {label(data_max)}, now {label(live_value)}",
                onmounted: move |event| async move {
                    if let Ok(rect) = event.get_client_rect().await {
                        rendered_width.set(rect.width());
                    }
                },
                onpointermove: track,
                onpointerdown: track,
                onpointerleave: move |_| hover.set(None),

                line {
                    class: if min < 0.0 && max > 0.0 { "spark__zero" } else { "spark__zero spark__zero--floor" },
                    x1: "0", y1: "{zero_y}", x2: "{W}", y2: "{zero_y}",
                    vector_effect: "non-scaling-stroke",
                }
                path { class: "spark__area", d: "{area}" }
                if let Some((_, _, path, area)) = &live_geometry {
                    path { class: "spark__live-area spark__live-area--{live_tone}", d: "{area}" }
                    path {
                        class: "spark__live spark__live--{live_tone}",
                        d: "{path}",
                        vector_effect: "non-scaling-stroke",
                    }
                }
                path { class: "spark__line", d: "{line}", vector_effect: "non-scaling-stroke" }

                if let Some((x, ..)) = &hover_info {
                    line {
                        class: "spark__cross",
                        x1: "{x}", y1: "0", x2: "{x}", y2: "{H}",
                        vector_effect: "non-scaling-stroke",
                    }
                }
            }

            // Only when the curve actually crosses zero: on a series that never
            // lost money the zero line is the floor, and its label would sit on
            // top of the start of the curve.
            if min < 0.0 && max > 0.0 {
                span { class: "spark__zero-label", style: "top:{pct(zero_y)}%", "0" }
            }

            // The last closed trade keeps its dot; the live point gets a ring.
            if hover_info.is_none() {
                span { class: "spark__dot", style: "left:{left(last_x)}%;top:{pct(last_y)}%" }
            }
            if let Some((x, y, ..)) = &live_geometry {
                span { class: "spark__ring spark__ring--{live_tone}", style: "left:{left(*x)}%;top:{pct(*y)}%" }
            }

            if let Some((x, y, value, when)) = hover_info {
                span { class: "spark__dot", style: "left:{left(x)}%;top:{pct(y)}%" }
                div {
                    class: "spark__tip",
                    // Anchored by the edge nearer the point, so the tip never
                    // hangs off the card at either end.
                    style: if left(x) > 50.0 { "right:{(100.0 - left(x)).max(0.0)}%;transform:translate(14px, -100%)" } else { "left:{left(x)}%;transform:translate(-14px, -100%)" },
                    div { class: "spark__tip-value", "{value}" }
                    div { class: "spark__tip-time", "{when}" }
                }
            }
        }
        div { class: "hero__legend",
            span { "High {label(data_max)}" }
            if let Some(open) = unrealised {
                span { class: "hero__legend-live on-{live_tone}",
                    span { class: "hero__legend-dash" }
                    "Open {label(open)}"
                }
            }
            span { "Low {label(data_min)}" }
        }
    }
}
