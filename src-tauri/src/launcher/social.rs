//! Friends: signing in to Peak Launcher's friends service with a Minecraft
//! account, and calls to it.
//!
//! Signing in proves the account with things Mojang has signed, so the service
//! never has to ask Mojang (which turns away requests from where it runs). We
//! get the player's chat certificate from Mojang (a key pair and Mojang's
//! signature over the public key and UUID), sign the service's challenge with
//! the private key, and send that with the player's signed profile. The
//! Minecraft token only ever goes to Mojang, and the private key stays here.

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

const CERTIFICATES: &str = "https://api.minecraftservices.com/player/certificates";
const PROFILE: &str = "https://sessionserver.mojang.com/session/minecraft/profile";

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Certificate {
    key_pair: KeyPair,
    public_key_signature_v2: String,
    expires_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyPair {
    private_key: String,
    public_key: String,
}

#[derive(Deserialize)]
struct Profile {
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
    signature: Option<String>,
}

/// The base64 inside a PEM block, whatever its label says. Mojang labels its
/// keys "RSA" but they're PKCS#8 / SubjectPublicKeyInfo inside.
fn pem_body(pem: &str) -> String {
    pem.lines().filter(|l| !l.starts_with("-----")).collect::<String>().split_whitespace().collect()
}

/// Sign `message` (SHA-256, PKCS#1 v1.5) with the certificate's private key.
fn sign_with(private_pem: &str, message: &str) -> Result<String> {
    use base64::Engine;
    use rsa::pkcs1::DecodeRsaPrivateKey;
    use rsa::pkcs8::DecodePrivateKey;
    use rsa::signature::{SignatureEncoding, Signer};
    let der = base64::engine::general_purpose::STANDARD
        .decode(pem_body(private_pem))
        .map_err(|_| Error::msg("Minecraft sent a key Peak couldn't read."))?;
    let key = rsa::RsaPrivateKey::from_pkcs8_der(&der)
        .or_else(|_| rsa::RsaPrivateKey::from_pkcs1_der(&der))
        .map_err(|_| Error::msg("Minecraft sent a key Peak couldn't read."))?;
    let signer = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key);
    Ok(base64::engine::general_purpose::STANDARD.encode(signer.sign(message.as_bytes()).to_bytes()))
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

    let res = http.post(CERTIFICATES).bearer_auth(token).send().await?;
    if res.status().as_u16() == 401 {
        return Err(Error::msg("Sign in to this account again."));
    }
    if !res.status().is_success() {
        return Err(Error::msg("Minecraft didn't accept this account right now. Try again in a bit."));
    }
    let cert: Certificate = res.json().await.map_err(|_| Error::msg("Minecraft didn't accept this account right now. Try again in a bit."))?;

    let res = http.get(format!("{PROFILE}/{}?unsigned=false", account.id.replace('-', ""))).send().await?;
    if !res.status().is_success() {
        return Err(Error::msg("Minecraft didn't accept this account right now. Try again in a bit."));
    }
    let profile: Profile = res.json().await.map_err(|_| Error::msg("Minecraft didn't accept this account right now. Try again in a bit."))?;
    let textures = profile
        .properties
        .into_iter()
        .find(|p| p.name == "textures" && p.signature.is_some())
        .ok_or_else(|| Error::msg("Minecraft didn't accept this account right now. Try again in a bit."))?;

    let signature = sign_with(&cert.key_pair.private_key, &challenge.server_id)?;
    let proof = serde_json::json!({
        "profile": { "value": textures.value, "signature": textures.signature },
        "key": {
            "publicKey": pem_body(&cert.key_pair.public_key),
            "expiresAt": cert.expires_at,
            "signature": cert.public_key_signature_v2,
        },
        "signature": signature,
    });
    let res = http.post(url("login")).json(&serde_json::json!({ "serverId": challenge.server_id, "proof": proof })).send().await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    // A throwaway key, labelled the way Mojang labels its keys, and the
    // signature Node's crypto makes over the same message.
    const PEM: &str = "-----BEGIN RSA PRIVATE KEY-----
MIICdgIBADANBgkqhkiG9w0BAQEFAASCAmAwggJcAgEAAoGBAMDrRVD6BqNlSVGN
onxQ+aQvkpq5ymaT84SW5Q19X5UfdxujtKoGd6PXLN/+gjZ66QazY7wPnYJk/Q2G
dpCMIAPRvVwVO82Ik4xuYA8Kn/K4mUCKSuAujK0JVGIyIsHkBW1feLOKxM975xm0
4SJJK/0ThM66278sUxvCjqLEcIeVAgMBAAECgYBYz3Y3kwJfUg9wpb05caWa+fOJ
myIcGtwuG7EShrbr1XJlnPVcmGGXYUVdULLtFaQU25x8RMwD7S25fj8yx+8sRlLp
GLZYy/7g2X/iAl0bAMQmFjr0wrNJx16ObRvKl42GCMQOsO+hcP6zm4CJtEvCiEa9
ha36N3xVuALpBFegwQJBAN6dCnlc+uM9iYHg6K757ZckqCEOk07oDhfsOlbEF5kK
qN9pagont5RydsOmV5WBrhLSoVEsZKw1xaufWChad40CQQDd2iaTK1R79vPVdiSF
6Z5xeoLFPaHuw2sTWFLuTpjAPqcwkbFr2yJi9zgphQKyiGT/Bagw2uI8LU/xfhKP
/2opAkEAnM0c3ZNinMFxo+wZuXYNplKJoo8zr3bAxpT8GrWQsZnSjVsg9/o10vg1
M2Ztdr+bL2Lxgc21M5/Eljhszi+62QJAEMe4VTdYy4uRQ9sMxig2eMTYcUzJG8Mi
LTNoCmhde2UBxlWuwsavYibq05Eg9BoG8Zce8psLs5uFyXFMvCGIiQJAUn5ctly4
ZSOJMiPeW+JGf1+Hkstbi3ApKV2EtUx/lQmWtm612A4NcHAPYPEuZlOF4vF1ayZa
7hz4ClceDi+tvw==
-----END RSA PRIVATE KEY-----
";
    const SIGNED: &str = "ifaIpDgEjneM9APvP+iYc660nhlFEtSgp37exQavxQFGBJphsssV+UWsG3gfmy0nREbDZY1StFuvfStTcDUzWXtSKWgjDP7LocL/gneJbyk9d3pemyDs/iabJrC9hEk3cWwyv43IbV0eQwMV7X7OXixVeULWjQ/8/OtVVl40P2o=";

    #[test]
    fn signs_like_the_service_checks() {
        assert_eq!(sign_with(PEM, "3f2a").unwrap(), SIGNED);
    }

    #[test]
    fn reads_pem_bodies() {
        assert_eq!(pem_body("-----BEGIN X-----
QUJD
REVG
-----END X-----
"), "QUJDREVG");
    }
}
