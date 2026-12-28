//! Parts that every screen uses.

use crate::api::Problem;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// A screen with its title, which the browser tab shows too.
#[component]
pub fn Screen(title: &'static str, children: Children) -> impl IntoView {
    document().set_title(&format!("{title} · Mimir"));
    view! {
        <h1>{title}</h1>
        {children()}
    }
}

/// Says that there is nothing to show, and why. The children are what the player can do about it.
#[component]
pub fn Empty(
    title: &'static str,
    text: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <section class="panel empty">
            <h2>{title}</h2>
            <p>{text}</p>
            {children.map(|children| children())}
        </section>
    }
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
    move || match result.get() {
        None => {
            view! { <p class="loading" role="status">{format!("Loading {what}…")}</p> }.into_any()
        }
        Some(Ok(value)) => show(value).into_any(),
        Some(Err(problem)) => view! {
            <section class="panel problem" role="alert">
                <h2>{format!("Could not load {what}")}</h2>
                <p>{problem.message()}</p>
                <button type="button" on:click=move |_| load()>"Try again"</button>
            </section>
        }
        .into_any(),
    }
}
