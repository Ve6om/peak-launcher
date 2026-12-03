//! Friends: signing in to Peak Launcher's friends service with a Minecraft
//! account, and calls to it. Signing in works like joining a server: we tell
//! Mojang's session server we're joining a challenge the service made, and the
//! service asks Mojang whether we did. The Minecraft token only ever goes to
//! Mojang.

use super::accounts::{Account, AccountKind};
use super::net;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where the friends service lives. A local build can point it at a test
/// copy with PEAK_SOCIAL_API (e.g. "http://127.0.0.1:8787").
const API: &str = match option_env!("PEAK_SOCIAL_API") {
    Some(u) => u,
    None => "https://www.peaklauncher.com",
};

const JOIN: &str = "https://sessionserver.mojang.com/session/minecraft/join";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub uuid: String,
    pub name: String,
}

#[derive(Deserialize)]
struct Challenge {
    #[serde(rename = "serverId")]
    server_id: String,
}

/// The service's error message, or a general one.
async fn read(res: reqwest::Response) -> Result<Value> {
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(body);
    }
    if status.as_u16() == 401 {
        return Err(Error::msg("signed-out"));
    }
    let msg = body.get("error").and_then(Value::as_str).unwrap_or("Friends aren't available right now. Try again in a bit.");
    Err(Error::msg(msg))
}

fn url(path: &str) -> String {
    format!("{API}/api/social/{path}")
}

/// Sign in with an account whose Minecraft token is fresh.
pub async fn sign_in(account: &Account) -> Result<Session> {
    let http = net::client();
    if account.kind == AccountKind::Offline {
        // Only test copies of the service allow this.
        let res = http.post(url("dev-login")).json(&serde_json::json!({ "name": account.username })).send().await?;
        return Ok(serde_json::from_value(read(res).await?)?);
    }
    let token = account.access_token.as_deref().ok_or_else(|| Error::msg("Sign in to this account again."))?;

    let challenge: Challenge = serde_json::from_value(read(http.post(url("challenge")).send().await?).await?)?;
    let joined = http
        .post(JOIN)
        .json(&serde_json::json!({ "accessToken": token, "selectedProfile": account.id, "serverId": challenge.server_id }))
        .send()
        .await?;
    if !joined.status().is_success() {
        return Err(Error::msg("Minecraft didn't accept this account right now. Try again in a bit."));
    }
    let res = http
        .post(url("login"))
        .json(&serde_json::json!({ "name": account.username, "serverId": challenge.server_id }))
        .send()
        .await?;
    Ok(serde_json::from_value(read(res).await?)?)
}

/// One call to the service: "state" is a GET, everything else a POST with `body`.
pub async fn call(token: &str, path: &str, body: Option<Value>) -> Result<Value> {
    if !path.chars().all(|c| c.is_ascii_lowercase() || c == '-') || path.is_empty() {
        return Err(Error::msg("Unknown friends call"));
    }
    let http = net::client();
    let req = if path == "state" { http.get(url(path)) } else { http.post(url(path)).json(&body.unwrap_or(Value::Object(Default::default()))) };
    read(req.bearer_auth(token).send().await?).await
}
