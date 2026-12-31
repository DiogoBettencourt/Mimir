//! Parts that every screen uses.

use crate::BASE;
use crate::api::Problem;
use crate::campaign::Open;
use crate::page::take_over;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::components::ToHref;
use leptos_router::hooks::{use_location, use_navigate};
use shared::{Faction, Sign, User};
use wasm_bindgen::JsCast;

/// Shows the title in the browser tab.
pub fn set_title(title: &str) {
    document().set_title(&format!("{title} · Mimir"));
}

/// A screen outside a campaign, with its title, which the browser tab shows too.
#[component]
pub fn Screen(
    #[prop(into)] title: Signal<String>,
    /// Whether to leave out the way back, because this is where it leads.
    #[prop(optional)]
    first: bool,
    /// The address and the name of where the way back leads, if not to the campaigns.
    #[prop(optional, into)]
    back: Option<(String, String)>,
    children: Children,
) -> impl IntoView {
    Effect::new(move |_| title.with(|title| set_title(title)));
    let (to, name) = back.unwrap_or_else(|| ("/".to_owned(), "Campaigns".to_owned()));
    view! {
        <header class="top">
            {match first {
                true => view! { <span class="brand">"Mimir"</span> }.into_any(),
                false => view! { <A href=to attr:class="brand"><Icon path=BACK />{name}</A> }.into_any(),
            }}
            <ToAccount />
        </header>
        <main id="content" class="page" tabindex="-1">
            <h1>{title}</h1>
            {children()}
        </main>
    }
}

/// Leads to the player's account.
#[component]
pub fn ToAccount() -> impl IntoView {
    let user = expect_context::<User>();
    view! { <A href="/account" attr:class="tool" attr:aria-label="Account"><Initial name=user.name /></A> }
}

/// A line drawing, which only decorates the words next to it.
#[component]
pub fn Icon(
    /// The path of the drawing, on a field of 24 by 24.
    path: &'static str,
) -> impl IntoView {
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=path /></svg> }
}

pub const BACK: &str = "m15 5-7 7 7 7";
pub const SEARCH: &str = "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13M15.5 15.5 21 21";
pub const NEXT: &str = "m9 5 7 7-7 7";
pub const PLAY: &str = "M7 4.5v15L19.5 12z";
pub const PAUSE: &str = "M8 5v14M16 5v14";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const DOWN: &str = "m6 9 6 6 6-6";
const MORE: &str = "M5 12h.01M12 12h.01M19 12h.01";

/// A button that opens a few things to do, which only some players need now and then.
#[component]
pub fn Menu(
    /// What the button is called. Without it, the button has three dots and is called "More".
    #[prop(optional, into)]
    name: Option<Signal<String>>,
    /// Whether it is the one main button of the page, to add something.
    #[prop(optional)]
    adds: bool,
    /// What a button with three dots is called, where a page has more than one.
    #[prop(default = "More")]
    about: &'static str,
    /// Links and buttons. Pressing one closes the menu.
    children: Children,
) -> impl IntoView {
    let shown = RwSignal::new(false);
    let (root, button) = (NodeRef::<html::Div>::new(), NodeRef::<html::Button>::new());
    let is_outside = move |target: Option<web_sys::EventTarget>| {
        let target = target.and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let root = root.try_get_untracked().flatten();
        root.is_some_and(|root| target.is_some() && !root.contains(target.as_ref()))
    };
    let pressed = window_event_listener(leptos::ev::pointerdown, move |event| {
        if is_outside(event.target()) {
            shown.set(false);
        }
    });
    on_cleanup(move || pressed.remove());
    let key = move |event: web_sys::KeyboardEvent| {
        if event.key() == "Escape" && shown.get_untracked() {
            shown.set(false);
            if let Some(button) = button.get_untracked() {
                let _ = button.focus();
            }
        }
    };
    let leave = move |event: web_sys::FocusEvent| {
        if is_outside(event.related_target()) {
            shown.set(false);
        }
    };
    let dots = name.is_none();
    view! {
        <div class="menu" class:dots=dots class:adds=adds node_ref=root on:keydown=key on:focusout=leave>
            <button type="button" node_ref=button class:quiet=dots class:main=adds aria-label=dots.then_some(about)
                aria-expanded=move || shown.get().to_string() on:click=move |_| shown.update(|shown| *shown = !*shown)>
                {match name {
                    Some(name) if adds => view! { <Icon path=PLUS /><span>{name}</span> }.into_any(),
                    Some(name) => view! { <span>{name}</span><Icon path=DOWN /> }.into_any(),
                    None => view! { <Icon path=MORE /> }.into_any(),
                }}
            </button>
            <div class="panel" hidden=move || !shown.get() on:click=move |_| shown.set(false)>{children()}</div>
        </div>
    }
}

/// The drawing of a sign, on a field of 100 by 100.
const fn drawing(sign: Sign) -> &'static str {
    match sign {
        Sign::Flame => {
            "M50 6c4 14 22 22 22 42a22 22 0 0 1-44 0c0-9 5-14 9-20 1 6 4 9 7 10C42 26 45 15 50 6ZM14 52a36 36 0 0 0 28 36v-9a27 27 0 0 1-19-27Zm72 0a36 36 0 0 1-28 36v-9a27 27 0 0 0 19-27Z"
        }
        Sign::Lantern => {
            "M40 6h20v7H40zM32 17h36l8 14H24zM28 35h9v36h-9zm35 0h9v36h-9zM24 75h52l-6 10H30zM42 89h16v6H42zM50 36c3 8 9 11 9 20a9 9 0 0 1-18 0c0-9 6-12 9-20Z"
        }
        Sign::Cog => {
            "M44 5h12l2 11 8 3 9-6 9 9-6 9 3 8 11 2v12l-11 2-3 8 6 9-9 9-9-6-8 3-2 11H44l-2-11-8-3-9 6-9-9 6-9-3-8-11-2V41l11-2 3-8-6-9 9-9 9 6 8-3Zm6 21a21 21 0 1 0 0 42 21 21 0 0 0 0-42ZM42 31h16l-4 6v22l-4 9-4-9V37z"
        }
        Sign::Thorns => {
            "M50 4l9 27 17-19-5 27 23-9-17 21 19 7-24 5 7 23-20-13-9 23-9-23-20 13 7-23-24-5 19-7L6 30l23 9-5-27 17 19Z"
        }
        Sign::Moon => {
            "M60 7a44 44 0 1 0 33 61A36 36 0 0 1 60 7ZM77 22l4 11 11 4-11 4-4 11-4-11-11-4 11-4Z"
        }
        Sign::Sword => {
            "M50 3l9 13v45H41V16zM22 65h56v9H22zM45 78h10v11H45zM50 88a5 5 0 1 0 0 10 5 5 0 0 0 0-10Z"
        }
        Sign::Eye => {
            "M50 20c24 0 40 18 46 30-6 12-22 30-46 30S10 62 4 50c6-12 22-30 46-30Zm0 9a21 21 0 1 0 0 42 21 21 0 0 0 0-42Zm0 11a10 10 0 1 1 0 20 10 10 0 0 1 0-20Z"
        }
        Sign::Tower => {
            "M20 7h14v11h9V7h14v11h9V7h14v26L70 43v39h12v11H18V82h12V43L20 33ZM43 82h14V64a7 7 0 0 0-14 0Z"
        }
    }
}

/// What [`Emblem`] shows for a faction.
#[derive(Clone)]
pub struct Badge {
    pub sign: Sign,
    pub colour: String,
    /// The address of the picture that shows instead of the sign, if it has one.
    pub icon: Option<String>,
}

/// The badge of a faction, on the pages of the campaign with this ID.
pub fn emblem_of(campaign: &str, faction: Faction) -> Badge {
    let id = faction.id;
    let address = |icon| format!("/api/campaigns/{campaign}/factions/{id}/icons/{icon}");
    Badge {
        sign: faction.sign,
        colour: faction.colour,
        icon: faction.icon.map(address),
    }
}

/// A number with its word, such as `1 planet` or `2 planets`.
pub fn count(number: usize, word: &str) -> String {
    match number {
        1 => format!("1 {word}"),
        _ => format!("{number} {word}s"),
    }
}

/// The icon of a faction with a frame in its colour, its sign if it has none or it does not load, or
/// an empty ring for nobody.
#[component]
pub fn Emblem(of: Option<Badge>) -> impl IntoView {
    match of {
        Some(Badge { sign, colour, icon }) => {
            let icon = RwSignal::new(icon);
            (move || {
                let colour = colour.clone();
                match icon.get() {
                    Some(address) => view! {
                        <img class="emblem" alt="" decoding="async" style:color=colour src=address on:error=move |_| icon.set(None) />
                    }
                    .into_any(),
                    None => view! {
                        <svg class="emblem" viewBox="0 0 100 100" fill="currentColor" fill-rule="evenodd" style:color=colour aria-hidden="true">
                            <path d=drawing(sign) />
                        </svg>
                    }
                    .into_any(),
                }
            })
            .into_any()
        }
        None => view! {
            <svg class="emblem" viewBox="0 0 100 100" fill="none" stroke="currentColor" stroke-width="9" aria-hidden="true">
                <circle cx="50" cy="50" r="30" />
            </svg>
        }
        .into_any(),
    }
}

/// The first letter of a player's name, which only decorates the name next to it.
#[component]
pub fn Initial(name: String) -> impl IntoView {
    let letter = name
        .chars()
        .next()
        .map(|one| one.to_uppercase().to_string());
    view! { <span class="initial" aria-hidden="true">{letter}</span> }
}

/// The address of the page, without the folder that the app is in.
pub fn use_path() -> Memo<String> {
    let path = use_location().pathname;
    Memo::new(move |_| path.with(|path| path.strip_prefix(BASE).unwrap_or(path).to_owned()))
}

/// A link to a page of the app, which knows the folder that the app is in.
#[component]
pub fn A(
    href: impl ToHref + Send + Sync + 'static,
    /// Whether only this very page counts as the one it leads to, and none of those below it.
    #[prop(optional)]
    exact: bool,
    children: Children,
) -> impl IntoView {
    let href = move || format!("{BASE}{}", href.to_href()());
    view! { <leptos_router::components::A href exact>{children()}</leptos_router::components::A> }
}

/// Leads on from an old address, without a step back to it.
#[component]
pub fn GoOn(to: String) -> impl IntoView {
    let navigate = use_navigate();
    Effect::new(move |_| {
        let options = NavigateOptions {
            replace: true,
            ..Default::default()
        };
        navigate(&to, options);
    });
}

/// Loads something, and shows that it is loading, what went wrong or, with `show`, the result.
#[component]
pub fn Load<T, From, Loading, Show, View>(
    from: From,
    show: Show,
    /// What is loading, such as "the open codes".
    what: &'static str,
    /// Whether the whole page is loading.
    #[prop(optional)]
    page: bool,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    From: Fn() -> Loading + Copy + Send + 'static,
    Loading: Future<Output = Result<T, Problem>> + 'static,
    Show: Fn(T) -> View + Send + 'static,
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
    let frame = move |content: AnyView| match page {
        true => {
            view! { <main id="content" class="page" tabindex="-1"><h1>"Mimir"</h1>{content}</main> }
                .into_any()
        }
        false => content,
    };
    move || match result.get() {
        None => frame(
            view! { <p class="loading" role="status">{format!("Loading {what}…")}</p> }.into_any(),
        ),
        Some(Ok(value)) => show(value).into_any(),
        Some(Err(problem)) => {
            take_over();
            frame(
            view! {
                <section role="alert">
                    <h2>{format!("Could not load {what}")}</h2>
                    <p>{problem.message()}</p>
                    <button type="button" class="quiet" on:click=move |_| load()>"Try again"</button>
                </section>
            }
            .into_any(),
        )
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

    pub fn fail(self, why: String) {
        self.problem.set(Some(why));
    }

    pub fn problem(self) -> impl IntoView {
        move || {
            let text = self.problem.get()?;
            Some(view! { <p class="wrong" role="alert">{text}</p> })
        }
    }
}

/// Removes something once the player has pressed twice.
#[component]
pub fn Remove(
    #[prop(into)] what: String,
    #[prop(into)] to: String,
    request: impl Fn() -> std::pin::Pin<Box<dyn Future<Output = Result<(), Problem>>>> + 'static,
) -> impl IntoView {
    let open = expect_context::<Open>();
    let sure = RwSignal::new(false);
    let form = Sending::default();
    let navigate = use_navigate();
    let remove = move |_| {
        if !sure.get_untracked() {
            return sure.set(true);
        }
        let (request, navigate, to) = (request(), navigate.clone(), to.clone());
        let done = async move {
            request.await?;
            open.load().await
        };
        form.send(done, move |loaded| {
            // First, because this page has nothing to show afterwards.
            navigate(&to, Default::default());
            open.show(loaded);
        });
    };
    view! {
        <div class="doit">
            <button type="button" class="quiet" on:click=remove disabled=form.busy>
                {move || if sure.get() { "Yes, remove it".to_owned() } else { what.clone() }}
            </button>
        </div>
        {form.problem()}
    }
}

/// Says that nothing is at the address of a kill team, a place or the like, and leads to the rest.
#[component]
pub fn Missing(
    what: &'static str,
    /// Whether to lead to the kill teams instead of the galaxy.
    #[prop(optional)]
    teams: bool,
    /// Whether to lead to the stories.
    #[prop(optional)]
    stories: bool,
) -> impl IntoView {
    let open = expect_context::<Open>();
    Effect::new(move |_| open.set_title("Not found"));
    let (place, name) = match (teams, stories) {
        (true, _) => ("/teams", "Go to its kill teams"),
        (_, true) => ("/chronicle/stories", "Go to its stories"),
        _ => ("", "Go to the galaxy"),
    };
    let missing = match place {
        "" => format!("There is no such {what}."),
        _ => format!("This campaign has no such {what}."),
    };
    view! {
        <article>
            <h1>"Not found"</h1>
            <p class="lead">{missing}</p>
            <div class="doit"><A href=open.address(place) attr:class="button quiet">{name}</A></div>
        </article>
    }
}
