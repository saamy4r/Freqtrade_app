//! Chart: price history for one pair, with the bot's trades drawn on it.

use dioxus::prelude::*;

use crate::api;
use crate::components::{ErrorView, Ic, Icon, Loading, Monogram, OfflineBanner, PriceChart, Skeleton};
use crate::format::{self, Tone};
use crate::screens::loader::{synced_label, use_pull_refresh};
use crate::state::App;

/// `ETH/USDT:USDT` reads as `ETH/USDT`; the settle currency is noise here.
fn display_pair(pair: &str) -> &str {
    pair.split(':').next().unwrap_or(pair)
}

/// Freqtrade's trading mode as a trader would name the market.
fn market_name(mode: &str) -> String {
    match mode {
        "futures" => "Perpetual".to_owned(),
        "spot" => "Spot".to_owned(),
        "margin" => "Margin".to_owned(),
        "" => String::new(),
        other => {
            let mut c = other.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

#[component]
pub fn Chart() -> Element {
    let app = App::get();
    let active = app.active;
    let revision = app.revision;
    let mut selected = use_signal(|| None::<String>);
    let mut force = use_signal(|| false);

    // The picker's contents: whitelist plus any pair with an open trade.
    let pairs = use_resource(move || {
        let id = active.read().clone();
        // A server push bumps this, which re-runs the resource. Reading it
        // here rather than reacting separately means live updates and manual
        // loads share one code path.
        let _ = revision.read();

        async move {
            let id = id?;
            Some(api::pairs(&id, false).await)
        }
    });

    // Only for the market name under the pair ("Perpetual"); cached.
    let config = use_resource(move || {
        let id = active.read().clone();
        async move { api::config(&id?, false).await.ok() }
    });
    let market = config
        .read_unchecked()
        .as_ref()
        .and_then(|c| c.as_ref())
        .map(|e| market_name(&e.data.trading_mode))
        .unwrap_or_default();

    // For the picker. Reading here subscribes the component, which is what we
    // want: the list should appear as soon as it loads.
    let available: Vec<ft_types::api::ChartPair> = pairs
        .read_unchecked()
        .as_ref()
        .and_then(|p| p.as_ref())
        .and_then(|r| r.as_ref().ok())
        .map(|e| e.data.clone())
        .unwrap_or_default();

    let mut candles = use_resource(move || {
        let id = active.read().clone();
        // Both dependencies are read in the closure body. Computing the pair
        // outside and capturing the result would freeze this resource at the
        // value it had on first render -- which, before the pair list has
        // loaded, is None, leaving the chart spinning forever.
        let chosen = selected.read().clone();
        let default_pair = pairs
            .read()
            .as_ref()
            .and_then(|p| p.as_ref())
            .and_then(|r| r.as_ref().ok())
            .and_then(|e| {
                // Prefer a pair the bot is actually in: that is the one worth
                // looking at first.
                e.data
                    .iter()
                    .find(|p| p.open_profit_ratio.is_some())
                    .or_else(|| e.data.first())
                    .map(|p| p.pair.clone())
            });
        let pair = chosen.or(default_pair);
        let forced = *force.peek();
        async move {
            let (id, pair) = (id?, pair?);
            let result = api::candles(&id, &pair, forced).await;
            if forced {
                let mut force = force;
                force.set(false);
            }
            Some(result)
        }
    });

    let mut refresh = move || {
        force.set(true);
        candles.restart();
    };
    use_pull_refresh(refresh);

    let charted = candles
        .read_unchecked()
        .as_ref()
        .and_then(|c| c.as_ref())
        .and_then(|r| r.as_ref().ok())
        .map(|e| e.data.pair.clone());
    let selected_pair = selected().or(charted);
    let current = selected_pair
        .as_ref()
        .and_then(|p| available.iter().find(|c| &c.pair == p))
        .cloned();
    // Side of the open trade on this pair, if any, from the chart's overlays.
    let open_side = candles
        .read_unchecked()
        .as_ref()
        .and_then(|c| c.as_ref())
        .and_then(|r| r.as_ref().ok())
        .and_then(|e| e.data.overlays.iter().find(|o| o.is_open).map(|o| o.is_short))
        .map(|short| if short { "open short" } else { "open long" });
    let pair_label = display_pair(selected_pair.as_deref().unwrap_or("Pick a pair")).to_owned();

    // The pair picker heads the chart card in every state, so it is built
    // once and placed by whichever branch renders.
    let picker = rsx! {
        label { class: "pair-pick",
            Monogram { symbol: format::base_symbol(selected_pair.as_deref().unwrap_or_default()).to_string(), size: 32 }
            span { class: "pair-pick__text",
                span { class: "pair-pick__name", "{pair_label}" }
                if !market.is_empty() {
                    span { class: "pair-pick__sub", "{market}" }
                }
            }
            Icon { icon: Ic::ChevronDown, size: 14, stroke: 2.0 }
            // The native picker sits invisibly over the pill, so a tap opens
            // the platform's own list.
            select {
                class: "pair-pick__select",
                "aria-label": "Pair",
                value: selected_pair.clone().unwrap_or_default(),
                onchange: move |event| selected.set(Some(event.value())),
                for pair in available.iter() {
                    option {
                        key: "{pair.pair}",
                        value: "{pair.pair}",
                        selected: selected_pair.as_deref() == Some(pair.pair.as_str()),
                        // A pair the bot is currently in carries its live
                        // P/L, so the list itself says where the action is.
                        match pair.open_profit_ratio {
                            Some(ratio) => format!("{}  ({})", display_pair(&pair.pair), format::percent(ratio)),
                            None => display_pair(&pair.pair).to_owned(),
                        }
                    }
                }
            }
        }
    };
    // Right of the date range: the open trade on this pair, if there is one.
    let open = rsx! {
        if let Some(ratio) = current.and_then(|c| c.open_profit_ratio) {
            span { class: "chart-open",
                if let Some(side) = open_side {
                    "{side}"
                }
                span { class: "pill pill--{Tone::of(ratio).class()}", "{format::percent(ratio)}" }
            }
        }
    };

    rsx! {
        div { class: "screen",
            if available.is_empty() {
                div { class: "card card--chart", Loading { kind: Skeleton::Plot } }
            } else {
                match &*candles.read_unchecked() {
                    None | Some(None) => rsx! {
                        div { class: "card card--chart",
                            div { class: "chart-top", {picker.clone()} }
                            Loading { kind: Skeleton::Plot }
                        }
                    },
                    Some(Some(Err(e))) => rsx! {
                        div { class: "card card--chart",
                            div { class: "chart-top", {picker.clone()} }
                            ErrorView {
                                kind: e.kind,
                                message: e.message.clone(),
                                on_retry: move |_| refresh(),
                            }
                        }
                    },
                    // Keyed by pair, so switching pairs starts the new one at
                    // its most recent bars rather than at the old offset.
                    Some(Some(Ok(envelope))) => rsx! {
                        div { key: "{envelope.data.pair}", class: "contents",
                            if envelope.stale {
                                OfflineBanner { last_synced: synced_label(envelope.last_synced) }
                            }
                            PriceChart {
                                candles: envelope.data.candles.clone(),
                                overlays: envelope.data.overlays.clone(),
                                timeframe: envelope.data.timeframe.clone(),
                                picker: picker.clone(),
                                open: open.clone(),
                            }
                        }
                    },
                }
            }
        }
    }
}
