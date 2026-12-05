//! Closed Trades: realised results, grouped by the day they closed.

use dioxus::prelude::*;

use ft_types::api::ClosedTrades as ClosedData;
use ft_types::freqtrade::Trade;

use crate::api;
use crate::components::{
    closed_millis, ClosedTradeRow, EmptyState, ErrorView, Hero, HeroFigure, Ic, Loading,
    OfflineBanner,
};
use crate::format::{self, Tone};
use crate::screens::loader::{synced_label, use_pull_refresh};
use crate::state::App;

#[component]
pub fn ClosedTrades() -> Element {
    let app = App::get();
    let active = app.active;
    let revision = app.revision;
    let mut force = use_signal(|| false);
    // One trade open at a time, as on the Open screen.
    let mut expanded = use_signal(|| None::<i64>);

    let mut data = use_resource(move || {
        let id = active.read().clone();
        // A server push bumps this, which re-runs the resource. Reading it
        // here rather than reacting separately means live updates and manual
        // loads share one code path.
        let _ = revision.read();

        let forced = *force.peek();
        async move {
            let id = id?;
            let result = api::closed(&id, forced).await;
            if forced {
                let mut force = force;
                force.set(false);
            }
            Some(result)
        }
    });

    // Won and lost over the bot's whole history. The list above is one page,
    // so counting it would understate both once there are more trades than
    // fit; the profit summary has the real totals.
    let summary = use_resource(move || {
        let id = active.read().clone();
        let _ = revision.read();
        async move {
            let d = api::dashboard(&id?, false).await.ok()?;
            Some((d.data.profit.winning_trades, d.data.profit.losing_trades))
        }
    });

    let mut refresh = move || {
        force.set(true);
        data.restart();
    };
    use_pull_refresh(refresh);

    rsx! {
        div { class: "screen",
            match &*data.read_unchecked() {
                None | Some(None) => rsx! { Loading {} },
                Some(Some(Err(e))) => rsx! {
                    ErrorView {
                        kind: e.kind,
                        message: e.message.clone(),
                        on_retry: move |_| refresh(),
                    }
                },
                Some(Some(Ok(envelope))) => {
                    let c: &ClosedData = &envelope.data;
                    let currency = c.stake_currency.clone();
                    let profit_tone = Tone::of(c.closed_profit).class();
                    let mut trades = c.trades.clone();
                    trades.sort_by_key(|t| std::cmp::Reverse(closed_millis(t)));
                    let shown = trades.len();
                    let total = c.total as usize;

                    let (won, lost) = summary
                        .read_unchecked()
                        .flatten()
                        .unwrap_or_else(|| {
                            let won = trades.iter().filter(|t| t.profit_abs > 0.0).count() as i64;
                            (won, trades.iter().filter(|t| t.profit_abs < 0.0).count() as i64)
                        });
                    let decided = won + lost;
                    let win_rate = (decided > 0).then(|| won as f64 / decided as f64 * 100.0);
                    let groups = group_by_day(trades);

                    rsx! {
                        if envelope.stale {
                            OfflineBanner { last_synced: synced_label(envelope.last_synced) }
                        }

                        Hero { right: 30.0, top: 10.0,
                            div { class: "hero__row",
                                div { class: "hero__block",
                                    span { class: "hero__label", "Realised profit" }
                                    HeroFigure {
                                        value: format::signed(c.closed_profit, 2),
                                        unit: currency.clone(),
                                        tone: "on-{profit_tone}",
                                    }
                                }
                                if let Some(rate) = win_rate {
                                    div { class: "hero__aside",
                                        span { class: "hero__aside-value", "{rate:.0}%" }
                                        span { class: "hero__aside-label", "win rate" }
                                    }
                                }
                            }
                            if decided > 0 {
                                div { class: "hero__block hero__block--split",
                                    div {
                                        class: "split",
                                        role: "img",
                                        "aria-label": "{won} wins, {lost} losses",
                                        if won > 0 {
                                            span { class: "split__part split__part--won", style: "flex:{won}" }
                                        }
                                        if lost > 0 {
                                            span { class: "split__part split__part--lost", style: "flex:{lost}" }
                                        }
                                    }
                                    div { class: "split__legend split__legend--bold",
                                        span { class: "on-profit", "{won} won" }
                                        span { "{total} trades" }
                                        span { class: "on-loss", "{lost} lost" }
                                    }
                                }
                            }
                        }

                        if groups.is_empty() {
                            div { class: "card",
                                EmptyState {
                                    icon: Ic::Inbox,
                                    title: "No closed trades yet".to_string(),
                                    text: "Results will appear here once the bot closes a position.".to_string(),
                                }
                            }
                        } else {
                            for (heading, day_total, day_trades) in groups {
                                section { key: "{heading}", class: "day",
                                    div { class: "day__head",
                                        h2 { class: "day__title", "{heading}" }
                                        span { class: "day__total tone-{Tone::of(day_total).class()}",
                                            "{format::signed(day_total, 2)}"
                                        }
                                    }
                                    div { class: "card card--list",
                                        for trade in day_trades {
                                            ClosedTradeRow {
                                                key: "{trade.trade_id}",
                                                expanded: *expanded.read() == Some(trade.trade_id),
                                                on_toggle: {
                                                    let id = trade.trade_id;
                                                    move |_| {
                                                        let next = if *expanded.peek() == Some(id) { None } else { Some(id) };
                                                        expanded.set(next);
                                                    }
                                                },
                                                currency: currency.clone(),
                                                trade,
                                            }
                                        }
                                    }
                                }
                            }
                            if shown < total {
                                p { class: "footnote", "Showing the latest {shown} of {total} closed trades." }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Consecutive trades closed on the same day, with that day's total P/L.
/// Expects the trades newest first.
fn group_by_day(trades: Vec<Trade>) -> Vec<(String, f64, Vec<Trade>)> {
    let mut groups: Vec<(String, f64, Vec<Trade>)> = Vec::new();
    for trade in trades {
        let heading = closed_millis(&trade)
            .map(format::day_heading)
            .unwrap_or_else(|| "Unknown date".to_owned());
        match groups.last_mut() {
            Some((h, total, list)) if *h == heading => {
                *total += trade.profit_abs;
                list.push(trade);
            }
            _ => groups.push((heading, trade.profit_abs, vec![trade])),
        }
    }
    groups
}
