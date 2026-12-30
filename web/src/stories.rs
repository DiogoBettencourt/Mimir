//! The codex: the stories that players write, their pages, and writing them.

use crate::api;
use crate::campaign::Open;
use crate::chronicle::{self, Place};
use crate::components::{A, Emblem, Load, Missing, Remove, Sending};
use crate::galaxy;
use crate::games;
use crate::pictures::{self, Pictures, Shown};
use crate::teams::full_name;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use shared::{
    ErrorCode, Holding, LONGEST_LORE, LONGEST_TITLE, LinkKind, LoreEdit, LoreEntry, LoreKind,
    LoreLink, LoreSummary, MOST_HOLDINGS, MOST_LINKS, User, Visibility,
};

/// What a link leads to, as far as it is still there.
struct Target {
    name: String,
    /// What it is, for the player to read.
    kind: &'static str,
    address: String,
    emblem: Option<(usize, String)>,
}

fn target(open: Open, link: &LoreLink) -> Option<Target> {
    let id = &link.id;
    let colour = |faction: &str| {
        open.faction(faction)
            .map(|(index, one)| (index, one.colour))
    };
    let (name, kind, page, emblem) = match link.kind {
        LinkKind::Faction => {
            let (_, faction) = open.faction(id)?;
            (faction.name, "Faction", "factions", colour(id))
        }
        LinkKind::Team => {
            let team = open.team(id)?;
            (team.name, "Kill team", "teams", colour(&team.faction_id))
        }
        LinkKind::Operative => {
            let people = open.operatives.get();
            let one = people.iter().find(|one| &one.id == id)?;
            let team = open.team(&one.team_id)?;
            let emblem = colour(&team.faction_id);
            (full_name(one), "Operative", "operatives", emblem)
        }
        LinkKind::Entry => {
            let lore = open.lore.get();
            let entry = lore.iter().find(|entry| &entry.id == id)?;
            (entry.title.clone(), entry.kind.label(), "stories", None)
        }
        LinkKind::Place => {
            let place = id.parse().ok()?;
            let name = galaxy::name_of(open, place);
            let kind = match place.planet {
                Some(_) => "Planet",
                None => "Star system",
            };
            (name, kind, "galaxy", None)
        }
    };
    Some(Target {
        name,
        kind,
        address: open.address(&format!("/{page}/{id}")),
        emblem,
    })
}

/// What a story is and who wrote it.
pub fn about(open: Open, entry: &LoreSummary) -> String {
    let hidden = match entry.visibility {
        Visibility::Public => "",
        Visibility::Private => ", private",
    };
    let author = open.player(&entry.author_id);
    format!("{}, by {author}{hidden}", entry.kind.label())
}

/// A story in a list, with who wrote it and how it begins.
fn row(open: Open, entry: &LoreSummary) -> impl IntoView + use<> {
    let address = open.address(&format!("/stories/{}", entry.id));
    let about = about(open, entry);
    let (title, opening) = (entry.title.clone(), entry.opening.clone());
    view! {
        <li>
            <A href=address attr:class="row">
                <span><b>{title}</b><small>{about}</small><small class="opening">{opening}</small></span>
            </A>
        </li>
    }
}

fn holder(open: Open, holding: &Holding) -> Option<Target> {
    let link = LoreLink {
        kind: holding.kind,
        id: holding.id.clone(),
    };
    target(open, &link)
}

/// Since when someone holds a relic.
fn since(open: Open, time: i64) -> String {
    match chronicle::game_until(open, time) {
        Some(game) => format!("Since {game}"),
        None => "From the start".to_owned(),
    }
}

/// The stories about something, on its page, and the way to write one.
#[component]
pub fn StoriesAbout(kind: LinkKind, #[prop(into)] id: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let write = open.address(&write_about(kind, &id));
    let link = LoreLink { kind, id };
    let rows = move || {
        let lore = open.lore.get();
        let about = lore.iter().filter(|entry| entry.links.contains(&link));
        about.map(|entry| row(open, entry)).collect_view()
    };
    view! {
        <h2>"Stories"</h2>
        <ul>{rows}</ul>
        <div class="doit"><A href=write attr:class="button quiet">"Write a story"</A></div>
    }
}

/// Where to write a story about something, inside the campaign.
pub fn write_about(kind: LinkKind, id: &str) -> String {
    format!("/write?{}={id}", word(kind))
}

/// The word for a kind of link in the address of the page to write on.
fn word(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Faction => "faction",
        LinkKind::Team => "team",
        LinkKind::Operative => "operative",
        LinkKind::Entry => "story",
        LinkKind::Place => "place",
    }
}

const LINKS: [LinkKind; 5] = [
    LinkKind::Faction,
    LinkKind::Team,
    LinkKind::Operative,
    LinkKind::Entry,
    LinkKind::Place,
];

/// Every story that the player may read, the latest first, or those that a search finds. Also those
/// without a place in the history.
#[component]
pub fn Codex() -> impl IntoView {
    let open = expect_context::<Open>();
    let query = use_query_map();
    let asked = Memo::new(move |_| {
        let search = query.with(|query| query.get("search"));
        search.unwrap_or_default().trim().to_owned()
    });
    let words = RwSignal::new(asked.get_untracked());
    Effect::new(move |_| words.set(asked.get()));
    let navigate = use_navigate();
    let search = move |event: SubmitEvent| {
        event.prevent_default();
        let words = String::from(js_sys::encode_uri_component(words.get_untracked().trim()));
        let query = match words.is_empty() {
            true => String::new(),
            false => format!("?search={words}"),
        };
        navigate(
            &open.address(&format!("/chronicle/stories{query}")),
            Default::default(),
        );
    };
    let none = move || open.lore.with(Vec::is_empty);
    let list = move || {
        let words = asked.get();
        if words.is_empty() {
            let lore = open.lore.get();
            let rows = lore.iter().map(|entry| row(open, entry)).collect_view();
            return view! { <ul>{rows}</ul> }.into_any();
        }
        let words = StoredValue::new(words);
        let show = move |found: Vec<LoreSummary>| {
            let rows: Vec<_> = found.iter().map(|entry| row(open, entry)).collect();
            view! {
                <p class="hint" role="status">{match rows.len() {
                    0 => "No story has all of these words.".to_owned(),
                    1 => "1 story found".to_owned(),
                    found => format!("{found} stories found"),
                }}</p>
                <ul>{rows}</ul>
                <div class="doit"><A href=open.address("/chronicle/stories") attr:class="button quiet">"Show all stories"</A></div>
            }
        };
        let from = move || api::search_lore(open.id(), words.get_value());
        view! { <Load what="the stories" from show /> }.into_any()
    };
    view! {
            {move || none().then(|| view! {
                <p class="lead">"Nobody has written anything yet. Start with a planet, a kill team or a rumour."</p>
            })}
            {move || (!none()).then(|| view! {
                <form class="search" role="search" on:submit=search.clone()>
                    <label class="unseen" for="search">"Search in titles and texts"</label>
                    <input id="search" type="search" maxlength="100" autocomplete="off" placeholder="Search in titles and texts" bind:value=words />
                    <button type="submit" class="quiet">"Search"</button>
                </form>
            })}
            <section>{list}</section>
    }
}

/// Loads the story in the address. Shows a page for one that is not there, or that the player may
/// not see, because the server does not tell these apart.
#[component]
fn Loaded<Show, View>(id: String, show: Show) -> impl IntoView
where
    Show: Fn(LoreEntry) -> View + Send + 'static,
    View: IntoView + 'static,
{
    let open = expect_context::<Open>();
    let id = StoredValue::new(id);
    let from = move || async move {
        match api::lore_entry(&open.id(), &id.get_value()).await {
            Ok(entry) => Ok(Some(entry)),
            Err(api::Problem::Refused(error)) if error.code == ErrorCode::NotFound => Ok(None),
            Err(problem) => Err(problem),
        }
    };
    let show = move |entry: Option<LoreEntry>| match entry {
        Some(entry) => show(entry).into_any(),
        None => view! { <Missing what="story" stories=true /> }.into_any(),
    };
    view! { <Load what="the story" from show /> }
}

#[component]
pub fn Story() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|params| params.get("story"))
            .unwrap_or_default()
    });
    move || view! { <Loaded id=id.get() show=|entry| view! { <Page entry /> } /> }
}

#[component]
fn Page(entry: LoreEntry) -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let title = entry.title.clone();
    Effect::new(move |_| open.set_title(&title));
    let readers = match (entry.visibility, &entry.shared_with_id) {
        (Visibility::Public, _) => "Everyone in the campaign".to_owned(),
        (_, None) => "Only you".to_owned(),
        (_, Some(_)) if entry.author_id != me => {
            format!("Only you and {}", open.player(&entry.author_id))
        }
        (_, Some(other)) => format!("Only you and {}", open.player(other)),
    };
    let links = entry.links.clone();
    let about = move || {
        let rows = links.iter().filter_map(|link| {
            let target = target(open, link)?;
            Some(view! {
                <li>
                    <A href=target.address attr:class="row">
                        {target.emblem.map(|emblem| view! { <Emblem of=Some(emblem) /> })}
                        <span><b>{target.name}</b><small>{target.kind}</small></span>
                    </A>
                </li>
            })
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <h2>"About"</h2><ul>{rows}</ul> })
    };
    let own = LoreLink {
        kind: LinkKind::Entry,
        id: entry.id.clone(),
    };
    let named = move || {
        let lore = open.lore.get();
        let rows = lore.iter().filter(|one| one.links.contains(&own));
        let rows: Vec<_> = rows.map(|one| row(open, one)).collect();
        (!rows.is_empty()).then(|| view! { <h2>"Stories that lead here"</h2><ul>{rows}</ul> })
    };
    let holders = entry.holders.clone();
    let held = move || {
        // The one who has it now comes first.
        let rows = holders.iter().rev().filter_map(|one| {
            let target = holder(open, one)?;
            let since = since(open, one.since);
            Some((target, since))
        });
        let rows = rows.enumerate().map(|(index, (target, since))| {
            let about = match index {
                0 => format!("Holds it now. {since}"),
                _ => since,
            };
            view! {
                <li>
                    <A href=target.address attr:class="row">
                        <Emblem of=target.emblem />
                        <span><b>{target.name}</b><small>{about}</small></span>
                    </A>
                </li>
            }
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <h2>"Who held it"</h2><ul>{rows}</ul> })
    };
    let place = entry.chronicle_at;
    let place = move || {
        let place = match chronicle::game_until(open, place?) {
            Some(game) => format!("After {game}"),
            None => "Before the first game".to_owned(),
        };
        Some(view! { <div class="broad"><dt>"In the chronicle"</dt><dd>{place}</dd></div> })
    };
    // The first picture leads the story, and the others follow it.
    let pictures = entry.pictures.iter().cloned().enumerate();
    let pictures = pictures.map(|(place, picture)| {
        view! { <Shown entry=entry.id.clone() picture place /> }.into_any()
    });
    let mut others: Vec<_> = pictures.collect();
    let first: Vec<_> = others.drain(..others.len().min(1)).collect();
    let id = entry.id.clone();
    let request = move || {
        let id = id.clone();
        Box::pin(async move { api::remove_lore(&open.id(), &id).await }) as _
    };
    view! {
        <article>
            <p class="kind">{entry.kind.label()}</p>
            <h1>{entry.title}</h1>
            {first}
            <p class="story written">{entry.body}</p>
            {others}
            <dl class="facts">
                {place}
                <div><dt>"Written by"</dt><dd>{open.player(&entry.author_id)}</dd></div>
                <div><dt>"Last changed"</dt><dd>{games::day(entry.updated_at)}</dd></div>
                <div><dt>"Read by"</dt><dd>{readers}</dd></div>
            </dl>
            <div class="doit">
                <A href=open.address(&format!("/write?edit={}", entry.id)) attr:class="button quiet">"Edit or write more"</A>
            </div>
            {held}
            {about}
            {named}
            <Remove what="Remove this story" to=open.address("/chronicle/stories") request />
        </article>
    }
}

/// Writes a story, or edits the one in the address.
#[component]
pub fn Write() -> impl IntoView {
    let open = expect_context::<Open>();
    let query = use_query_map().get_untracked();
    if let Some(id) = query.get("edit") {
        return view! { <Loaded id show=|entry| view! { <Form before=Some(entry) links=vec![] /> } /> }
            .into_any();
    }
    // Where the player came from.
    let links = LINKS.into_iter().filter_map(|kind| {
        let id = query.get(word(kind))?;
        let link = LoreLink { kind, id };
        untrack(|| target(open, &link)).map(|_| link)
    });
    view! { <Form before=None links=links.collect() /> }.into_any()
}

const EVERYONE: &str = "everyone";
const NOBODY: &str = "nobody";

#[component]
fn Form(before: Option<LoreEntry>, links: Vec<LoreLink>) -> impl IntoView {
    let open = expect_context::<Open>();
    let me = expect_context::<User>().id;
    let is_new = before.is_none();
    let heading = if is_new {
        "Write a story"
    } else {
        "Edit the story"
    };
    Effect::new(move |_| open.set_title(heading));
    // What is saved already, so that another try does not add it twice.
    let saved = StoredValue::new(before.as_ref().map(|one| (one.id.clone(), one.updated_at)));
    let author = before.as_ref().map_or(&me, |one| &one.author_id).clone();
    let is_author = author == me;
    let chosen = before.as_ref().map(|one| pictures::chosen(open, one));
    let pictures = RwSignal::new(chosen.unwrap_or_default());
    let start = match before {
        Some(one) => LoreEdit {
            kind: one.kind,
            title: one.title,
            body: one.body,
            visibility: one.visibility,
            shared_with_id: one.shared_with_id,
            links: one.links,
            chronicle_at: one.chronicle_at,
            holders: one.holders,
            pictures: vec![],
            seen_at: None,
        },
        None => LoreEdit {
            kind: match links.first().map(|link| link.kind) {
                Some(LinkKind::Place) => LoreKind::Planet,
                Some(LinkKind::Faction) => LoreKind::Faction,
                Some(LinkKind::Team) => LoreKind::Team,
                Some(LinkKind::Operative) => LoreKind::Operative,
                Some(LinkKind::Entry) | None => LoreKind::Story,
            },
            title: String::new(),
            body: String::new(),
            visibility: Visibility::Public,
            shared_with_id: None,
            // What is about a planet or the like describes it, and does not have to happen.
            chronicle_at: links.is_empty().then(|| chronicle::latest(open)),
            holders: vec![],
            pictures: vec![],
            links,
            seen_at: None,
        },
    };
    let place = LoreKind::ALL.iter().position(|kind| *kind == start.kind);
    let kind = RwSignal::new(place.unwrap_or_default().to_string());
    let title = RwSignal::new(start.title);
    let body = RwSignal::new(start.body);
    let links = RwSignal::new(start.links);
    let at = RwSignal::new(start.chronicle_at);
    let holders = RwSignal::new(start.holders);
    let relic = LoreKind::ALL
        .iter()
        .position(|kind| *kind == LoreKind::Relic);
    let relic = relic.unwrap_or_default().to_string();
    let is_relic = Memo::new(move |_| kind.with(|kind| *kind == relic));
    let readers = RwSignal::new(match (start.visibility, start.shared_with_id) {
        (Visibility::Public, _) => EVERYONE.to_owned(),
        (Visibility::Private, None) => NOBODY.to_owned(),
        (Visibility::Private, Some(other)) => other,
    });

    let adding = Sending::default();
    let form = Sending::default();
    let navigate = use_navigate();
    let save = move |event: SubmitEvent| {
        event.prevent_default();
        let navigate = navigate.clone();
        let before = saved.get_value();
        let (visibility, shared_with_id) = match readers.get_untracked() {
            all if all == EVERYONE => (Visibility::Public, None),
            none if none == NOBODY => (Visibility::Private, None),
            other => (Visibility::Private, Some(other)),
        };
        let place: usize = kind.get_untracked().parse().unwrap_or_default();
        let edit = LoreEdit {
            kind: LoreKind::ALL[place.min(LoreKind::ALL.len() - 1)],
            title: title.get_untracked(),
            body: body.get_untracked(),
            visibility,
            shared_with_id,
            links: links.get_untracked(),
            chronicle_at: at.get_untracked(),
            holders: holders.get_untracked(),
            pictures: pictures.with_untracked(|all| {
                let all = all.iter().map(|one| one.picture.clone());
                all.collect()
            }),
            seen_at: before.as_ref().map(|(_, seen_at)| *seen_at),
        };
        let done = async move {
            let id = match before {
                Some((id, _)) => {
                    api::edit_lore(&open.id(), &id, &edit).await?;
                    id
                }
                None => {
                    let entry = api::add_lore(&open.id(), &edit).await?;
                    saved.try_set_value(Some((entry.id.clone(), entry.updated_at)));
                    entry.id
                }
            };
            Ok((id, open.load().await?))
        };
        form.send(done, move |(id, loaded)| {
            open.show(loaded);
            navigate(&open.address(&format!("/stories/{id}")), Default::default());
        });
    };
    let kinds = LoreKind::ALL.into_iter().enumerate();
    let kinds = kinds
        .map(|(place, kind)| view! { <option value=place.to_string()>{kind.label()}</option> })
        .collect_view();
    view! {
        <article>
            <h1>{heading}</h1>
            <form on:submit=save>
                <div class="field">
                    <label for="title">"Title"</label>
                    <input id="title" required maxlength=LONGEST_TITLE.to_string() autocomplete="off" bind:value=title />
                </div>
                <div class="field">
                    <label for="kind">"What kind of story is it?"</label>
                    <select id="kind" bind:value=kind>{kinds}</select>
                </div>
                <div class="field">
                    <label for="body">"Text"</label>
                    <textarea id="body" required rows="14" maxlength=LONGEST_LORE.to_string() bind:value=body></textarea>
                </div>
                <Pictures pictures adding />
                <div class="field">
                    <label for="place">"Where does it stand in the chronicle?"</label>
                    <Place id="place" at nowhere="It is not in the chronicle" />
                </div>
                <Show when=move || is_relic.get()><Holders holders /></Show>
                <Links links own=saved.with_value(|saved| saved.as_ref().map(|(id, _)| id.clone())) />
                {match is_author {
                    true => view! { <Readers readers me /> }.into_any(),
                    false => view! {
                        <p class="hint">{format!("{} wrote this, and decides who can read it.", open.player(&author))}</p>
                    }.into_any(),
                }}
                {form.problem()}
                <button type="submit" class="main" disabled=move || form.busy.get() || adding.busy.get()>{if is_new { "Save this story" } else { "Save" }}</button>
            </form>
        </article>
    }
}

/// Chooses who can read a story.
#[component]
fn Readers(readers: RwSignal<String>, me: String) -> impl IntoView {
    let open = expect_context::<Open>();
    let choice = move |value: String, name: String| {
        let is_it = {
            let value = value.clone();
            move || readers.with(|readers| *readers == value)
        };
        view! {
            <label class="choice">
                <input type="radio" name="readers" prop:checked=is_it on:change=move |_| readers.set(value.clone()) />
                <span>{name}</span>
            </label>
        }
    };
    let players = open.details.get_untracked().players;
    let others = players.into_iter().filter(|player| player.id != me);
    let others = others.map(|player| choice(player.id, format!("Only you and {}", player.name)));
    view! {
        <fieldset>
            <legend>"Who can read it?"</legend>
            {choice(EVERYONE.to_owned(), "Everyone in the campaign".to_owned())}
            {choice(NOBODY.to_owned(), "Only you".to_owned())}
            {others.collect_view()}
        </fieldset>
    }
}

/// The kinds of what can hold a relic.
const HOLDERS: [LinkKind; 3] = [LinkKind::Team, LinkKind::Operative, LinkKind::Faction];

/// Writes down who held a relic, and since when.
#[component]
fn Holders(holders: RwSignal<Vec<Holding>>) -> impl IntoView {
    let open = expect_context::<Open>();
    let rows = move || {
        let all = holders.get();
        let rows = all.into_iter().enumerate().filter_map(|(index, one)| {
            let target = holder(open, &one)?;
            let label = format!("Remove {} from those who held it", target.name);
            let remove = move |_| {
                holders.update(|all| {
                    all.remove(index);
                })
            };
            Some(view! {
                <li>
                    <span class="grow">{target.name}<small>{since(open, one.since)}</small></span>
                    <button type="button" class="quiet" aria-label=label on:click=remove>"Remove"</button>
                </li>
            })
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <ul class="rows links">{rows}</ul> })
    };
    let picked = RwSignal::new(String::new());
    let from = RwSignal::new(Some(chronicle::latest(open)));
    let add = move |_| {
        if let Some(LoreLink { kind, id }) = picked.with_untracked(|value| parse(value)) {
            let since = from.get_untracked().unwrap_or_default();
            holders.update(|all| {
                all.push(Holding { kind, id, since });
                all.sort_by_key(|one| one.since);
            });
        }
        picked.set(String::new());
    };
    let full = move || holders.with(Vec::len) >= MOST_HOLDINGS;
    view! {
        <div class="field">
            <label for="holder">"Who held it?"</label>
            {rows}
            <select id="holder" bind:value=picked disabled=full>
                <option value="">"Choose one"</option>
                {move || choices(open, &HOLDERS, |_| true)}
            </select>
            <label for="since">"Since when?"</label>
            <div class="search">
                <Place id="since" at=from />
                <button type="button" class="quiet" aria-label="Add who held it" on:click=add
                    disabled=move || full() || picked.with(String::is_empty)>"Add"</button>
            </div>
        </div>
    }
}

/// What a value of [`choices`] stands for.
fn parse(value: &str) -> Option<LoreLink> {
    let (kind, id) = value.split_once('.')?;
    let kind = LINKS.into_iter().find(|one| word(*one) == kind)?;
    let id = id.to_owned();
    Some(LoreLink { kind, id })
}

/// Everything of some kinds in the campaign that `which` picks, to choose from. The values say the
/// kind and the ID.
fn choices(open: Open, kinds: &[LinkKind], which: impl Fn(&LoreLink) -> bool) -> AnyView {
    kinds
        .iter()
        .map(|&kind| {
            let ids: Vec<String> = match kind {
                LinkKind::Faction => open
                    .details
                    .with(|details| details.factions.iter().map(|one| one.id.clone()).collect()),
                LinkKind::Team => open
                    .teams
                    .with(|teams| teams.iter().map(|one| one.id.clone()).collect()),
                LinkKind::Operative => open
                    .operatives
                    .with(|people| people.iter().map(|one| one.id.clone()).collect()),
                LinkKind::Entry => open
                    .lore
                    .with(|lore| lore.iter().map(|one| one.id.clone()).collect()),
                LinkKind::Place => {
                    let places = galaxy::known_places(open).into_iter();
                    places.map(|place| place.to_string()).collect()
                }
            };
            let options = ids.into_iter().filter_map(|id| {
                let link = LoreLink { kind, id };
                if !which(&link) {
                    return None;
                }
                let name = target(open, &link)?.name;
                Some(view! { <option value=format!("{}.{}", word(kind), link.id)>{name}</option> })
            });
            let options: Vec<_> = options.collect();
            let label = match kind {
                LinkKind::Faction => "Factions",
                LinkKind::Team => "Kill teams",
                LinkKind::Operative => "Operatives",
                LinkKind::Entry => "Other stories",
                LinkKind::Place => "Star systems and planets",
            };
            (!options.is_empty()).then(|| view! { <optgroup label=label>{options}</optgroup> })
        })
        .collect_view()
        .into_any()
}

/// Chooses what a story is about.
#[component]
fn Links(links: RwSignal<Vec<LoreLink>>, own: Option<String>) -> impl IntoView {
    let open = expect_context::<Open>();
    let chosen = move || {
        let links_now = links.get();
        let rows = links_now.into_iter().filter_map(|link| {
            let target = target(open, &link)?;
            let label = format!("Remove the link to {}", target.name);
            let remove = move |_| links.update(|links| links.retain(|one| *one != link));
            Some(view! {
                <li>
                    <span class="grow">{target.name}<small>{target.kind}</small></span>
                    <button type="button" class="quiet" aria-label=label on:click=remove>"Remove"</button>
                </li>
            })
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <ul class="rows links">{rows}</ul> })
    };
    // Everything that it can still lead to.
    let own = own.map(|id| LoreLink {
        kind: LinkKind::Entry,
        id,
    });
    let choices = move || {
        choices(open, &LINKS, |link| {
            own.as_ref() != Some(link) && links.with(|links| !links.contains(link))
        })
    };
    let picked = RwSignal::new(String::new());
    let add = move |_| {
        if let Some(link) = picked.with_untracked(|value| parse(value)) {
            links.update(|links| links.push(link));
        }
        picked.set(String::new());
    };
    let full = move || links.with(Vec::len) >= MOST_LINKS;
    view! {
        <div class="field">
            <label for="link">"What does it link to?"</label>
            {chosen}
            <div class="search">
                <select id="link" bind:value=picked disabled=full aria-describedby="link-hint">
                    <option value="">"Choose one"</option>
                    {choices}
                </select>
                <button type="button" class="quiet" on:click=add disabled=move || full() || picked.with(String::is_empty)>"Add"</button>
            </div>
            <p class="hint" id="link-hint">"It then shows on their pages too. A story does not need any links."</p>
        </div>
    }
}
