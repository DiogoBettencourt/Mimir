//! Requests to the API.

use ::galaxy::war::{Deed, Entry, NewEntry};
use gloo_net::http::{Request, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use shared::{
    ApiError, Battle, BattleReport, Campaign, CampaignDetails, CampaignEdit, ErrorCode, Faction,
    FactionEdit, GamePlan, JoinRequest, Joined, LibraryChange, LoreEdit, LoreEntry, LoreSummary,
    Mission, MissionChoice, MissionSummary, NewInvite, NewSheet, NewWar, OpenInvite, Operative,
    OperativeEdit, Picture, PlayedMission, Sheet, SheetChoice, SheetDetails, SheetEdit,
    SheetSummary, Team, TeamEdit, Terrain, User, VersionSummary, WarDetails, WarEdit,
};

/// Why a request has no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The API answered with an error.
    Refused(ApiError),
    /// There was no answer, or one that did not come from the API.
    NoAnswer,
}

impl Problem {
    /// For the player to read.
    pub fn message(&self) -> String {
        match self {
            Self::Refused(error) => error.message.clone(),
            Self::NoAnswer => {
                "The server did not answer. Check your connection and try again.".to_owned()
            }
        }
    }
}

/// Loads something from an address under `/api/`.
pub async fn get<T: DeserializeOwned>(address: &str) -> Result<T, Problem> {
    read(Request::get(&format!("/api/{address}")).build()).await
}

async fn read<T: DeserializeOwned>(
    request: Result<Request, gloo_net::Error>,
) -> Result<T, Problem> {
    let response = send(request).await?;
    response.json().await.map_err(|_| Problem::NoAnswer)
}

async fn send(request: Result<Request, gloo_net::Error>) -> Result<Response, Problem> {
    let request = request.map_err(|_| Problem::NoAnswer)?;
    let response = request.send().await.map_err(|_| Problem::NoAnswer)?;
    if response.ok() {
        return Ok(response);
    }
    let error = response.json().await.map_err(|_| Problem::NoAnswer)?;
    Err(Problem::Refused(error))
}

/// The account of the player, or `None` if nobody is signed in.
pub async fn account() -> Result<Option<User>, Problem> {
    match get("me").await {
        Ok(user) => Ok(Some(user)),
        Err(Problem::Refused(error)) if error.code == ErrorCode::SignedOut => Ok(None),
        Err(problem) => Err(problem),
    }
}

pub async fn sign_out() -> Result<(), Problem> {
    send(Request::post("/api/auth/sign-out").build())
        .await
        .map(|_| ())
}

/// The Wars of the player, with their players and campaigns.
pub async fn wars() -> Result<Vec<WarDetails>, Problem> {
    get("wars").await
}

pub async fn war(id: String) -> Result<WarDetails, Problem> {
    get(&format!("wars/{id}")).await
}

/// Starts a War, and gives its first campaign.
pub async fn create_war(war: &NewWar) -> Result<Campaign, Problem> {
    read(Request::post("/api/wars").json(war)).await
}

pub async fn rename_war(id: &str, name: String) -> Result<(), Problem> {
    send(Request::patch(&format!("/api/wars/{id}")).json(&WarEdit { name }))
        .await
        .map(|_| ())
}

/// The invite codes of a War that still work, without the codes themselves.
pub async fn invites(war: String) -> Result<Vec<OpenInvite>, Problem> {
    get(&format!("wars/{war}/invites")).await
}

pub async fn create_invite(war: &str) -> Result<NewInvite, Problem> {
    read(Request::post(&format!("/api/wars/{war}/invites")).build()).await
}

pub async fn cancel_invite(war: &str, id: &str) -> Result<(), Problem> {
    send(Request::delete(&format!("/api/wars/{war}/invites/{id}")).build())
        .await
        .map(|_| ())
}

pub async fn campaign(id: String) -> Result<CampaignDetails, Problem> {
    get(&format!("campaigns/{id}")).await
}

/// Has the player take part in a campaign of one of their Wars.
pub async fn join_campaign(id: &str) -> Result<(), Problem> {
    send(Request::post(&format!("/api/campaigns/{id}/join")).build())
        .await
        .map(|_| ())
}

pub async fn edit_campaign(id: &str, edit: &CampaignEdit) -> Result<(), Problem> {
    send(Request::patch(&format!("/api/campaigns/{id}")).json(edit))
        .await
        .map(|_| ())
}

pub async fn join(code: &str) -> Result<Joined, Problem> {
    let code = code.to_owned();
    read(Request::post("/api/join").json(&JoinRequest { code })).await
}

/// Plans the next game of two players, or changes their plan.
pub async fn plan_game(campaign: &str, plan: &GamePlan) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/next-games");
    send(Request::put(&address).json(plan)).await.map(|_| ())
}

pub async fn call_off_game(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/next-games/{id}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// Reports a game that was played.
pub async fn report_battle(campaign: &str, report: &BattleReport) -> Result<Battle, Problem> {
    read(Request::post(&format!("/api/campaigns/{campaign}/battles")).json(report)).await
}

fn battle(campaign: &str, id: &str) -> String {
    format!("/api/campaigns/{campaign}/battles/{id}")
}

pub async fn correct_battle(
    campaign: &str,
    id: &str,
    report: &BattleReport,
) -> Result<(), Problem> {
    let request = Request::put(&battle(campaign, id)).json(report);
    send(request).await.map(|_| ())
}

pub async fn withdraw_battle(campaign: &str, id: &str) -> Result<(), Problem> {
    let request = Request::delete(&battle(campaign, id)).build();
    send(request).await.map(|_| ())
}

/// The mission that a game was played with, as it was then.
pub async fn played_mission(campaign: &str, id: &str) -> Result<PlayedMission, Problem> {
    get(&format!("campaigns/{campaign}/battles/{id}/mission")).await
}

/// Confirms a report as the player saw it.
pub async fn confirm_battle(campaign: &str, seen: &Battle) -> Result<(), Problem> {
    let address = format!("{}/confirmation", battle(campaign, &seen.id));
    send(Request::put(&address).json(seen)).await.map(|_| ())
}

pub async fn unconfirm_battle(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("{}/confirmation", battle(campaign, id));
    send(Request::delete(&address).build()).await.map(|_| ())
}

pub async fn add_faction(campaign: &str, faction: &FactionEdit) -> Result<Faction, Problem> {
    let address = format!("/api/campaigns/{campaign}/factions");
    read(Request::post(&address).json(faction)).await
}

pub async fn edit_faction(campaign: &str, id: &str, faction: &FactionEdit) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/factions/{id}");
    send(Request::put(&address).json(faction)).await.map(|_| ())
}

pub async fn remove_faction(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/factions/{id}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

pub async fn add_team(campaign: &str, team: &TeamEdit) -> Result<Team, Problem> {
    read(Request::post(&format!("/api/campaigns/{campaign}/teams")).json(team)).await
}

pub async fn edit_team(campaign: &str, id: &str, team: &TeamEdit) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/teams/{id}");
    send(Request::put(&address).json(team)).await.map(|_| ())
}

pub async fn remove_team(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/teams/{id}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// Adds an operative to a kill team.
pub async fn add_operative(
    campaign: &str,
    team: &str,
    operative: &OperativeEdit,
) -> Result<Operative, Problem> {
    let address = format!("/api/campaigns/{campaign}/teams/{team}/operatives");
    read(Request::post(&address).json(operative)).await
}

pub async fn edit_operative(
    campaign: &str,
    id: &str,
    operative: &OperativeEdit,
) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/operatives/{id}");
    send(Request::put(&address).json(operative))
        .await
        .map(|_| ())
}

pub async fn remove_operative(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/operatives/{id}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// Has a kill team use a sheet, or a new one that starts from its operatives.
pub async fn choose_sheet(
    campaign: &str,
    team: &str,
    sheet_id: Option<String>,
) -> Result<Sheet, Problem> {
    let address = format!("/api/campaigns/{campaign}/teams/{team}/sheet");
    read(Request::put(&address).json(&SheetChoice { sheet_id })).await
}

pub async fn leave_sheet(campaign: &str, team: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/teams/{team}/sheet");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// The sheets that the player may see, with their own removed ones.
pub async fn sheets() -> Result<Vec<SheetSummary>, Problem> {
    get("sheets").await
}

pub async fn sheet(id: String) -> Result<SheetDetails, Problem> {
    get(&format!("sheets/{id}")).await
}

pub async fn add_sheet(sheet: &NewSheet) -> Result<Sheet, Problem> {
    read(Request::post("/api/sheets").json(sheet)).await
}

/// Saves a whole sheet, unless it was changed since the revision in the edit.
pub async fn edit_sheet(id: &str, edit: &SheetEdit) -> Result<Sheet, Problem> {
    read(Request::put(&format!("/api/sheets/{id}")).json(edit)).await
}

pub async fn remove_sheet(id: &str) -> Result<(), Problem> {
    send(Request::delete(&format!("/api/sheets/{id}")).build())
        .await
        .map(|_| ())
}

pub async fn restore_sheet(id: &str) -> Result<(), Problem> {
    send(Request::post(&format!("/api/sheets/{id}/restore")).build())
        .await
        .map(|_| ())
}

pub async fn sheet_versions(id: &str) -> Result<Vec<VersionSummary>, Problem> {
    get(&format!("sheets/{id}/versions")).await
}

/// Makes a sheet as it was in an earlier version.
pub async fn go_back(id: &str, revision: u32) -> Result<Sheet, Problem> {
    let address = format!("/api/sheets/{id}/versions/{revision}/restore");
    read(Request::post(&address).build()).await
}

/// What players did in the galaxy.
pub async fn galaxy(campaign: String) -> Result<Vec<Entry>, Problem> {
    get(&format!("campaigns/{campaign}/galaxy")).await
}

/// Does something in the galaxy, if nothing happened there since the last entry that is known.
pub async fn add_to_galaxy(campaign: &str, known: u32, deed: Deed) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/galaxy");
    let entry = NewEntry { known, deed };
    send(Request::post(&address).json(&entry)).await.map(|_| ())
}

pub async fn take_back(campaign: &str, number: u32) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/galaxy/{number}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// The stories of a campaign that the player may read, without the whole texts.
pub async fn lore(campaign: String) -> Result<Vec<LoreSummary>, Problem> {
    get(&format!("campaigns/{campaign}/lore")).await
}

/// Those that have all of the words in the title or the text.
pub async fn search_lore(campaign: String, words: String) -> Result<Vec<LoreSummary>, Problem> {
    let words = js_sys::encode_uri_component(&words);
    get(&format!("campaigns/{campaign}/lore?search={words}")).await
}

pub async fn lore_entry(campaign: &str, id: &str) -> Result<LoreEntry, Problem> {
    get(&format!("campaigns/{campaign}/lore/{id}")).await
}

pub async fn add_lore(campaign: &str, entry: &LoreEdit) -> Result<LoreEntry, Problem> {
    read(Request::post(&format!("/api/campaigns/{campaign}/lore")).json(entry)).await
}

/// Saves an entry, unless it was changed since the player opened it.
pub async fn edit_lore(campaign: &str, id: &str, entry: &LoreEdit) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/lore/{id}");
    send(Request::put(&address).json(entry)).await.map(|_| ())
}

pub async fn remove_lore(campaign: &str, id: &str) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/lore/{id}");
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// Sends a picture, which a story can then have.
pub async fn add_picture(campaign: &str, file: &web_sys::Blob) -> Result<Picture, Problem> {
    read(Request::post(&format!("/api/campaigns/{campaign}/pictures")).body(file)).await
}

/// The lists that belong to no campaign: what terrain the group owns, and the missions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Library {
    Terrain,
    Missions,
}

impl Library {
    fn name(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Missions => "missions",
        }
    }
}

pub async fn terrain() -> Result<Vec<Terrain>, Problem> {
    get("terrain").await
}

pub async fn missions() -> Result<Vec<MissionSummary>, Problem> {
    get("missions").await
}

pub async fn mission(id: &str) -> Result<Mission, Problem> {
    get(&format!("missions/{id}")).await
}

/// Adds something to a list, or saves it unless it was changed since the revision in the edit.
pub async fn save_in<T: DeserializeOwned>(
    library: Library,
    id: Option<&str>,
    edit: &impl Serialize,
) -> Result<T, Problem> {
    let list = library.name();
    let request = match id {
        Some(id) => Request::put(&format!("/api/{list}/{id}")),
        None => Request::post(&format!("/api/{list}")),
    };
    read(request.json(edit)).await
}

pub async fn remove_from(library: Library, id: &str) -> Result<(), Problem> {
    let address = format!("/api/{}/{id}", library.name());
    send(Request::delete(&address).build()).await.map(|_| ())
}

/// The latest changes of a list.
pub async fn changes_of(library: Library) -> Result<Vec<LibraryChange>, Problem> {
    get(&format!("{}/changes", library.name())).await
}

pub async fn undo_in(library: Library, change: &str) -> Result<(), Problem> {
    let address = format!("/api/{}/changes/{change}/undo", library.name());
    send(Request::post(&address).build()).await.map(|_| ())
}

/// Chooses the mission of a next game, or takes it off.
pub async fn choose_mission(
    campaign: &str,
    game: &str,
    mission_id: Option<String>,
) -> Result<(), Problem> {
    let address = format!("/api/campaigns/{campaign}/next-games/{game}/mission");
    let request = Request::put(&address).json(&MissionChoice { mission_id });
    send(request).await.map(|_| ())
}
