//! Stats (was Dashboard): cumulative profit, performance, and the bot's
//! configuration.

use dioxus::prelude::*;

use ft_types::api::{Dashboard as DashboardData, SeriesUnit};
use ft_types::freqtrade::BotConfig;

use crate::api;
use crate::components::{ErrorView, Hero, HeroFigure, Ic, Icon, Loading, OfflineBanner, ProfitChart, Skeleton};
use crate::format::{self, Tone};
use crate::screens::loader::{synced_label, use_pull_refresh};
use crate::state::App;

#[component]
pub fn Dashboard() -> Element {
    let app = App::get();
    let active = app.active;
    let revision = app.revision;
    let mut force = use_signal(|| false);

    let mut data = use_resource(move || {
        let id = active.read().clone();
        // A server push bumps this, which re-runs the resource. Reading it
        // here rather than reacting separately means live updates and manual
        // loads share one code path.
        let _ = revision.read();

        let forced = *force.peek();
        async move {
            let id = id?;
            let result = api::dashboard(&id, forced).await;
            if forced {
                let mut force = force;
                force.set(false);
            }
            Some(result)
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
                None | Some(None) => rsx! { Loading { kind: Skeleton::Stats } },
                Some(Some(Err(e))) => rsx! {
                    ErrorView {
                        kind: e.kind,
                        message: e.message.clone(),
                        on_retry: move |_| refresh(),
                    }
                },
                Some(Some(Ok(envelope))) => {
                    let d: &DashboardData = &envelope.data;
                    let p = &d.profit;
                    let currency = d.stake_currency.clone();
                    let overall = p.profit_closed_coin;
                    let tone = Tone::of(overall).class();

                    // The range the chart covers, or failing that, the range
                    // of trading the summary knows about.
                    let range = match (d.series.points.first(), d.series.points.last()) {
                        (Some(a), Some(b)) if d.series.points.len() > 1 => Some((a.time, b.time)),
                        _ => p.first_trade_timestamp.zip(p.latest_trade_timestamp),
                    };

                    let decided = p.winning_trades + p.losing_trades;
                    let win_ratio = (decided > 0).then(|| p.winning_trades as f64 / decided as f64);
                    let avg = p.profit_closed_percent_mean / 100.0;
                    let pf = p.profit_factor;

                    // Unrealised P/L is what "all" profit has on top of closed
                    // profit. Both come from the same /profit snapshot, so the
                    // difference is consistent with the realised figure above.
                    // Converted to the series' unit, then added to its end.
                    let open_count = p.trade_count - p.closed_trade_count;
                    let unrealised = p.profit_all_coin - p.profit_closed_coin;
                    let live_point = d.series.points.last().filter(|_| open_count > 0).map(|end| {
                        let delta = match d.series.unit {
                            SeriesUnit::Percent if p.starting_capital > 0.0 => unrealised / p.starting_capital * 100.0,
                            _ => unrealised,
                        };
                        end.cumulative + delta
                    });

                    rsx! {
                        if envelope.stale {
                            OfflineBanner { last_synced: synced_label(envelope.last_synced) }
                        }

                        Hero { right: 20.0, top: 0.0, class: "hero--chart",
                            div { class: "hero__row",
                                div { class: "hero__block",
                                    span { class: "hero__label", "Realised profit" }
                                    HeroFigure {
                                        value: format::signed(overall, 2),
                                        unit: currency.clone(),
                                        tone: "on-{tone}",
                                        small: true,
                                    }
                                }
                                if let Some((from, to)) = range {
                                    span { class: "hero__chip", "{format::date_range(from, to)}" }
                                }
                            }
                            ProfitChart { series: d.series.clone(), live: live_point }
                        }

                        div { class: "tiles",
                            div { class: "tile",
                                div { class: "tile__split",
                                    div { class: "tile__stack",
                                        span { class: "tile__label", "Win rate" }
                                        span { class: "tile__value",
                                            match win_ratio {
                                                Some(r) => format!("{:.0}%", r * 100.0),
                                                None => "—".to_owned(),
                                            }
                                        }
                                    }
                                    if let Some(r) = win_ratio {
                                        svg { class: "donut", width: "44", height: "44", view_box: "0 0 44 44", "aria-hidden": "true",
                                            circle { class: "donut__track", cx: "22", cy: "22", r: "16" }
                                            circle {
                                                class: "donut__value",
                                                cx: "22", cy: "22", r: "16",
                                                stroke_dasharray: "{r * 100.53:.1} 100.53",
                                                transform: "rotate(-90 22 22)",
                                            }
                                        }
                                    }
                                }
                                span { class: "tile__note", "{p.winning_trades} won · {p.losing_trades} lost" }
                            }

                            div { class: "tile",
                                span { class: "tile__label", "Profit factor" }
                                span { class: if pf > 0.0 && pf < 1.0 { "tile__value tone-loss" } else { "tile__value" },
                                    if pf > 0.0 { "{pf:.2}" } else { "—" }
                                }
                                if pf > 0.0 {
                                    div {
                                        class: "gauge",
                                        role: "img",
                                        "aria-label": if pf < 1.0 { "{pf:.2}, below break-even 1.0" } else { "{pf:.2}, above break-even 1.0" },
                                        span { class: "gauge__fill", style: "width:{(pf / 2.0).min(1.0) * 100.0:.1}%" }
                                        span { class: "gauge__mark" }
                                    }
                                    span { class: "tile__note", "break-even at 1.0" }
                                }
                            }

                            div { class: "tile",
                                span { class: "tile__label", "Avg profit / trade" }
                                span { class: "tile__value tone-{Tone::of(avg).class()}", "{format::percent(avg)}" }
                            }
                            div { class: "tile",
                                span { class: "tile__label", "Avg holding time" }
                                span { class: "tile__value",
                                    {p.avg_duration.as_deref().map(format::freqtrade_duration).unwrap_or_else(|| "—".into())}
                                }
                            }
                            div { class: "tile",
                                span { class: "tile__label", "Volume" }
                                span { class: "tile__value", "{format::number(p.trading_volume, 2)}" }
                            }
                            div { class: "tile",
                                span { class: "tile__label", "Max drawdown" }
                                // Freqtrade reports the magnitude, and a
                                // drawdown is a loss by definition, so a "+"
                                // in front of it reads as a gain.
                                span { class: "tile__value", "{format::magnitude_percent(p.max_drawdown)}" }
                            }
                            div { class: "tile tile--wide",
                                div { class: "tile__row",
                                    span { class: "trophy", Icon { icon: Ic::Trophy, size: 20, stroke: 1.9 } }
                                    div { class: "tile__stack tile__stack--tight",
                                        span { class: "tile__label", "Best pair" }
                                        span { class: "tile__value tile__value--pair",
                                            {p.best_pair.as_deref().map(|b| b.split(':').next().unwrap_or(b).to_owned()).unwrap_or_else(|| "—".into())}
                                        }
                                    }
                                    if p.best_pair.is_some() && p.best_pair_profit_ratio != 0.0 {
                                        span { class: "pill pill--{Tone::of(p.best_pair_profit_ratio).class()}",
                                            "{format::percent(p.best_pair_profit_ratio)}"
                                        }
                                    }
                                }
                            }
                        }

                        section { class: "section",
                            div { class: "section__head",
                                h2 { class: "section__title section__title--small", "Configuration" }
                            }
                            ConfigList { config: d.config.clone(), currency: currency.clone() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ConfigList(config: BotConfig, currency: String) -> Element {
    let stake = if config.stake_amount.is_unlimited() {
        "Unlimited".to_owned()
    } else {
        format::money(config.stake_amount.as_f64().unwrap_or_default(), &currency)
    };

    // Freqtrade uses -1.0 as the "no stoploss" sentinel; rendering it as
    // -100% would be actively misleading.
    let stoploss = if config.stoploss_disabled() {
        "Disabled".to_owned()
    } else {
        format::percent(config.stoploss)
    };

    let rows: Vec<(&str, String)> = vec![
        ("Strategy", config.strategy.clone().unwrap_or_else(|| "—".into())),
        ("Exchange", config.exchange.clone()),
        ("Trading mode", config.trading_mode.clone()),
        ("Timeframe", config.timeframe.clone().unwrap_or_else(|| "—".into())),
        ("Stake amount", stake),
        ("Max open trades", config.max_open_trades_display()),
        ("Stoploss", stoploss),
        ("Stoploss on exchange", yes_no(config.stoploss_on_exchange)),
        ("Shorting", yes_no(config.short_allowed)),
        ("Version", config.version.clone()),
    ];

    rsx! {
        div { class: "card card--list",
            for (label, value) in rows {
                div { key: "{label}", class: "kv",
                    span { class: "kv__label", "{label}" }
                    span { class: "kv__value", "{value}" }
                }
            }
        }
    }
}

fn yes_no(value: bool) -> String {
    if value { "Yes" } else { "No" }.to_owned()
}
