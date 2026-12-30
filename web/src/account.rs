//! Signing in and out.

use crate::BASE;
use crate::api;
use crate::components::{Initial, Screen, Sending, set_title};
use crate::front::{Backdrop, unknown};
use crate::page::forget_page;
use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use shared::{SignInProblem, User};

#[component]
pub fn SignIn() -> impl IntoView {
    set_title("Sign in");
    // The API leads back here with a problem in the address.
    let problem = use_query_map()
        .with_untracked(|query| query.get("problem"))
        .and_then(|code| SignInProblem::from_code(&code));
    let about_code = matches!(
        problem,
        Some(SignInProblem::InviteNeeded | SignInProblem::InviteRefused)
    );
    view! {
        <Backdrop planets=vec![unknown()] shown=0 />
        <main id="content" class="entry" tabindex="-1">
            <h1>"Mimir"</h1>
                <p class="lead">"Play Kill Team at your table. The war goes on here."</p>
                {problem.map(|problem| view! {
                    <p class="wrong" role="alert">{explain(problem)}</p>
                })}
                // Leaves the app, because the API leads on to Discord.
                <form method="post" action="/api/auth/discord">
                    <button type="submit" class="main">"Continue with Discord"</button>
                    <details open=about_code>
                        <summary>"I have an invite code"</summary>
                        <div class="field">
                            <label for="invite">"Invite code"</label>
                            <input id="invite" name="invite" aria-describedby="invite-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
                            <p id="invite-hint" class="hint">"You need one the first time. A friend who plays can send you one."</p>
                        </div>
                    </details>
                </form>
                <p class="hint">"Mimir sees your Discord name and ID, not your email address."</p>
        </main>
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
pub fn Account() -> impl IntoView {
    let user = expect_context::<User>();
    let form = Sending::default();
    let sign_out = move |_| {
        form.send(api::sign_out(), |()| {
            // Starts again, so that nothing of the player stays behind.
            forget_page();
            window()
                .location()
                .set_href(&format!("{BASE}/"))
                .unwrap_or_default();
        });
    };
    view! {
        <Screen title="Account">
            <div class="who">
                <Initial name=user.name.clone() />
                <p>{format!("Signed in as {}, with Discord.", user.name)}</p>
            </div>
            {form.problem()}
            <div class="doit">
                <button type="button" class="quiet" on:click=sign_out disabled=form.busy>"Sign out"</button>
            </div>
        </Screen>
    }
}
