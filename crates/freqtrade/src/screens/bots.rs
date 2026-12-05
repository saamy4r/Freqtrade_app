//! Bot switcher (was the Bots tab): pick the active bot, add one, and in edit
//! mode reorder or remove them.

use dioxus::prelude::*;

use ft_types::api::{AddBotRequest, BotSummary, ErrorKind};

use crate::api;
use crate::app::Route;
use crate::components::{EmptyState, ErrorView, Hero, Ic, Icon, Loading};
use crate::format;
use crate::state::App;

/// What a ping and the cached config say about one bot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Liveness {
    Unknown,
    /// Reachable; `Some(true)` when it is a dry run, `None` if the mode is
    /// not known.
    Online(Option<bool>),
    Offline,
}

/// `http://72.60.210.12:8116/api/v1` → (`72.60.210.12`, `Some(8116)`).
fn host_and_port(url: &str) -> (String, Option<u16>) {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let authority = rest.split('/').next().unwrap_or(rest);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    // An IPv6 literal is bracketed, and only a colon after the bracket is a
    // port separator.
    let split = match authority.strip_prefix('[') {
        Some(v6) => v6.split_once(']').map(|(host, rest)| (host, rest.strip_prefix(':'))),
        None => Some(match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }),
    };
    match split {
        Some((host, port)) => (host.to_owned(), port.and_then(|p| p.parse().ok())),
        None => (authority.to_owned(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::host_and_port;

    #[test]
    fn hosts_and_ports_come_out_of_bot_urls() {
        assert_eq!(host_and_port("http://72.60.210.12:8116/api/v1"), ("72.60.210.12".into(), Some(8116)));
        assert_eq!(host_and_port("https://bot.example.com/api/v1"), ("bot.example.com".into(), None));
        assert_eq!(host_and_port("192.168.1.10:8080"), ("192.168.1.10".into(), Some(8080)));
        assert_eq!(host_and_port("http://[::1]:8080"), ("::1".into(), Some(8080)));
    }
}

/// Leaves the switcher: back where the user came from, or to Open Trades if
/// the switcher was the first screen.
fn leave() {
    let nav = navigator();
    if nav.can_go_back() {
        nav.go_back();
    } else {
        nav.replace(Route::OpenTrades {});
    }
}

#[component]
pub fn Bots() -> Element {
    let mut app = App::get();
    let mut adding = use_signal(|| false);
    let mut editing = use_signal(|| false);
    let mut confirm_delete = use_signal(|| None::<BotSummary>);

    // Pinged when the bot list changes. One bot being down is ordinary, so this
    // never surfaces an error -- it just colours a dot.
    //
    // The signal is read in the closure body so it registers as a dependency.
    // Capturing a clone taken outside would make this run once and never
    // refresh after a bot is added or removed. Note it must NOT be read inside
    // the async block either: that subscribes the resource to something its
    // own completion changes, and it restarts forever.
    let liveness = use_resource(move || {
        // A push re-pings every bot, so the dots follow reality.
        let _ = app.revision.read();
        let ids: Vec<String> = app.bots.read().iter().map(|b| b.id.clone()).collect();
        async move {
            let mut out = Vec::with_capacity(ids.len());
            for id in ids {
                let alive = api::ping(&id).await.map(|p| p.online).unwrap_or(false);
                let status = if alive {
                    // The mode comes from the server's cached config.
                    let dry = api::config(&id, false).await.ok().map(|e| e.data.dry_run);
                    Liveness::Online(dry)
                } else {
                    Liveness::Offline
                };
                out.push((id, status));
            }
            out
        }
    });

    // Open trades per bot, for the count badge on each avatar. The same
    // cached payload the Open screen reads, so a bot that is offline still
    // shows what it had open when last seen. A separate resource from the
    // pings, so a slow bot delays neither the dots nor the badges.
    let open_counts = use_resource(move || {
        let _ = app.revision.read();
        let ids: Vec<String> = app.bots.read().iter().map(|b| b.id.clone()).collect();
        async move {
            let mut out = Vec::with_capacity(ids.len());
            for id in ids {
                let count = api::overview(&id, false).await.ok().map(|e| e.data.open_trades.len());
                out.push((id, count));
            }
            out
        }
    });

    let status_of = |id: &str| -> Liveness {
        liveness
            .read_unchecked()
            .as_ref()
            .and_then(|list| list.iter().find(|(bot, _)| bot == id).map(|(_, s)| *s))
            .unwrap_or(Liveness::Unknown)
    };

    let bots = app.bots.read().clone();
    let active = app.active.read().clone();
    let loading = *app.loading.read();
    let has_bots = !bots.is_empty();
    let statuses: Vec<Liveness> = bots.iter().map(|b| status_of(&b.id)).collect();
    let open: Vec<Option<usize>> = {
        let counts = open_counts.read_unchecked();
        bots.iter()
            .map(|b| {
                counts
                    .as_ref()
                    .and_then(|list| list.iter().find(|(id, _)| id == &b.id))
                    .and_then(|(_, n)| *n)
            })
            .collect()
    };

    let online = statuses.iter().filter(|s| matches!(s, Liveness::Online(_))).count();
    let hosts: Vec<String> = bots.iter().map(|b| host_and_port(&b.url).0).collect();
    let one_host = hosts.first().filter(|h| hosts.iter().all(|x| x == *h)).cloned();
    let summary = match (liveness.read_unchecked().is_some(), one_host) {
        (false, Some(host)) => format!("server {host}"),
        (false, None) => format!("{} bots", bots.len()),
        (true, Some(host)) => format!("{online} online · server {host}"),
        (true, None) => format!("{online} of {} online", bots.len()),
    };

    rsx! {
        div { class: "screen screen--bare",
            div { class: "topbar",
                if has_bots {
                    button {
                        class: "round-btn",
                        "aria-label": "Back",
                        onclick: move |_| leave(),
                        Icon { icon: Ic::ChevronLeft, size: 22, stroke: 2.0 }
                    }
                    button {
                        class: "text-pill",
                        onclick: move |_| editing.toggle(),
                        if editing() { "Done" } else { "Edit" }
                    }
                }
            }

            Hero { right: 50.0, top: 30.0, class: "hero--compact",
                h1 { class: "hero__title", "Your bots" }
                if has_bots {
                    span { class: "hero__subtitle", "{summary}" }
                } else {
                    span { class: "hero__subtitle", "Add a Freqtrade instance to start monitoring it." }
                }
            }

            if let Some(message) = app.error.read().clone() {
                ErrorView {
                    kind: ErrorKind::Internal,
                    message,
                    on_retry: move |_| {
                        spawn(async move {
                            let mut app = app;
                            app.reload_bots(None).await;
                        });
                    },
                }
            } else if loading {
                Loading {}
            } else {
                if !has_bots {
                    div { class: "card",
                        EmptyState {
                            icon: Ic::Robot,
                            title: "No bots yet".to_string(),
                            text: "You need a Freqtrade bot with its REST API enabled.".to_string(),
                        }
                    }
                }
                BotList {
                    bots: bots.clone(),
                    active: active.clone(),
                    status: statuses,
                    open,
                    editing: editing(),
                    on_select: move |id: String| {
                        app.select(id);
                        leave();
                    },
                    on_delete: move |bot: BotSummary| confirm_delete.set(Some(bot)),
                }
                button {
                    class: "btn btn--accent btn--big",
                    onclick: move |_| adding.set(true),
                    Icon { icon: Ic::Plus, size: 18, stroke: 2.4 }
                    if has_bots { "Add a bot" } else { "Add your first bot" }
                }
            }
        }

        if adding() {
            AddBotDialog {
                on_close: move |_| adding.set(false),
                on_added: move |bot: BotSummary| {
                    adding.set(false);
                    spawn(async move {
                        let mut app = app;
                        app.reload_bots(Some(bot.id.clone())).await;
                        app.select(bot.id);
                    });
                },
            }
        }

        if let Some(bot) = confirm_delete.read().clone() {
            ConfirmDelete {
                bot: bot.clone(),
                on_cancel: move |_| confirm_delete.set(None),
                on_confirm: move |id: String| {
                    confirm_delete.set(None);
                    spawn(async move {
                        let mut app = app;
                        let _ = api::delete_bot(&id).await;
                        app.reload_bots(None).await;
                    });
                },
            }
        }
    }
}

/// The list of bots. Tapping one switches to it; in edit mode each row gets
/// move and remove buttons instead. Buttons rather than drag handles: HTML
/// drag-and-drop does not fire for touch on Android, so a grip did nothing on
/// the phone.
#[component]
fn BotList(
    bots: Vec<BotSummary>,
    active: Option<String>,
    status: Vec<Liveness>,
    /// Open trades per bot, `None` until known.
    open: Vec<Option<usize>>,
    editing: bool,
    on_select: EventHandler<String>,
    on_delete: EventHandler<BotSummary>,
) -> Element {
    // Captured here, in the component body. `App::get` wraps `use_context`,
    // which is a hook: calling it from inside an event handler runs a hook
    // outside render and corrupts hook ordering.
    let mut app = App::get();

    let mut commit = move |from: usize, to: usize| {
        let mut ids: Vec<String> = app.bots.peek().iter().map(|b| b.id.clone()).collect();
        if from >= ids.len() || to >= ids.len() || from == to {
            return;
        }
        let moved = ids.remove(from);
        ids.insert(to, moved);

        // Reorder locally first so the row does not snap back while the
        // request is in flight.
        let reordered: Vec<BotSummary> = ids
            .iter()
            .filter_map(|id| app.bots.peek().iter().find(|b| &b.id == id).cloned())
            .collect();
        app.bots.set(reordered);

        spawn(async move {
            if let Ok(saved) = api::reorder_bots(ids).await {
                app.bots.set(saved);
            }
        });
    };

    let count = bots.len();

    rsx! {
        div { class: "bots",
            for (index, bot) in bots.iter().enumerate() {
                {
                    let is_active = active.as_deref() == Some(bot.id.as_str());
                    let liveness = status.get(index).copied().unwrap_or(Liveness::Unknown);
                    // Hidden at zero, like an unread count: the badge only
                    // appears when there is something to look at.
                    let open_count = open.get(index).copied().flatten().filter(|n| *n > 0);
                    let (dot, state) = match liveness {
                        Liveness::Online(_) => ("status-dot status-dot--on", "Online"),
                        Liveness::Offline => ("status-dot status-dot--off", "Offline"),
                        Liveness::Unknown => ("status-dot", "Checking…"),
                    };
                    let mode = match liveness {
                        Liveness::Online(Some(true)) => Some("Dry run"),
                        Liveness::Online(Some(false)) => Some("Live"),
                        _ => None,
                    };
                    let port = host_and_port(&bot.url).1;
                    let tint = format::tint_index(&bot.name, 8);
                    let for_select = bot.id.clone();
                    let for_delete = bot.clone();
                    let class = if is_active { "bot bot--active" } else { "bot" };

                    rsx! {
                        div { key: "{bot.id}", class: "{class}",
                            button {
                                class: "bot__body",
                                disabled: editing,
                                onclick: move |_| on_select.call(for_select.clone()),
                                span { class: if is_active { "bot__avatar bot__avatar--active" } else { "bot__avatar tint-{tint}" },
                                    Icon { icon: Ic::Robot, size: 22, stroke: 1.8 }
                                    if let Some(n) = open_count {
                                        span {
                                            class: "badge",
                                            role: "img",
                                            "aria-label": if n == 1 { "1 open trade".to_string() } else { format!("{n} open trades") },
                                            if n > 99 { "99+" } else { "{n}" }
                                        }
                                    }
                                }
                                span { class: "bot__text",
                                    span { class: "bot__name", "{bot.name}" }
                                    span { class: "bot__meta",
                                        span { class: "{dot}" }
                                        "{state}"
                                        if let Some(mode) = mode { " · {mode}" }
                                        if let Some(port) = port { " · :{port}" }
                                    }
                                }
                                if !editing {
                                    if is_active {
                                        span { class: "bot__check", role: "img", "aria-label": "Selected",
                                            Icon { icon: Ic::Check, size: 15, stroke: 3.0 }
                                        }
                                    } else {
                                        span { class: "bot__chevron", Icon { icon: Ic::ChevronRight, size: 18, stroke: 2.0 } }
                                    }
                                }
                            }
                            if editing {
                                div { class: "bot__edit",
                                    button {
                                        class: "icon-btn",
                                        "aria-label": "Move up",
                                        disabled: index == 0,
                                        onclick: move |_| commit(index, index.saturating_sub(1)),
                                        Icon { icon: Ic::ChevronUp, size: 18, stroke: 2.0 }
                                    }
                                    button {
                                        class: "icon-btn",
                                        "aria-label": "Move down",
                                        disabled: index + 1 >= count,
                                        onclick: move |_| commit(index, index + 1),
                                        Icon { icon: Ic::ChevronDown, size: 18, stroke: 2.0 }
                                    }
                                    button {
                                        class: "icon-btn icon-btn--danger",
                                        "aria-label": "Remove {bot.name}",
                                        onclick: move |_| on_delete.call(for_delete.clone()),
                                        Icon { icon: Ic::Trash, size: 18, stroke: 1.9 }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Add-bot form.
///
/// The server validates by really logging in before saving, so the errors here
/// distinguish a wrong password from an unreachable host — the same three
/// cases `LoginScreen._testAndSave` separated by catching TimeoutException and
/// SocketException.
#[component]
fn AddBotDialog(on_close: EventHandler<()>, on_added: EventHandler<BotSummary>) -> Element {
    let mut name = use_signal(String::new);
    let mut url = use_signal(String::new);
    let mut username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<(ErrorKind, String)>);

    let can_submit = !name().trim().is_empty() && !url().trim().is_empty() && !busy();

    let submit = move |_| {
        if !can_submit {
            return;
        }
        busy.set(true);
        error.set(None);
        let request = AddBotRequest {
            name: name(),
            url: url(),
            username: username(),
            password: password(),
        };
        spawn(async move {
            match api::add_bot(request).await {
                Ok(bot) => on_added.call(bot),
                Err(e) => {
                    error.set(Some((e.kind, e.message)));
                    busy.set(false);
                }
            }
        });
    };

    rsx! {
        div { class: "modal__scrim",
            onclick: move |_| if !busy() { on_close.call(()) },
            div { class: "modal", onclick: move |e| e.stop_propagation(),
                h2 { class: "modal__title", "Add a bot" }

                div { class: "field",
                    label { class: "field__label", "Name" }
                    input {
                        class: "input",
                        placeholder: "Production",
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                }
                div { class: "field",
                    label { class: "field__label", "URL" }
                    input {
                        class: "input",
                        placeholder: "192.168.1.10:8080",
                        value: "{url}",
                        oninput: move |e| url.set(e.value()),
                    }
                    // Normalization happens server-side; say so rather than
                    // making the user guess whether /api/v1 belongs here.
                    div { class: "field__hint",
                        "http:// and /api/v1 are added automatically"
                    }
                }
                div { class: "field",
                    label { class: "field__label", "Username" }
                    input {
                        class: "input",
                        value: "{username}",
                        oninput: move |e| username.set(e.value()),
                    }
                }
                div { class: "field",
                    label { class: "field__label", "Password" }
                    input {
                        class: "input",
                        r#type: "password",
                        value: "{password}",
                        oninput: move |e| password.set(e.value()),
                    }
                }

                if let Some((kind, message)) = error.read().clone() {
                    div {
                        class: if kind == ErrorKind::Auth { "error error--auth" } else { "error" },
                        match kind {
                            ErrorKind::Auth => "That username or password was rejected.",
                            ErrorKind::Offline => "Couldn't reach that address. Is the bot running and the API enabled?",
                            _ => "",
                        }
                        if !matches!(kind, ErrorKind::Auth | ErrorKind::Offline) {
                            "{message}"
                        }
                    }
                }

                div { class: "modal__actions",
                    button {
                        class: "btn btn--outline btn--row",
                        disabled: busy(),
                        onclick: move |_| on_close.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn btn--row",
                        disabled: !can_submit,
                        onclick: submit,
                        if busy() {
                            span { class: "spinner" }
                            "Checking…"
                        } else {
                            "Add bot"
                        }
                    }
                }
            }
        }
    }
}

/// Delete confirmation, warning about the cached data as the legacy dialog did.
#[component]
fn ConfirmDelete(
    bot: BotSummary,
    on_cancel: EventHandler<()>,
    on_confirm: EventHandler<String>,
) -> Element {
    let id = bot.id.clone();
    rsx! {
        div { class: "modal__scrim", onclick: move |_| on_cancel.call(()),
            div { class: "modal", onclick: move |e| e.stop_propagation(),
                h2 { class: "modal__title", "Remove this bot?" }
                div { class: "modal__body",
                    strong { "{bot.name}" }
                    " will be removed, along with its saved credentials and all "
                    "locally cached trades and history. The bot itself is not "
                    "affected and keeps trading."
                }
                div { class: "modal__actions",
                    button {
                        class: "btn btn--outline btn--row",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn btn--danger btn--row",
                        onclick: move |_| on_confirm.call(id.clone()),
                        "Remove"
                    }
                }
            }
        }
    }
}
