//! Freshness and failure banners.

use dioxus::prelude::*;
use ft_types::api::ErrorKind;

use crate::components::icons::{Ic, Icon};

/// "Offline · Last synced Xm ago", shown above a screen served from cache.
///
/// The server decides staleness, so every screen renders the same banner from
/// one field instead of each deciding for itself.
#[component]
pub fn OfflineBanner(last_synced: Option<String>) -> Element {
    rsx! {
        div { class: "banner",
            Icon { icon: Ic::WifiOff, size: 18 }
            match last_synced {
                Some(ago) => rsx! { span { "Offline · last synced {ago}" } },
                None => rsx! { span { "Offline · showing cached data" } },
            }
        }
    }
}

/// An empty or failed state: icon, title, and optional explanation.
#[component]
pub fn EmptyState(icon: Ic, title: String, #[props(default)] text: String, children: Element) -> Element {
    rsx! {
        div { class: "empty",
            span { class: "empty__icon", Icon { icon, size: 24, stroke: 1.8 } }
            div { class: "empty__title", "{title}" }
            if !text.is_empty() {
                p { class: "empty__text", "{text}" }
            }
            {children}
        }
    }
}

/// A failed load, with the retry the error actually warrants.
///
/// The Flutter app showed one error screen for every cause. Here an
/// unreachable bot offers retry, bad credentials say so plainly, and an
/// internal failure is not dressed up as a network problem.
#[component]
pub fn ErrorView(kind: ErrorKind, message: String, on_retry: EventHandler<()>) -> Element {
    let (icon, title) = match kind {
        ErrorKind::Offline => (Ic::WifiOff, "Can't reach this bot"),
        ErrorKind::Auth => (Ic::Key, "Credentials rejected"),
        ErrorKind::NotFound => (Ic::Search, "Not found"),
        ErrorKind::BadRequest => (Ic::Alert, "Bad request"),
        ErrorKind::Internal => (Ic::Alert, "Something went wrong"),
    };

    rsx! {
        EmptyState { icon, title: title.to_string(), text: message,
            if kind == ErrorKind::Auth {
                p { class: "empty__text",
                    "Remove the bot and add it again with the correct password."
                }
            } else {
                button {
                    class: "btn btn--outline btn--auto",
                    onclick: move |_| on_retry.call(()),
                    "Retry"
                }
            }
        }
    }
}
