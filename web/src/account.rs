//! Signing in and out.

use crate::api;
use crate::components::{Screen, Sending, set_title};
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
        <div class="entry">
            <div class="poster">
                <svg viewBox="0 0 400 400" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
                    <line x1="70" y1="150" x2="190" y2="70" /><line x1="190" y1="70" x2="330" y2="120" />
                    <line x1="70" y1="150" x2="205" y2="190" /><line x1="330" y1="120" x2="205" y2="190" />
                    <line x1="205" y1="190" x2="350" y2="250" /><line x1="330" y1="120" x2="350" y2="250" />
                    <line x1="190" y1="70" x2="205" y2="-20" /><line x1="70" y1="150" x2="-20" y2="110" />
                    <line x1="350" y1="250" x2="430" y2="230" />
                    <circle cx="70" cy="150" r="15" /><circle class="open" cx="190" cy="70" r="10" />
                    <circle cx="330" cy="120" r="19" /><circle class="open" cx="350" cy="250" r="12" />
                    <circle cx="205" cy="190" r="26" />
                </svg>
                <h1>"Mimir"</h1>
            </div>
            <div class="part">
                <p>"Run your Kill Team campaign with friends: one map, everyone's battles and the story between them."</p>
                {problem.map(|problem| view! {
                    <p class="wrong" role="alert">{explain(problem)}</p>
                })}
                // Leaves the app, because the API leads on to Discord.
                <form method="post" action="/api/auth/discord">
                    <details open=about_code>
                        <summary>"I have an invite code"</summary>
                        <div class="field">
                            <label for="invite">"Invite code"</label>
                            <input id="invite" name="invite" aria-describedby="invite-hint" autocomplete="off" autocapitalize="off" spellcheck="false" />
                            <p id="invite-hint" class="hint">"You need one the first time. A friend who plays can send you one."</p>
                        </div>
                    </details>
                    <button type="submit" class="main">"Continue with Discord"</button>
                </form>
                <p class="hint">"Mimir sees your Discord name and ID, not your email address."</p>
            </div>
        </div>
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
            window().location().set_href("/").unwrap_or_default();
        });
    };
    view! {
        <Screen title="Account">
            <p>{format!("Signed in as {}, with Discord.", user.name)}</p>
            {form.problem()}
            <div class="actions">
                <button type="button" on:click=sign_out disabled=form.busy>"Sign out"</button>
            </div>
        </Screen>
    }
}
