//! Trade rows, shared by Open and Closed Trades.

use dioxus::prelude::*;

use ft_types::freqtrade::Trade;

use crate::components::icons::{Ic, Icon};
use crate::components::ui::{Chip, Monogram, PlFigures};
use crate::format::{self, Tone};

fn millis(t: Option<time::OffsetDateTime>) -> Option<i64> {
    t.map(|d| (d.unix_timestamp_nanos() / 1_000_000) as i64)
}

fn symbol_of(trade: &Trade) -> String {
    trade
        .base_currency
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format::base_symbol(&trade.pair).to_owned())
}

fn side(trade: &Trade) -> &'static str {
    if trade.is_short {
        "Short"
    } else {
        "Long"
    }
}

/// One open trade. Tapping the row expands it to show prices and actions; the
/// screen keeps only one expanded at a time.
#[component]
pub fn OpenTradeRow(
    trade: Trade,
    expanded: bool,
    on_toggle: EventHandler<()>,
    /// Shown only when the bot is reachable.
    on_exit: Option<EventHandler<Trade>>,
    /// Manual DCA. Same visibility rules as `on_exit`.
    on_add: Option<EventHandler<Trade>>,
    /// Cancels the trade's unfilled order. Offered in place of DCA while one
    /// is pending, since Freqtrade refuses to add to a trade until it clears.
    on_cancel_order: Option<EventHandler<Trade>>,
    /// The cancel request is in flight.
    #[props(default)]
    cancelling: bool,
) -> Element {
    let symbol = symbol_of(&trade);
    let tone = Tone::of(trade.profit_ratio).class();
    let pending = trade.is_open && trade.has_open_orders;
    let entries = trade.nr_of_successful_entries.filter(|n| *n > 1);
    let opened = millis(trade.opened_at());
    let now = trade.current_rate.unwrap_or(trade.open_rate);
    let change = if trade.open_rate > 0.0 {
        (now - trade.open_rate) / trade.open_rate
    } else {
        0.0
    };
    let (for_exit, for_add, for_cancel) = (trade.clone(), trade.clone(), trade.clone());
    let has_actions = on_exit.is_some() || on_add.is_some();

    rsx! {
        div {
            class: if expanded { "row row--open tint-{format::tint_index(&symbol, 8)}" } else { "row" },
            div {
                class: "row__head",
                role: "button",
                "aria-expanded": "{expanded}",
                onclick: move |_| on_toggle.call(()),
                Monogram { symbol: symbol.clone() }
                div { class: "row__main",
                    div { class: "row__title",
                        span { class: "row__symbol", "{symbol}" }
                        Chip { label: side(&trade).to_string() }
                        if pending {
                            Chip { label: "Order pending".to_string(), accent: true }
                        }
                    }
                    span { class: "row__sub",
                        if let Some(ms) = opened { "Opened {format::datetime(ms)}" }
                        if let Some(n) = entries { " · {n} entries" }
                    }
                }
                PlFigures { abs: trade.profit_abs, ratio: trade.profit_ratio }
            }

            if expanded {
                div { class: "row__detail",
                    div { class: "prices",
                        div { class: "prices__cell",
                            span { class: "prices__label", "Entry" }
                            span { class: "prices__value", "{format::price(trade.open_rate)}" }
                        }
                        span { class: "prices__arrow tone-{tone}", Icon { icon: Ic::ArrowRight, size: 18, stroke: 2.0 } }
                        div { class: "prices__cell prices__cell--grow",
                            span { class: "prices__label", "Now" }
                            span { class: "prices__value",
                                "{format::price(now)} "
                                span { class: "prices__change tone-{tone}",
                                    "{format::signed(change * 100.0, 1)}%"
                                }
                            }
                        }
                        div { class: "prices__cell prices__cell--end",
                            span { class: "prices__label", "Stake" }
                            span { class: "prices__value", "{format::number(trade.stake_amount, 2)}" }
                        }
                    }
                    if has_actions {
                        div { class: "row__actions",
                            if let (true, Some(cancel)) = (pending, on_cancel_order) {
                                button {
                                    class: "btn btn--outline",
                                    disabled: cancelling,
                                    onclick: move |_| cancel.call(for_cancel.clone()),
                                    if cancelling { span { class: "spinner" } } else { "Cancel order" }
                                }
                            } else if let Some(add) = on_add {
                                button {
                                    class: "btn btn--outline",
                                    onclick: move |_| add.call(for_add.clone()),
                                    "Add to position"
                                }
                            }
                            if let Some(exit) = on_exit {
                                button {
                                    class: "btn",
                                    onclick: move |_| exit.call(for_exit.clone()),
                                    "Close trade"
                                }
                            }
                        }
                    } else {
                        p { class: "row__note", "Actions are unavailable while the bot is offline." }
                    }
                }
            }
        }
    }
}

/// One closed trade: `entry → exit · held 3d`. Tapping it expands the full
/// record: why it opened and closed, size, leverage, fees and timing.
#[component]
pub fn ClosedTradeRow(trade: Trade, expanded: bool, on_toggle: EventHandler<()>, currency: String) -> Element {
    let symbol = symbol_of(&trade);
    let exit = trade.close_rate.unwrap_or(trade.open_rate);
    let (opened, closed) = (millis(trade.opened_at()), millis(trade.closed_at()));
    let held = opened.zip(closed).map(|(a, b)| format::duration((b - a) / 1000));
    let tone = Tone::of(trade.profit_abs).class();
    let facts = if expanded { closed_facts(&trade, &currency, opened, closed, held.clone()) } else { Vec::new() };

    rsx! {
        div {
            class: if expanded { "row row--open tint-{format::tint_index(&symbol, 8)}" } else { "row" },
            div {
                class: "row__head",
                role: "button",
                "aria-expanded": "{expanded}",
                onclick: move |_| on_toggle.call(()),
                Monogram { symbol: symbol.clone() }
                div { class: "row__main",
                    div { class: "row__title",
                        span { class: "row__symbol", "{symbol}" }
                        Chip { label: side(&trade).to_string() }
                    }
                    span { class: "row__sub row__sub--small",
                        "{format::price(trade.open_rate)} → {format::price(exit)}"
                        if let Some(h) = &held { " · {h}" }
                    }
                }
                PlFigures { abs: trade.profit_abs, ratio: trade.profit_ratio }
            }

            if expanded {
                div { class: "row__detail",
                    div { class: "prices",
                        div { class: "prices__cell",
                            span { class: "prices__label", "Entry" }
                            span { class: "prices__value", "{format::price(trade.open_rate)}" }
                        }
                        span { class: "prices__arrow tone-{tone}", Icon { icon: Ic::ArrowRight, size: 18, stroke: 2.0 } }
                        div { class: "prices__cell prices__cell--grow",
                            span { class: "prices__label", "Exit" }
                            span { class: "prices__value", "{format::price(exit)}" }
                        }
                        div { class: "prices__cell prices__cell--end",
                            span { class: "prices__label", "Stake" }
                            span { class: "prices__value", "{format::number(trade.stake_amount, 2)}" }
                        }
                    }
                    if trade.enter_tag.is_some() || trade.exit_reason.is_some() {
                        div { class: "tags",
                            if let Some(tag) = trade.enter_tag.as_deref().filter(|t| !t.is_empty()) {
                                div { class: "tags__item",
                                    span { class: "tags__label", "Entry tag" }
                                    span { class: "tags__value", "{tag}" }
                                }
                            }
                            if let Some(reason) = trade.exit_reason.as_deref().filter(|t| !t.is_empty()) {
                                div { class: "tags__item",
                                    span { class: "tags__label", "Exit reason" }
                                    span { class: "tags__value", "{reason}" }
                                }
                            }
                        }
                    }
                    dl { class: "facts",
                        for (label, value) in facts {
                            div { key: "{label}", class: "facts__item",
                                dt { class: "facts__label", "{label}" }
                                dd { class: "facts__value", "{value}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The detail grid of a closed trade. Rows the bot did not report are left
/// out rather than shown as dashes.
fn closed_facts(
    trade: &Trade,
    currency: &str,
    opened: Option<i64>,
    closed: Option<i64>,
    held: Option<String>,
) -> Vec<(&'static str, String)> {
    let mut rows: Vec<(&'static str, String)> = Vec::new();
    if let Some(ms) = opened {
        rows.push(("Opened", format::datetime(ms)));
    }
    if let Some(ms) = closed {
        rows.push(("Closed", format::datetime(ms)));
    }
    if let Some(h) = held {
        rows.push(("Duration", h));
    }
    if let Some(lev) = trade.leverage.filter(|l| *l > 0.0) {
        rows.push(("Leverage", format!("{}×", format::number(lev, if lev.fract() == 0.0 { 0 } else { 1 }))));
    }
    // After a partial exit the stake shrinks; the peak is what was at risk.
    if let Some(max) = trade.max_stake_amount.filter(|m| *m > trade.stake_amount + 0.005) {
        rows.push(("Max stake", format::money(max, currency)));
    }
    if trade.amount > 0.0 {
        rows.push(("Amount", format::number(trade.amount, if trade.amount >= 100.0 { 2 } else { 5 })));
    }
    if let Some(n) = trade.nr_of_successful_entries.filter(|n| *n > 1) {
        rows.push(("Entries", n.to_string()));
    }
    if let Some(n) = trade.nr_of_successful_exits.filter(|n| *n > 1) {
        rows.push(("Exits", n.to_string()));
    }
    if let (Some(lo), Some(hi)) = (trade.min_rate, trade.max_rate) {
        rows.push(("Price range", format!("{} – {}", format::price(lo), format::price(hi))));
    }
    let fees = trade.fee_open_cost.unwrap_or(0.0) + trade.fee_close_cost.unwrap_or(0.0);
    if fees > 0.0 {
        rows.push(("Fees", format::money(fees, currency)));
    }
    if let Some(f) = trade.funding_fees.filter(|f| f.abs() >= 0.000_05) {
        rows.push(("Funding", format::signed_money(f, currency)));
    }
    rows.push(("Trade ID", format!("#{}", trade.trade_id)));
    rows
}

/// Epoch millis a closed trade closed at, for grouping by day.
pub fn closed_millis(trade: &Trade) -> Option<i64> {
    millis(trade.closed_at())
}

/// Epoch millis a trade opened at, for sorting.
pub fn opened_millis(trade: &Trade) -> Option<i64> {
    millis(trade.opened_at())
}
