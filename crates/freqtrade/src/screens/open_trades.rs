//! Open Trades: portfolio summary, live positions, and manual trade
//! management — full or partial exit, and adding to a position (DCA).

use dioxus::prelude::*;

use ft_types::api::Overview;
use ft_types::freqtrade::Trade;

use crate::api;
use crate::components::{
    opened_millis, EmptyState, ErrorView, Hero, HeroFigure, Ic, Icon, Loading, OfflineBanner,
    OpenTradeRow,
};
use crate::format::{self, Tone};
use crate::screens::loader::{synced_label, use_pull_refresh};
use crate::state::App;

/// How the open trades are ordered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    TopProfit,
    Newest,
    Pair,
}

impl Sort {
    const ALL: [Sort; 3] = [Sort::TopProfit, Sort::Newest, Sort::Pair];

    fn label(self) -> &'static str {
        match self {
            Self::TopProfit => "Top profit",
            Self::Newest => "Newest",
            Self::Pair => "Pair",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::TopProfit => "profit",
            Self::Newest => "newest",
            Self::Pair => "pair",
        }
    }

    fn apply(self, trades: &mut [Trade]) {
        match self {
            Self::TopProfit => trades.sort_by(|a, b| b.profit_ratio.total_cmp(&a.profit_ratio)),
            Self::Newest => trades.sort_by_key(|t| std::cmp::Reverse(opened_millis(t))),
            Self::Pair => trades.sort_by(|a, b| a.pair.cmp(&b.pair)),
        }
    }
}

#[component]
pub fn OpenTrades() -> Element {
    let app = App::get();
    let active = app.active;
    let revision = app.revision;
    // Read with `peek` in the resource, so it is not a dependency: a refresh
    // is triggered by restarting the resource, not by this flag changing,
    // which would otherwise fetch twice.
    let mut force = use_signal(|| false);

    let mut data = use_resource(move || {
        // Signals read here, in the closure body, are the dependencies.
        // Reading them inside the async block instead makes the resource
        // restart on its own completion.
        let id = active.read().clone();
        // A server push bumps this, which re-runs the resource. Reading it
        // here rather than reacting separately means live updates and manual
        // loads share one code path.
        let _ = revision.read();

        let forced = *force.peek();
        async move {
            let id = id?;
            let result = api::overview(&id, forced).await;
            if forced {
                let mut force = force;
                force.set(false);
            }
            Some(result)
        }
    });
    // `Resource` is `Copy`, so refreshing is just a closure over it.

    let mut refresh = move || {
        force.set(true);
        data.restart();
    };
    use_pull_refresh(refresh);

    let mut sort = use_signal(|| Sort::TopProfit);
    // One row open at a time, by trade id.
    let mut expanded = use_signal(|| None::<i64>);
    let mut exiting = use_signal(|| None::<Trade>);
    let mut adding = use_signal(|| None::<Trade>);
    // Cancelling a pending order needs no confirmation: it only withdraws an
    // order that has not filled. The id marks which row shows a spinner.
    let mut cancelling = use_signal(|| None::<i64>);
    let mut action_error = use_signal(|| None::<String>);
    let cancel_order = move |t: Trade| {
        let Some(bot) = active.peek().clone() else { return };
        cancelling.set(Some(t.trade_id));
        action_error.set(None);
        spawn(async move {
            if let Err(e) = api::cancel_open_order(&bot, t.trade_id).await {
                action_error.set(Some(format!("Could not cancel the {} order: {}", t.pair, e.message)));
            }
            cancelling.set(None);
            refresh();
        });
    };
    let stake_currency = move || {
        data.read_unchecked()
            .as_ref()
            .and_then(|o| o.as_ref())
            .and_then(|r| r.as_ref().ok())
            .map(|e| e.data.stake_currency.clone())
            .unwrap_or_default()
    };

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
                    let o: &Overview = &envelope.data;
                    let stale = envelope.stale;
                    let currency = o.stake_currency.clone();
                    let pl_tone = Tone::of(o.open_pl);
                    let mut trades = o.open_trades.clone();
                    sort().apply(&mut trades);
                    let count = trades.len();
                    // Free and staked, as shares of the bar. Both zero would
                    // collapse the bar, so an empty account shows it all free.
                    let (free, used) = (o.free.max(0.0), o.used.max(0.0));
                    let free_flex = if free + used > 0.0 { free } else { 1.0 };

                    rsx! {
                        if stale {
                            OfflineBanner { last_synced: synced_label(envelope.last_synced) }
                        }

                        Hero {
                            div { class: "hero__block",
                                span { class: "hero__label", "Portfolio value" }
                                HeroFigure { value: format::number(o.portfolio_value, 2), unit: currency.clone() }
                                span { class: "hero__pill hero__pill--{pl_tone.class()}",
                                    if o.open_pl < 0.0 {
                                        Icon { icon: Ic::ArrowDownRight, size: 12, stroke: 3.0 }
                                    } else {
                                        Icon { icon: Ic::ArrowUpRight, size: 12, stroke: 3.0 }
                                    }
                                    "{format::signed_money(o.open_pl, &currency)} unrealised"
                                }
                            }
                            div { class: "hero__block hero__block--split",
                                div {
                                    class: "split",
                                    role: "img",
                                    "aria-label": "{format::number(o.free, 2)} free, {format::number(o.used, 2)} in trades",
                                    span { class: "split__part split__part--free", style: "flex:{free_flex}" }
                                    if used > 0.0 {
                                        span { class: "split__part split__part--used", style: "flex:{used}" }
                                    }
                                }
                                div { class: "split__legend",
                                    span { class: "split__key",
                                        span { class: "split__swatch split__swatch--free" }
                                        "Free "
                                        b { "{format::number(o.free, 2)}" }
                                    }
                                    span { class: "split__key",
                                        span { class: "split__swatch split__swatch--used" }
                                        "In trades "
                                        b { "{format::number(o.used, 2)}" }
                                    }
                                }
                            }
                        }

                        section { class: "section",
                            div { class: "section__head",
                                h1 { class: "section__title",
                                    "Open trades"
                                    span { class: "count", "{count}" }
                                }
                                if count > 1 {
                                    label { class: "sort",
                                        span { class: "sr-only", "Sort by" }
                                        select {
                                            class: "sort__select",
                                            value: sort().key(),
                                            onchange: move |e| {
                                                let v = e.value();
                                                if let Some(s) = Sort::ALL.into_iter().find(|s| s.key() == v) {
                                                    sort.set(s);
                                                }
                                            },
                                            for s in Sort::ALL {
                                                option { key: "{s.key()}", value: s.key(), selected: sort() == s, "{s.label()}" }
                                            }
                                        }
                                        Icon { icon: Ic::ChevronDown, size: 14, stroke: 2.0 }
                                    }
                                }
                            }

                            if let Some(message) = action_error.read().clone() {
                                div { class: "error", "{message}" }
                            }

                            if trades.is_empty() {
                                div { class: "card",
                                    EmptyState {
                                        icon: Ic::Pause,
                                        title: "No open trades".to_string(),
                                        text: "The bot has nothing on the exchange right now.".to_string(),
                                    }
                                }
                            } else {
                                div { class: "card card--list",
                                    for trade in trades {
                                        OpenTradeRow {
                                            key: "{trade.trade_id}",
                                            trade: trade.clone(),
                                            expanded: *expanded.read() == Some(trade.trade_id),
                                            on_toggle: {
                                                let id = trade.trade_id;
                                                move |_| {
                                                    let next = if *expanded.peek() == Some(id) { None } else { Some(id) };
                                                    expanded.set(next);
                                                }
                                            },
                                            // Acting on a trade needs a reachable
                                            // bot; offering the buttons while
                                            // offline would only produce a failure.
                                            on_exit: (!stale).then_some(EventHandler::new(move |t: Trade| {
                                                exiting.set(Some(t));
                                            })),
                                            on_add: (!stale).then_some(EventHandler::new(move |t: Trade| {
                                                adding.set(Some(t));
                                            })),
                                            on_cancel_order: (!stale).then_some(EventHandler::new(cancel_order)),
                                            cancelling: *cancelling.read() == Some(trade.trade_id),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(trade) = exiting.read().clone() {
            ExitDialog {
                trade,
                currency: stake_currency(),
                on_cancel: move |_| exiting.set(None),
                on_done: move |_| {
                    exiting.set(None);
                    refresh();
                },
            }
        }

        if let Some(trade) = adding.read().clone() {
            AddDialog {
                trade,
                currency: stake_currency(),
                on_cancel: move |_| adding.set(None),
                on_done: move |_| {
                    adding.set(None);
                    refresh();
                },
            }
        }
    }
}

/// Share of the position a partial exit can sell, in percent. 100 is a full
/// exit.
const EXIT_SIZES: [u32; 4] = [25, 50, 75, 100];

/// Force-exit confirmation, for the whole trade or part of it.
///
/// Shows the P/L that would be realised, and what the chosen order type means
/// for when it fills.
#[component]
fn ExitDialog(
    trade: Trade,
    currency: String,
    on_cancel: EventHandler<()>,
    on_done: EventHandler<()>,
) -> Element {
    let app = App::get();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut size = use_signal(|| 100u32);
    // Market by default. A limit exit goes in at the bot's exit price and,
    // once the price moves away, sits as Order pending until the strategy's
    // unfilled timeout -- which reads as the close not working.
    let mut market = use_signal(|| true);

    let tone = Tone::of(trade.profit_ratio);
    let trade_id = trade.trade_id;
    let pair = trade.pair.clone();
    let base = trade.base_currency.clone().unwrap_or_default();
    let rate = trade.current_rate.unwrap_or(trade.open_rate);
    let total_amount = trade.amount;
    let profit_ratio = trade.profit_ratio;

    let share = size() as f64 / 100.0;
    let full = size() == 100;
    let sell_amount = total_amount * share;
    // P/L is linear in the amount sold at the same rate, so a share of the
    // trade realises the same share of its P/L (fees aside).
    let profit_abs = trade.profit_abs * share;
    let stake_out = trade.stake_amount * share;

    let confirm = move |_| {
        busy.set(true);
        error.set(None);
        let bot = app.active.peek().clone();
        // `None` lets Freqtrade sell exactly what it holds, rather than an
        // amount recomputed here that could fall a rounding step short.
        let amount = (!full).then_some(sell_amount);
        let market = market();
        spawn(async move {
            let Some(bot) = bot else { return };
            match api::force_exit(&bot, trade_id, amount, market).await {
                Ok(_) => on_done.call(()),
                Err(e) => {
                    error.set(Some(e.message));
                    busy.set(false);
                }
            }
        });
    };

    rsx! {
        div { class: "modal__scrim", onclick: move |_| if !busy() { on_cancel.call(()) },
            div { class: "modal", onclick: move |e| e.stop_propagation(),
                h2 { class: "modal__title", "Close {format::base_symbol(&pair)} trade?" }

                div { class: "choices",
                    for pct in EXIT_SIZES {
                        button {
                            class: if size() == pct { "choice choice--on" } else { "choice" },
                            disabled: busy(),
                            onclick: move |_| size.set(pct),
                            "{pct}%"
                        }
                    }
                }

                div { class: "choices",
                    button {
                        class: if market() { "choice choice--on" } else { "choice" },
                        disabled: busy(),
                        onclick: move |_| market.set(true),
                        "Market"
                    }
                    button {
                        class: if market() { "choice" } else { "choice choice--on" },
                        disabled: busy(),
                        onclick: move |_| market.set(false),
                        "Limit"
                    }
                }

                div { class: "exit-preview",
                    div { class: "exit-preview__row",
                        span { class: "muted", "Current price" }
                        span { "{format::price(rate)}" }
                    }
                    div { class: "exit-preview__row",
                        span { class: "muted", "Amount" }
                        span { "{format::price(sell_amount)} {base}" }
                    }
                    div { class: "exit-preview__row",
                        span { class: "muted", "Stake released" }
                        span { "{format::money(stake_out, &currency)}" }
                    }
                    div { class: "exit-preview__row",
                        span { class: "muted", "Profit / loss" }
                        span { class: "tone-{tone.class()}",
                            "{format::percent(profit_ratio)} · {format::signed_money(profit_abs, &currency)}"
                        }
                    }
                }

                div { class: "modal__body",
                    if market() {
                        "A market order closes right away at the current price; "
                        "the final price can differ slightly from the one shown."
                    } else {
                        "A limit order goes in at the bot's exit price and waits until the "
                        "price reaches it; the trade shows Order pending until then."
                    }
                    if !full {
                        " The rest of the trade stays open."
                    }
                }

                if let Some(message) = error.read().clone() {
                    div { class: "error", "{message}" }
                }

                div { class: "modal__actions",
                    button {
                        class: "btn btn--outline btn--row",
                        disabled: busy(),
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn btn--row",
                        disabled: busy(),
                        onclick: confirm,
                        if busy() {
                            span { class: "spinner" } "Placing…"
                        } else if full && market() {
                            "Close at market"
                        } else if full {
                            "Place limit order"
                        } else {
                            "Close {size}%"
                        }
                    }
                }
            }
        }
    }
}

/// DCA presets, as multiples of the trade's current stake: 2× adds twice what
/// is in the trade now. Paired with their labels so ½ reads as a fraction.
const ADD_MULTIPLES: [(f64, &str); 4] = [(0.5, "½×"), (1.0, "1×"), (2.0, "2×"), (3.0, "3×")];

/// Manual DCA: adds stake to an open trade with a limit entry.
///
/// Freqtrade refuses this unless the bot has both `force_entry_enable` and
/// `position_adjustment_enable`, so the dialog reads the config and explains
/// what is missing rather than letting the order fail with a terse error.
#[component]
fn AddDialog(
    trade: Trade,
    currency: String,
    on_cancel: EventHandler<()>,
    on_done: EventHandler<()>,
) -> Element {
    let app = App::get();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let current_stake = trade.stake_amount;
    let mut stake = use_signal(move || format!("{:.2}", current_stake));
    // Market by default: a limit DCA on a short is priced at the ask and can
    // sit unfilled for as long as the price stays below it.
    let mut market = use_signal(|| true);

    let config = use_resource(move || {
        let id = app.active.peek().clone();
        async move { api::config(&id?, false).await.ok() }
    });
    // `None` while loading; don't block the form on it, Freqtrade has the
    // final say anyway.
    let missing: Vec<&str> = match &*config.read_unchecked() {
        Some(Some(envelope)) => {
            let c = &envelope.data;
            let mut missing = Vec::new();
            if !c.force_entry_enable {
                missing.push("force_entry_enable");
            }
            if !c.position_adjustment_enable {
                missing.push("position_adjustment_enable");
            }
            missing
        }
        _ => Vec::new(),
    };
    let allowed = missing.is_empty();

    let pair = trade.pair.clone();
    let is_short = trade.is_short;
    let open_rate = trade.open_rate;
    let rate = trade.current_rate.unwrap_or(trade.open_rate);
    let amount = trade.amount;
    let leverage = trade.leverage.unwrap_or(1.0).max(1.0);

    let parsed = stake.read().trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
    // Average entry if the order fills at the current price: weighted by
    // amount, and the added amount is stake × leverage / price.
    let new_average = parsed.map(|add| {
        let added = add * leverage / rate;
        (open_rate * amount + rate * added) / (amount + added)
    });

    let confirm = {
        let pair = pair.clone();
        move |_| {
            let Some(add) = parsed else { return };
            busy.set(true);
            error.set(None);
            let bot = app.active.peek().clone();
            let pair = pair.clone();
            let market = market();
            spawn(async move {
                let Some(bot) = bot else { return };
                match api::add_to_trade(&bot, &pair, is_short, add, market).await {
                    Ok(_) => on_done.call(()),
                    Err(e) => {
                        error.set(Some(e.message));
                        busy.set(false);
                    }
                }
            });
        }
    };

    rsx! {
        div { class: "modal__scrim", onclick: move |_| if !busy() { on_cancel.call(()) },
            div { class: "modal", onclick: move |e| e.stop_propagation(),
                h2 { class: "modal__title", "Add to {format::base_symbol(&pair)} position" }

                if !allowed {
                    div { class: "notice",
                        "This bot does not allow adding to trades. Set "
                        for (i, key) in missing.iter().enumerate() {
                            if i > 0 { " and " }
                            code { "{key}" }
                        }
                        " to true in its config and restart it."
                    }
                }

                div { class: "field",
                    label { class: "field__label", "Stake to add ({currency})" }
                    input {
                        class: "input",
                        r#type: "number",
                        inputmode: "decimal",
                        min: "0",
                        step: "any",
                        disabled: busy(),
                        value: "{stake}",
                        oninput: move |e| stake.set(e.value()),
                    }
                }

                div { class: "choices",
                    for (multiple, label) in ADD_MULTIPLES {
                        button {
                            class: if *stake.read() == format!("{:.2}", current_stake * multiple) {
                                "choice choice--on"
                            } else {
                                "choice"
                            },
                            disabled: busy(),
                            onclick: move |_| stake.set(format!("{:.2}", current_stake * multiple)),
                            "{label}"
                        }
                    }
                }

                div { class: "choices",
                    button {
                        class: if market() { "choice choice--on" } else { "choice" },
                        disabled: busy(),
                        onclick: move |_| market.set(true),
                        "Market"
                    }
                    button {
                        class: if market() { "choice" } else { "choice choice--on" },
                        disabled: busy(),
                        onclick: move |_| market.set(false),
                        "Limit"
                    }
                }

                div { class: "exit-preview",
                    div { class: "exit-preview__row",
                        span { class: "muted", "Current stake" }
                        span { "{format::money(current_stake, &currency)}" }
                    }
                    div { class: "exit-preview__row",
                        span { class: "muted", "Avg. entry" }
                        span { "{format::price(open_rate)}" }
                    }
                    div { class: "exit-preview__row",
                        span { class: "muted", "Current price" }
                        span { "{format::price(rate)}" }
                    }
                    if let Some(avg) = new_average {
                        div { class: "exit-preview__row",
                            span { class: "muted", "New avg. entry (est.)" }
                            span { "{format::price(avg)}" }
                        }
                    }
                }

                div { class: "modal__body",
                    if market() {
                        "A market order fills right away at the current price. "
                    } else {
                        "A limit order goes in at the bot's entry price and waits until the "
                        "price reaches it; the trade shows Order pending until then. "
                    }
                    "Presets add a multiple of the current stake; 2× triples the position."
                }

                if let Some(message) = error.read().clone() {
                    div { class: "error", "{message}" }
                }

                div { class: "modal__actions",
                    button {
                        class: "btn btn--outline btn--row",
                        disabled: busy(),
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn btn--row",
                        disabled: busy() || !allowed || parsed.is_none(),
                        onclick: confirm,
                        if busy() {
                            span { class: "spinner" } "Placing…"
                        } else if market() {
                            "Add at market"
                        } else {
                            "Place limit order"
                        }
                    }
                }
            }
        }
    }
}
