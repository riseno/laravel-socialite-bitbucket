use laravel::auth::social::{self, Driver, Token};
use laravel::config::social::Credentials;
use laravel::http::client;
use laravel::time::SignedDuration;
use serde::Deserialize;

use crate::config::credentials;
use crate::{Bitbucket, provider_error};

/// Bitbucket's token endpoint's response.
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    /// Bitbucket names it `scopes`, where RFC 6749 says `scope`.
    #[serde(alias = "scope")]
    scopes: Option<String>,
}

impl TokenResponse {
    fn token(self) -> Token {
        let expires_at = self.expires_in.and_then(|seconds| {
            laravel::now()
                .timestamp()
                .checked_add(SignedDuration::from_secs(seconds))
                .ok()
        });

        Token {
            access: self.access_token,
            refresh: self.refresh_token,
            expires_at,
            scopes: self
                .scopes
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
        }
    }
}

/// Exchanges the callback's code for the user's token.
pub(crate) async fn exchange(
    credentials: &Credentials,
    code: &str,
    callback_url: &str,
) -> Result<Token, social::Error> {
    request(
        credentials,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", callback_url),
        ],
    )
    .await
}

/// A new token for the user, from the refresh token of their last one.
///
/// Bitbucket's access tokens expire after an hour or two (`expires_at` says when), and the
/// refresh token lets you get a new one without the user. Each refresh also replaces the refresh
/// token, and the old one stops working soon after, so store the whole token this returns. A
/// refresh token that goes unused for three months expires, and the user has to log in again.
///
/// # Errors
///
/// Fails with [`social::Error::NotConfigured`] when `BITBUCKET_CLIENT_ID` or
/// `BITBUCKET_CLIENT_SECRET` isn't set, and with [`social::Error::Provider`] when Bitbucket
/// refuses the refresh token or can't be reached.
///
/// # Panics
///
/// Panics outside an application context.
pub async fn refresh(refresh_token: &str) -> Result<Token, social::Error> {
    request(
        &credentials()?,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ],
    )
    .await
}

/// Posts `form` to Bitbucket's token endpoint, authenticated as the consumer by HTTP Basic auth.
async fn request(credentials: &Credentials, form: &[(&str, &str)]) -> Result<Token, social::Error> {
    let response = client::post(Bitbucket.token_url())
        .basic_auth(&credentials.client_id, &credentials.client_secret)
        .accept_json()
        .form(form)
        .await
        .map_err(|error| {
            provider_error(format!(
                "couldn't reach Bitbucket's token endpoint: {error}"
            ))
        })?;
    if !response.successful() {
        return Err(provider_error(format!(
            "Bitbucket refused the token request with HTTP {}: {}",
            response.status().as_u16(),
            response.text()
        )));
    }

    response
        .json::<TokenResponse>()
        .map(TokenResponse::token)
        .map_err(|error| provider_error(format!("Bitbucket's token response is invalid: {error}")))
}

#[cfg(test)]
mod tests {
    use laravel::Application;
    use laravel::time::Timestamp;
    use serde_json::json;

    use super::*;

    fn parse(response: serde_json::Value) -> Token {
        serde_json::from_value::<TokenResponse>(response)
            .unwrap()
            .token()
    }

    #[tokio::test]
    async fn bitbucket_tokens_become_social_tokens() {
        let app = Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .create();
        app.travel_to(Timestamp::from_second(1_800_000_000).unwrap());
        app.scope(async || {
            let token = parse(json!({
                "access_token": "a.bitbucket",
                "refresh_token": "r.bitbucket",
                "expires_in": 7200,
                "scopes": "account email",
                "token_type": "bearer",
                "state": "authorization_code",
            }));

            assert_eq!(token.access, "a.bitbucket");
            assert_eq!(token.refresh.as_deref(), Some("r.bitbucket"));
            assert_eq!(
                token.expires_at.map(|expires_at| expires_at.as_second()),
                Some(1_800_007_200)
            );
            assert_eq!(token.scopes, ["account", "email"]);

            let token = parse(json!({ "access_token": "a", "scope": "account" }));
            assert_eq!(token.refresh, None);
            assert_eq!(token.expires_at, None);
            assert_eq!(token.scopes, ["account"]);
        })
        .await;
    }
}
