//! Requests to the API.

use gloo_net::http::{Request, Response};
use serde::de::DeserializeOwned;
use shared::{
    ApiError, Campaign, CampaignDetails, CampaignEdit, CampaignMap, ErrorCode, JoinRequest, Joined,
    NewCampaign, NewInvite, OpenInvite, User,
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

/// Where the invite codes of a campaign are, or those that only create an account.
fn invites_address(campaign: Option<&str>) -> String {
    match campaign {
        Some(id) => format!("campaigns/{id}/invites"),
        None => "invites".to_owned(),
    }
}

/// The invite codes that still work, without the codes themselves.
pub async fn invites(campaign: Option<String>) -> Result<Vec<OpenInvite>, Problem> {
    get(&invites_address(campaign.as_deref())).await
}

pub async fn create_invite(campaign: Option<&str>) -> Result<NewInvite, Problem> {
    let address = invites_address(campaign);
    read(Request::post(&format!("/api/{address}")).build()).await
}

pub async fn cancel_invite(campaign: Option<&str>, id: &str) -> Result<(), Problem> {
    let address = invites_address(campaign);
    send(Request::delete(&format!("/api/{address}/{id}")).build())
        .await
        .map(|_| ())
}

pub async fn campaigns() -> Result<Vec<Campaign>, Problem> {
    get("campaigns").await
}

pub async fn campaign(id: String) -> Result<CampaignDetails, Problem> {
    get(&format!("campaigns/{id}")).await
}

pub async fn map(id: String) -> Result<CampaignMap, Problem> {
    get(&format!("campaigns/{id}/map")).await
}

pub async fn create_campaign(campaign: &NewCampaign) -> Result<Campaign, Problem> {
    read(Request::post("/api/campaigns").json(campaign)).await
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
