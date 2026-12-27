//! Parts that every screen uses.

use crate::api::Problem;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Shows the title in the browser tab.
pub fn set_title(title: &str) {
    document().set_title(&format!("{title} · Mimir"));
}

/// A screen with its title, which the browser tab shows too.
#[component]
pub fn Screen(title: &'static str, children: Children) -> impl IntoView {
    set_title(title);
    view! {
        <div class="screen">
            <h1>{title}</h1>
            {children()}
        </div>
    }
}

/// A line drawing, which only decorates the words next to it.
#[component]
pub fn Icon(
    /// The path of the drawing, on a field of 24 by 24.
    path: &'static str,
) -> impl IntoView {
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=path /></svg> }
}

pub const BACK: &str = "M14.5 5.5 8 12l6.5 6.5";

/// The first letter of a player's name, which only decorates the name next to it.
#[component]
pub fn Initial(name: String) -> impl IntoView {
    let letter = name
        .chars()
        .next()
        .map(|one| one.to_uppercase().to_string());
    view! { <span class="initial" aria-hidden="true">{letter}</span> }
}

/// Loads something, and shows that it is loading, what went wrong or, with `show`, the result.
#[component]
pub fn Load<T, From, Loading, View>(
    from: From,
    show: fn(T) -> View,
    /// What is loading, such as "the codex".
    what: &'static str,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    From: Fn() -> Loading + Copy + Send + 'static,
    Loading: Future<Output = Result<T, Problem>> + 'static,
    View: IntoView + 'static,
{
    let result = RwSignal::new(None);
    let load = move || {
        result.set(None);
        spawn_local(async move {
            let loaded = from().await;
            // The player may have left the screen by now, and the signal with it.
            result.try_set(Some(loaded));
        });
    };
    load();
    move || {
        match result.get() {
        None => {
            view! {
                <div class="loading" role="status"><p>{format!("Loading {what}…")}</p><i></i><i></i></div>
            }
            .into_any()
        }
        Some(Ok(value)) => show(value).into_any(),
        Some(Err(problem)) => view! {
            <section class="part" role="alert">
                <h2>{format!("Could not load {what}")}</h2>
                <p>{problem.message()}</p>
                <button type="button" on:click=move |_| load()>"Try again"</button>
            </section>
        }
        .into_any(),
    }
    }
}

/// A form that is being sent, and what went wrong.
#[derive(Clone, Copy, Default)]
pub struct Sending {
    pub busy: RwSignal<bool>,
    problem: RwSignal<Option<String>>,
}

impl Sending {
    pub fn send<T: 'static>(
        self,
        request: impl Future<Output = Result<T, Problem>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        self.busy.set(true);
        self.problem.set(None);
        spawn_local(async move {
            let result = request.await;
            // Nothing happens if the player has left the screen by now.
            if self.busy.try_set(false).is_some() {
                return;
            }
            match result {
                Ok(value) => done(value),
                Err(problem) => self.problem.set(Some(problem.message())),
            }
        });
    }

    pub fn problem(self) -> impl IntoView {
        move || {
            let text = self.problem.get()?;
            Some(view! { <p class="wrong" role="alert">{text}</p> })
        }
    }
}
