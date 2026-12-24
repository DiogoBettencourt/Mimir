use crate::api::{self, Problem};
use crate::campaigns::Campaigns;
use crate::components::{Empty, Load, Screen};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_query_map;
use shared::{Health, SignInProblem, User};

#[component]
pub fn SignIn() -> impl IntoView {
    // The API leads back here with a problem in the address.
    let problem = use_query_map()
        .with_untracked(|query| query.get("problem"))
        .and_then(|code| SignInProblem::from_code(&code));
    view! {
        <Screen title="Sign in">
            {problem.map(|problem| view! {
                <section class="panel problem" role="alert">
                    <h2>"You are not signed in"</h2>
                    <p>{explain(problem)}</p>
                </section>
            })}
            // Leaves the app, because the API leads on to Discord.
            <form class="panel" method="post" action="/api/auth/discord">
                <p>"Mimir knows you by your Discord account. It sees your name and ID there, but not your email address."</p>
                <label for="invite">"Invite code"</label>
                <input id="invite" name="invite" aria-describedby="invite-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
                <p id="invite-hint" class="hint">"Only needed the first time. Any player can give you one."</p>
                <button type="submit">"Sign in with Discord"</button>
            </form>
        </Screen>
    }
}

fn explain(problem: SignInProblem) -> &'static str {
    match problem {
        SignInProblem::Cancelled => "You cancelled on Discord's page.",
        SignInProblem::Expired => "That took too long, or it began in another browser. Try again.",
        SignInProblem::InviteNeeded => {
            "There is no account for you yet. Enter an invite code to create one."
        }
        SignInProblem::InviteRefused => {
            "This invite code does not work. It may be mistyped, used or expired."
        }
        SignInProblem::TooManyGuesses => {
            "You have tried too many invite codes. Wait an hour, then try again."
        }
        SignInProblem::Failed => "Something went wrong between Mimir and Discord. Try again.",
    }
}

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <Screen title="Terminal">
            <Campaigns />
            <Load what="the server's state" from=health show=connected />
            <section class="panel">
                <h2>"New players"</h2>
                <p>"They need an invite code to create an account."</p>
                <A href="/invites" attr:class="button">"Invite a player"</A>
            </section>
            <Account />
        </Screen>
    }
}

async fn health() -> Result<Health, Problem> {
    api::get("health").await
}

fn connected(_: Health) -> impl IntoView {
    view! {
        <section class="panel">
            <h2>"Server"</h2>
            <p>"Connected."</p>
        </section>
    }
}

#[component]
fn Account() -> impl IntoView {
    let user = expect_context::<User>();
    let problem = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let sign_out = move |_| {
        busy.set(true);
        spawn_local(async move {
            match api::sign_out().await {
                // Starts again, so that nothing of the player stays behind.
                Ok(()) => window().location().set_href("/").unwrap_or_default(),
                Err(error) => {
                    problem.set(Some(error.message()));
                    busy.set(false);
                }
            }
        });
    };
    view! {
        <section class="panel">
            <h2>"Account"</h2>
            <p>{format!("Signed in as {}.", user.name)}</p>
            {move || problem.get().map(|text| view! { <p class="wrong" role="alert">{text}</p> })}
            <button type="button" on:click=sign_out disabled=busy>"Sign out"</button>
        </section>
    }
}

#[component]
pub fn Map() -> impl IntoView {
    view! {
        <Screen title="Map">
            <Empty title="No star map yet" text="The 3D map will appear here. Until then, each campaign's screen lists its systems and planets." />
        </Screen>
    }
}

#[component]
pub fn Codex() -> impl IntoView {
    view! {
        <Screen title="Codex">
            <Empty title="No entries" text="Your campaigns' lore will appear here." />
        </Screen>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <Screen title="Not found">
            <Empty title="Nothing here" text="There is no screen at this address.">
                <A href="/">"Go to the terminal"</A>
            </Empty>
        </Screen>
    }
}
