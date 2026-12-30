//! The pictures of a story: adding them to it, and showing them. Also adding the icon of a faction.

use crate::api::{self, Problem};
use crate::campaign::Open;
use crate::components::Sending;
use leptos::html;
use leptos::prelude::*;
use shared::{
    ApiError, ErrorCode, ICON_SIDE, LARGEST_PICTURE, LONGEST_CAPTION, LoreEntry, MOST_PICTURES,
    PICTURE_SIDE, Picture,
};
use wasm_bindgen::prelude::*;
use web_sys::{Blob, File, Url};

#[wasm_bindgen]
extern "C" {
    /// In index.html.
    #[wasm_bindgen(js_name = shrinkPicture, catch)]
    async fn shrink(file: &File, side: u32, largest: usize, icon: bool)
    -> Result<JsValue, JsValue>;
}

/// A picture of the story that a player writes.
#[derive(Clone)]
pub struct Chosen {
    pub picture: Picture,
    /// Where the browser finds it.
    pub address: String,
}

fn address(open: Open, entry: &str, picture: &str) -> String {
    let campaign = open.id();
    format!("/api/campaigns/{campaign}/lore/{entry}/pictures/{picture}")
}

/// The pictures that a story has already.
pub fn chosen(open: Open, entry: &LoreEntry) -> Vec<Chosen> {
    let pictures = entry.pictures.iter().map(|picture| Chosen {
        picture: picture.clone(),
        address: address(open, &entry.id, &picture.id),
    });
    pictures.collect()
}

/// Makes a file smaller and sends it. The story does not have the picture before it is saved.
async fn add(campaign: &str, file: &File) -> Result<Chosen, Problem> {
    send(campaign, file, PICTURE_SIDE, false).await
}

/// Makes a small square of a file and sends it. The faction does not have it before it is saved.
pub async fn add_icon(campaign: &str, file: &File) -> Result<Chosen, Problem> {
    send(campaign, file, ICON_SIDE, true).await
}

async fn send(campaign: &str, file: &File, side: u32, icon: bool) -> Result<Chosen, Problem> {
    let small = shrink(file, side, LARGEST_PICTURE, icon).await;
    let small: Blob = small
        .map_err(|_| {
            Problem::Refused(ApiError {
                code: ErrorCode::Invalid,
                message: format!(
                    "“{}” is not a picture that this browser can open.",
                    file.name()
                ),
            })
        })?
        .unchecked_into();
    let picture = api::add_picture(campaign, &small).await?;
    // Until then, only this page has it.
    let address = Url::create_object_url_with_blob(&small).unwrap_or_default();
    Ok(Chosen { picture, address })
}

/// Chooses the pictures of a story.
#[component]
pub fn Pictures(pictures: RwSignal<Vec<Chosen>>, adding: Sending) -> impl IntoView {
    let open = expect_context::<Open>();
    let input = NodeRef::<html::Input>::new();
    on_cleanup(move || {
        for one in pictures.try_get_untracked().unwrap_or_default() {
            let _ = Url::revoke_object_url(&one.address);
        }
    });
    let choose = move |_| {
        let Some(input) = input.get_untracked() else {
            return;
        };
        let files = input.files();
        let files = files.iter().flat_map(|files| {
            let files = (0..files.length()).map(|index| files.get(index));
            files.collect::<Vec<_>>()
        });
        let files: Vec<File> = files.flatten().collect();
        // So that choosing the same file again counts as a choice.
        input.set_value("");
        let request = async move {
            for file in files {
                if pictures.try_with_untracked(Vec::len).unwrap_or_default() >= MOST_PICTURES {
                    let message = format!("A story can have at most {MOST_PICTURES} pictures.");
                    let code = ErrorCode::Invalid;
                    return Err(Problem::Refused(ApiError { code, message }));
                }
                let one = add(&open.id(), &file).await?;
                pictures.try_update(|pictures| pictures.push(one));
            }
            Ok(())
        };
        adding.send(request, |()| ());
    };
    let is_full = move || pictures.with(Vec::len) >= MOST_PICTURES;
    let row = move |one: Chosen| {
        let id = StoredValue::new(one.picture.id);
        // Counts from 1.
        let place = move || {
            pictures.with(|all| {
                let place = all.iter().position(|one| one.picture.id == id.get_value());
                place.unwrap_or_default() + 1
            })
        };
        let write = move |event| {
            let about = event_target_value(&event);
            pictures.update_untracked(|all| {
                let one = all.iter_mut().find(|one| one.picture.id == id.get_value());
                if let Some(one) = one {
                    one.picture.about = about;
                }
            });
        };
        let remove =
            move |_| pictures.update(|all| all.retain(|one| one.picture.id != id.get_value()));
        view! {
            <li>
                <img src=one.address alt="" />
                <input class="grow" maxlength=LONGEST_CAPTION.to_string() autocomplete="off" placeholder="What does it show?"
                    aria-label=move || format!("What picture {} shows", place()) prop:value=one.picture.about on:input=write />
                <button type="button" class="quiet" aria-label=move || format!("Remove picture {}", place()) on:click=remove>"Remove"</button>
            </li>
        }
    };
    view! {
        <div class="field">
            <ul class="rows chosen-pictures">
                <For each=move || pictures.get() key=|one| one.picture.id.clone() children=row />
            </ul>
            <Show when=move || !is_full()>
                <div>
                    <label class="button quiet" class:busy=adding.busy>
                        {move || if adding.busy.get() { "Adding…" } else { "Add pictures" }}
                        <input class="unseen" type="file" accept="image/*" multiple disabled=adding.busy node_ref=input on:change=choose />
                    </label>
                </div>
            </Show>
            {adding.problem()}
        </div>
    }
}

/// One picture on the page of a story, with room for it from the start.
#[component]
pub fn Shown(entry: String, picture: Picture, place: usize) -> impl IntoView {
    let open = expect_context::<Open>();
    let Picture {
        id,
        about,
        width,
        height,
    } = picture;
    let ratio = f64::from(width) / f64::from(height.max(1));
    let is_named = !about.is_empty();
    let alt = match is_named {
        true => about.clone(),
        false => format!("Picture {}", place + 1),
    };
    // The ones further down only load when someone gets there.
    let loading = if place == 0 { "eager" } else { "lazy" };
    view! {
        <figure style:--ratio=ratio.to_string()>
            <img loading=loading decoding="async" width=width.to_string() height=height.to_string() alt=alt src=address(open, &entry, &id) />
            {is_named.then(|| view! { <figcaption aria-hidden="true">{about}</figcaption> })}
        </figure>
    }
}
