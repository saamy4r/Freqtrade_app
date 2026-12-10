//! Price chart with trade markers and a pannable window.
//!
//! The legacy screen carried a candlestick icon but only ever drew a close
//! price line; this draws the line too, for the same reason — at a hundred
//! bars on a phone, wicks are narrower than a finger and add noise rather than
//! information. Full OHLC is decoded and available (`ft_types::Candle`) if that
//! judgement turns out to be wrong.
//!
//! The SVG stretches to its box, so markers and labels — which must keep their
//! shape — are HTML laid over it, positioned by percentage.

use dioxus::prelude::*;

use ft_types::api::TradeOverlay;
use ft_types::freqtrade::Candle;

use crate::components::icons::{Ic, Icon};
use crate::format::{self, Tone};

const W: f64 = 1000.0;
const H: f64 = 400.0;
const PAD_T: f64 = 30.0;
const PAD_B: f64 = 10.0;
const PLOT_H: f64 = H - PAD_T - PAD_B;

/// Bars visible at once, matching the legacy window.
const WINDOW: usize = 100;

/// Gridline values for a range: a round step (1, 2 or 5 × 10ⁿ) giving about
/// four lines, and the decimals that step needs.
fn nice_ticks(lo: f64, hi: f64) -> (Vec<f64>, usize) {
    let raw = (hi - lo) / 4.0;
    if raw <= 0.0 || !raw.is_finite() {
        return (vec![lo], 2);
    }
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * magnitude)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * magnitude);
    let decimals = (-step.log10().floor()).max(0.0) as usize;
    let mut ticks = Vec::new();
    let mut value = (lo / step).ceil() * step;
    while value <= hi && ticks.len() < 8 {
        ticks.push(value);
        value += step;
    }
    (ticks, decimals)
}

#[component]
pub fn PriceChart(
    candles: Vec<Candle>,
    overlays: Vec<TradeOverlay>,
    timeframe: String,
    /// The pair picker, top left of the card.
    picker: Element,
    /// What sits right of the date range: the open trade's side and P/L.
    open: Element,
) -> Element {
    // Offset of the window's first bar. `None` means "the most recent bars",
    // which is where a price chart should open and which cannot be expressed
    // as a number before the candle count is known.
    let mut offset = use_signal(|| None::<usize>);
    let mut drag_from = use_signal(|| None::<(f64, usize)>);
    let mut rendered_width = use_signal(|| 0.0_f64);

    let total = candles.len();
    if total < 2 {
        return rsx! {
            div { class: "card card--chart",
                div { class: "chart-top", {picker} }
                div { class: "empty",
                    span { class: "empty__icon", Icon { icon: Ic::Candles, size: 24 } }
                    div { class: "empty__title", "No candles for this pair yet." }
                }
            }
        };
    }

    let window = WINDOW.min(total);
    let max_offset = total - window;
    // A subscribing read: panning has to re-render. Clamped on every render,
    // so switching to a pair with fewer bars cannot leave the window scrolled
    // past the end.
    let start = offset().unwrap_or(max_offset).min(max_offset);
    let visible = &candles[start..start + window];
    let at_start = start == 0;
    let at_end = start >= max_offset;

    let (from_time, to_time) = (visible[0].time, visible[window - 1].time);
    let last_close = visible[window - 1].close;
    let lo = visible.iter().map(|c| c.close).fold(f64::INFINITY, f64::min);
    let hi = visible.iter().map(|c| c.close).fold(f64::NEG_INFINITY, f64::max);

    let in_window = |t: i64| t >= from_time && t <= to_time;
    // Only trades with an end in the window; an exit with no visible entry is
    // still drawn, with its link running off the edge.
    let drawn: Vec<&TradeOverlay> = overlays
        .iter()
        .filter(|o| in_window(o.entry_time) || o.exit_time.is_some_and(in_window) || (o.is_open && at_end && o.entry_time < from_time))
        .collect();
    // Markers can sit outside the close range; include them so an entry is
    // never drawn off the top of the chart.
    let (lo, hi) = drawn.iter().fold((lo, hi), |(lo, hi), o| {
        let mut r = (lo, hi);
        if in_window(o.entry_time) {
            r = (r.0.min(o.entry_price), r.1.max(o.entry_price));
        }
        if let (Some(t), Some(p)) = (o.exit_time, o.exit_price) {
            if in_window(t) {
                r = (r.0.min(p), r.1.max(p));
            }
        }
        r
    });
    let pad = ((hi - lo) * 0.04).max(f64::EPSILON);
    let (lo, hi) = (lo - pad, hi + pad);
    let range = (hi - lo).max(f64::EPSILON);

    let span = (to_time - from_time).max(1) as f64;
    let x_at = move |t: i64| W * ((t - from_time) as f64 / span);
    let y_at = move |p: f64| PAD_T + PLOT_H * (1.0 - (p - lo) / range);
    let left = |x: f64| x / W * 100.0;
    let top = |y: f64| y / H * 100.0;

    let mut line = String::with_capacity(window * 14);
    for (i, candle) in visible.iter().enumerate() {
        let (x, y) = (x_at(candle.time), y_at(candle.close));
        line.push_str(&format!("{}{x:.1},{y:.1}", if i == 0 { "M" } else { "L" }));
    }
    let area = format!("{line}V{H}H0Z");

    let (ticks, decimals) = nice_ticks(lo, hi);

    // Geometry for each drawn trade: entry point, end point (exit or "now"),
    // and how to mark it.
    struct Mark {
        id: i64,
        entry: Option<(f64, f64)>,
        short: bool,
        end: Option<(f64, f64)>,
        /// "profit", "loss", "flat" for an exit; "open" for a live trade.
        kind: &'static str,
        link: (f64, f64, f64, f64),
    }
    let marks: Vec<Mark> = drawn
        .iter()
        .map(|o| {
            let entry_pt = (x_at(o.entry_time), y_at(o.entry_price));
            let (end, kind) = match (o.exit_time, o.exit_price) {
                (Some(t), Some(p)) => (Some((x_at(t), y_at(p))), Tone::of(o.profit_ratio).class()),
                _ if o.is_open && at_end => (Some((W, y_at(last_close))), "open"),
                _ => (None, "open"),
            };
            let link = match end {
                Some(e) => (entry_pt.0, entry_pt.1, e.0, e.1),
                None => (entry_pt.0, entry_pt.1, entry_pt.0, entry_pt.1),
            };
            Mark {
                id: o.trade_id,
                entry: in_window(o.entry_time).then_some(entry_pt),
                short: o.is_short,
                end: end.filter(|(x, _)| *x >= 0.0 && *x <= W),
                kind,
                link,
            }
        })
        .collect();
    let has_short = drawn.iter().any(|o| o.is_short);
    let has_long = drawn.iter().any(|o| !o.is_short);
    let has_open = marks.iter().any(|m| m.kind == "open" && m.end.is_some());
    let trades_in_view = drawn.len();

    let begin_drag = move |event: PointerEvent| {
        let x = event.data.element_coordinates().x;
        drag_from.set(Some((x, offset.peek().unwrap_or(max_offset).min(max_offset))));
    };
    let on_drag = move |event: PointerEvent| {
        let Some((from_x, from_offset)) = *drag_from.peek() else {
            return;
        };
        let width = *rendered_width.peek();
        if width <= 0.0 {
            return;
        }
        // A drag of the full width moves the window by one full page.
        let dx = event.data.element_coordinates().x - from_x;
        let bars = (dx / width * window as f64).round() as i64;
        // Dragging right reveals older bars, as on every trading chart.
        let next = (from_offset as i64 - bars).clamp(0, max_offset as i64);
        offset.set(Some(next as usize));
    };
    let end_drag = move |_| drag_from.set(None);

    rsx! {
        div { class: "card card--chart",
            div { class: "chart-top",
                {picker}
                // The bot's own timeframe. It is fixed by the strategy, so
                // this is one lit segment rather than a picker.
                if !timeframe.is_empty() {
                    span { class: "seg",
                        span { class: "seg__item seg__item--on", "{timeframe}" }
                    }
                }
            }
            div { class: "chart-head",
                span { class: "chart-head__range", "{format::date_range(from_time, to_time)}" }
                {open}
            }

            div {
                class: "plot",
                onmounted: move |event| async move {
                    if let Ok(rect) = event.get_client_rect().await {
                        rendered_width.set(rect.width());
                    }
                },
                onpointerdown: begin_drag,
                onpointermove: on_drag,
                onpointerup: end_drag,
                onpointerleave: end_drag,

                svg {
                    class: "plot__svg",
                    view_box: "0 0 {W} {H}",
                    preserve_aspect_ratio: "none",
                    role: "img",
                    "aria-label": "Price, {format::date_range(from_time, to_time)}, with {trades_in_view} trades",
                    for value in ticks.iter() {
                        line {
                            key: "{value}",
                            class: "plot__grid",
                            x1: "0", y1: "{y_at(*value)}", x2: "{W}", y2: "{y_at(*value)}",
                            vector_effect: "non-scaling-stroke",
                        }
                    }
                    path { class: "plot__area", d: "{area}" }
                    path { class: "plot__line", d: "{line}", vector_effect: "non-scaling-stroke" }
                    for m in marks.iter() {
                        if m.end.is_some() || m.link.0 != m.link.2 {
                            line {
                                key: "{m.id}",
                                class: "plot__link plot__link--{m.kind}",
                                x1: "{m.link.0}", y1: "{m.link.1}", x2: "{m.link.2}", y2: "{m.link.3}",
                                vector_effect: "non-scaling-stroke",
                            }
                        }
                    }
                }

                for value in ticks.iter() {
                    span {
                        key: "t{value}",
                        class: "plot__tick",
                        style: "top:{top(y_at(*value))}%",
                        "{format::number(*value, decimals)}"
                    }
                }
                for m in marks.iter() {
                    if let Some((x, y)) = m.entry {
                        span {
                            key: "e{m.id}",
                            class: if m.short { "marker marker--short" } else { "marker marker--long" },
                            style: "left:{left(x)}%;top:{top(y)}%",
                        }
                    }
                    if let Some((x, y)) = m.end {
                        span {
                            key: "x{m.id}",
                            class: "dotmark dotmark--{m.kind}",
                            style: "left:{left(x)}%;top:{top(y)}%",
                        }
                    }
                }
            }

            // Identity is never colour alone: each mark is named here, and the
            // shapes differ as well as the hues.
            div { class: "legend",
                if has_short || !has_long {
                    span { class: "legend__item", span { class: "legend__tri legend__tri--short" } "Short entry" }
                }
                if has_long {
                    span { class: "legend__item", span { class: "legend__tri legend__tri--long" } "Long entry" }
                }
                span { class: "legend__item", span { class: "legend__dot legend__dot--profit" } "Profit exit" }
                span { class: "legend__item", span { class: "legend__dot legend__dot--loss" } "Loss exit" }
                if has_open {
                    span { class: "legend__item", span { class: "legend__dot legend__dot--open" } "Open now" }
                }
            }
        }

        div { class: "pager",
            button {
                class: "pager__btn",
                disabled: at_start,
                onclick: move |_| offset.set(Some(start.saturating_sub(window / 2))),
                Icon { icon: Ic::ChevronLeft, size: 16, stroke: 2.0 }
                "Earlier"
            }
            span { class: "pager__info",
                if trades_in_view == 1 { "1 trade in view" } else { "{trades_in_view} trades in view" }
            }
            button {
                class: "pager__btn",
                disabled: at_end,
                onclick: move |_| offset.set(Some((start + window / 2).min(max_offset))),
                "Later"
                Icon { icon: Ic::ChevronRight, size: 16, stroke: 2.0 }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::nice_ticks;

    #[test]
    fn ticks_land_on_round_values() {
        let (ticks, decimals) = nice_ticks(1440.0, 1815.0);
        assert_eq!(ticks, vec![1500.0, 1600.0, 1700.0, 1800.0]);
        assert_eq!(decimals, 0);
        let (ticks, decimals) = nice_ticks(0.0712, 0.0991);
        assert_eq!(decimals, 2);
        assert_eq!(ticks.len(), 2);
    }
}
