//! Root component, routing and layout.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;

use crate::components::{tab_index, BottomNav, Header, Ic, Icon, Loading};
use crate::screens::{Bots, Chart, ClosedTrades, Dashboard, Logs, OpenTrades};
use crate::state::App as AppState;

/// The stylesheet, compiled into the binary rather than served as an asset.
///
/// It is 16KB — smaller than the HTTP round trip it replaces — and inlining it
/// removes a whole class of platform-specific failure. Served as a linked
/// asset it rendered correctly on the web and on desktop but arrived unstyled
/// on Android, where assets come out of the APK through a different path
/// entirely. There is nothing for that path to get wrong if the CSS is simply
/// part of the page.
const MAIN_CSS: &str = include_str!("../assets/main.css");

/// Manrope, embedded as a data URL for the same reason: there is no font
/// server on a phone in a tunnel, and a fallback font changes every layout.
const FONT_CSS: &str = include_str!("../assets/font.css");

/// Pull-to-refresh, and F5 / Ctrl+R on desktop.
///
/// Touch gestures are handled in the page rather than through Dioxus events:
/// deciding whether a pull may start needs the scroll position of whatever is
/// under the finger, which only the DOM knows. The script reports a completed
/// pull over the eval channel and the Rust side does the refreshing.
///
/// Listeners are installed once per page; a re-run only swaps the channel
/// they report to. The trailing promise keeps the script, and with it the
/// channel, alive.
const PULL_JS: &str = r#"
window.__ptrSend = (v) => dioxus.send(v);
if (!window.__ptrInstalled) {
  window.__ptrInstalled = true;
  const THRESHOLD = 64, MAX = 96;
  let startY = null, pulled = 0;
  const indicator = () => document.getElementById('ptr');
  const blocked = (el) => {
    for (; el && el !== document.body; el = el.parentElement) {
      if (el.scrollTop > 0) return true;
      if (el.classList && (el.classList.contains('plot') || el.classList.contains('modal__scrim') || el.classList.contains('spark'))) return true;
    }
    return false;
  };
  const reset = () => {
    const el = indicator();
    if (el) { el.style.transition = ''; el.style.transform = ''; el.style.opacity = ''; el.classList.remove('ptr--spin'); }
  };
  document.addEventListener('touchstart', (e) => {
    startY = null;
    if (window.scrollY > 0 || e.touches.length !== 1 || blocked(e.target)) return;
    startY = e.touches[0].clientY; pulled = 0;
  }, { passive: true });
  document.addEventListener('touchmove', (e) => {
    if (startY === null) return;
    pulled = Math.min(MAX, Math.max(0, e.touches[0].clientY - startY) * 0.5);
    const el = indicator();
    if (el) {
      el.style.transition = 'none';
      el.style.transform = `translate(-50%, ${pulled}px) rotate(${pulled * 4}deg)`;
      el.style.opacity = Math.min(1, pulled / THRESHOLD);
    }
  }, { passive: true });
  document.addEventListener('touchend', () => {
    if (startY === null) return;
    startY = null;
    const el = indicator();
    if (pulled >= THRESHOLD) {
      window.__ptrSend(true);
      if (el) { el.style.transition = ''; el.style.transform = `translate(-50%, ${THRESHOLD}px)`; el.classList.add('ptr--spin'); }
      setTimeout(reset, 900);
    } else {
      reset();
    }
    pulled = 0;
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && (e.key === 'r' || e.key === 'R'))) {
      e.preventDefault();
      window.__ptrSend(true);
    }
  });
}
await new Promise(() => {});
"#;

/// Screens, in the legacy tab order.
#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        OpenTrades {},
        #[route("/closed")]
        ClosedTrades {},
        #[route("/dashboard")]
        Dashboard {},
        #[route("/chart")]
        Chart {},
        #[route("/logs")]
        Logs {},
        #[route("/bots")]
        Bots {},
}

#[component]
pub fn App() -> Element {
    let state = AppState::provide();
    let theme = state.theme.read().as_str();

    // A failed start, or a crash the previous run recorded, is shown instead
    // of the app. On a phone there is no console to check, so the screen is
    // the only place a reason can reach the user.
    let blocking = crate::startup_failure().map(|r| ("The app could not start", r));
    let previous_crash = crate::logging::last_crash();

    rsx! {
        document::Style { {FONT_CSS} }
        document::Style { {MAIN_CSS} }
        // Dioxus renders into <body>, so the theme attribute goes on a wrapper
        // rather than <html>; the CSS selector matches either.
        div { "data-theme": "{theme}", class: "shell",
            if let Some((title, detail)) = blocking {
                FailureReport { title: title.to_string(), detail: detail.to_string() }
            } else {
                if let Some(note) = previous_crash {
                    CrashNotice { note: note.to_string() }
                }
                Router::<Route> {}
            }
        }
    }
}

/// Chrome shared by every screen: the header and the floating nav.
///
/// With no bots configured there is nothing for the other screens to show, so
/// the Bots screen takes over the whole shell — the same thing `AppShell` did
/// when `_activeBot` was null. The Bots screen is also full-screen when opened
/// from the header, with its own back button instead of the nav.
#[component]
fn Shell() -> Element {
    let state = AppState::get();
    let has_bots = !state.bots.read().is_empty();
    let settled = !*state.loading.read();
    let has_active = state.active.read().is_some();
    let route: Route = use_route();
    let on_bots = matches!(route, Route::Bots {});

    let mut pull = state.pull;
    use_future(move || async move {
        let mut channel = document::eval(PULL_JS);
        while channel.recv::<bool>().await.is_ok() {
            pull += 1;
        }
    });

    rsx! {
        div { id: "ptr", class: "ptr", "aria-hidden": "true",
            Icon { icon: Ic::Refresh, size: 18, stroke: 2.0 }
        }
        if settled && !has_bots {
            Bots {}
        } else if on_bots {
            Outlet::<Route> {}
        } else {
            // A full-height frame: the header stays put at the top and each
            // tab scrolls inside its own pane, so pages can slide sideways.
            div { class: "frame",
                Header {}
                main { class: "main main--tabs",
                    if !has_active {
                        // Screens are not mounted until a bot is selected.
                        // Mounting them earlier meant each one ran its fetch
                        // with no bot id, returned nothing, and then sat on
                        // that result.
                        div { class: "tab-pane", div { class: "screen", Loading {} } }
                    } else {
                        TabStack {}
                    }
                }
            }
            BottomNav {}
        }
    }
}

/// The tab whose screen is showing, for screens to check whether they are
/// the one in view.
#[derive(Clone, Copy)]
pub struct SelectedTab(pub Signal<usize>);

/// The tab a screen was mounted for.
#[derive(Clone, Copy)]
pub struct PaneTab(pub usize);

/// What the tab stack remembers between renders. Plain state rather than
/// signals: it is updated while rendering, and nothing re-renders on it.
struct TabMemory {
    current: usize,
    /// The tab that was showing before, sliding out; `None` until the first
    /// switch, so the app opens without a slide.
    previous: Option<usize>,
    visited: [bool; 5],
}

/// The five tab screens, kept alive once visited, laid side by side.
///
/// The router's outlet would unmount the old screen and mount the new one on
/// every switch, so each switch threw away the data and showed a loader until
/// the refetch came back. Here a screen is mounted the first time its tab is
/// opened and kept after that, with its data, expanded rows and scroll
/// position (each pane scrolls on its own). Server pushes still refresh
/// screens that are out of view, so they are current when shown.
///
/// Switching slides the old page out one side while the new one slides in
/// from the other, both at once and the full width, straight between the two
/// even when tabs are skipped.
#[component]
fn TabStack() -> Element {
    let route: Route = use_route();
    let selected = tab_index(&route).unwrap_or(0);

    let memory = use_hook(|| {
        Rc::new(RefCell::new(TabMemory { current: selected, previous: None, visited: [false; 5] }))
    });
    let (previous, visited) = {
        let mut m = memory.borrow_mut();
        if m.current != selected {
            m.previous = Some(m.current);
            m.current = selected;
        }
        m.visited[selected] = true;
        (m.previous, m.visited)
    };

    let mut shown = use_signal(|| selected);
    use_context_provider(|| SelectedTab(shown));
    use_effect(use_reactive!(|selected| {
        if *shown.peek() != selected {
            shown.set(selected);
        }
    }));

    rsx! {
        for index in 0..5usize {
            if visited[index] {
                TabPane { key: "{index}", index, motion: motion(index, selected, previous) }
            }
        }
    }
}

/// The class that places a pane: entering or leaving, and from which side.
/// Panes that take no part in the switch are parked out of sight.
fn motion(index: usize, selected: usize, previous: Option<usize>) -> &'static str {
    match previous {
        None if index == selected => "tab-pane--still",
        Some(p) if index == selected => {
            if selected > p { "tab-pane--in-right" } else { "tab-pane--in-left" }
        }
        Some(p) if index == p => {
            if selected > p { "tab-pane--out-left" } else { "tab-pane--out-right" }
        }
        _ => "tab-pane--parked",
    }
}

#[component]
fn TabPane(index: usize, motion: &'static str) -> Element {
    use_context_provider(|| PaneTab(index));
    let current = motion == "tab-pane--still" || motion.starts_with("tab-pane--in");
    rsx! {
        div {
            class: "tab-pane {motion}",
            "aria-hidden": if current { "false" } else { "true" },
            match index {
                0 => rsx! { OpenTrades {} },
                1 => rsx! { ClosedTrades {} },
                2 => rsx! { Dashboard {} },
                3 => rsx! { Chart {} },
                _ => rsx! { Logs {} },
            }
        }
    }
}

/// Shown in place of the app when it cannot run at all.
#[component]
fn FailureReport(title: String, detail: String) -> Element {
    rsx! {
        main { class: "main",
            div { class: "empty",
                span { class: "empty__icon", Icon { icon: Ic::Alert, size: 24 } }
                div { class: "empty__title", "{title}" }
                pre { class: "failure", "{detail}" }
            }
        }
    }
}

/// Shown once after a crash, above an otherwise working app.
#[component]
fn CrashNotice(note: String) -> Element {
    let mut dismissed = use_signal(|| false);
    if dismissed() {
        return rsx! {};
    }
    rsx! {
        div { class: "crash",
            div { class: "banner banner--crash",
                div { style: "flex:1;min-width:0",
                    div { style: "font-weight:700;margin-bottom:4px", "The app closed unexpectedly last time" }
                    pre { class: "failure", "{note}" }
                }
                button {
                    class: "btn btn--outline btn--auto",
                    onclick: move |_| dismissed.set(true),
                    "Dismiss"
                }
            }
        }
    }
}
