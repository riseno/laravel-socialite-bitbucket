use laravel::auth::social::{self, Email, Profile};
use laravel::http::client::{self, PendingRequest};
use serde::Deserialize;
use serde_json::Value;

use crate::provider_error;

const API: &str = "https://api.bitbucket.org/2.0";

/// The user's profile from `/2.0/user`, with their primary address from `/2.0/user/emails`.
///
/// The ID is the account's `uuid`, Bitbucket's own ID for it, which Laravel's PHP Socialite uses
/// too. `raw` is the `/2.0/user` response, so the Atlassian `account_id` is there.
pub(crate) async fn fetch(access_token: &str) -> Result<Profile, social::Error> {
    let user: Value = get(access_token, "/user")
        .await
        .and_then(|response| response.json())
        .map_err(|error| {
            provider_error(format!("couldn't fetch the Bitbucket profile: {error}"))
        })?;
    let id =
        string(&user["uuid"]).ok_or_else(|| provider_error("Bitbucket's profile has no `uuid`"))?;
    // The login works without an address, so a consumer without the `email` permission only
    // costs the user their address, and the log says why.
    let email = get(access_token, "/user/emails")
        .await
        .and_then(|response| response.json())
        .inspect_err(|error| {
            tracing::warn!("couldn't fetch the Bitbucket user's email addresses: {error}");
        })
        .ok()
        .and_then(primary);

    Ok(Profile {
        id,
        name: string(&user["display_name"]),
        nickname: string(&user["nickname"]),
        email,
        avatar: string(&user["links"]["avatar"]["href"]),
        raw: user,
    })
}

fn get(access_token: &str, path: &str) -> PendingRequest {
    client::get(format!("{API}{path}"))
        .token(access_token)
        .accept_json()
        .ensure_successful()
}

fn string(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// A page of `/2.0/user/emails`.
#[derive(Deserialize)]
struct Emails {
    values: Vec<Address>,
}

#[derive(Deserialize)]
struct Address {
    email: String,
    is_primary: bool,
    is_confirmed: bool,
}

/// The primary address, verified when Bitbucket says the user confirmed it.
// ponytail: reads the first page of addresses (10); page through `next` if a user's primary can
// be further down.
fn primary(emails: Emails) -> Option<Email> {
    emails
        .values
        .into_iter()
        .find(|address| address.is_primary)
        .map(|address| Email {
            address: address.email,
            verified: address.is_confirmed,
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn primary_of(values: Value) -> Option<Email> {
        primary(serde_json::from_value(json!({ "pagelen": 10, "values": values })).unwrap())
    }

    fn address(email: &str, is_primary: bool, is_confirmed: bool) -> Value {
        json!({ "type": "email", "email": email, "is_primary": is_primary, "is_confirmed": is_confirmed })
    }

    #[test]
    fn the_primary_address_is_the_users() {
        assert_eq!(
            primary_of(json!([
                address("old@example.com", false, true),
                address("ada@example.com", true, true),
            ])),
            Some(Email {
                address: "ada@example.com".to_owned(),
                verified: true,
            })
        );
    }

    #[test]
    fn an_unconfirmed_primary_address_is_unverified() {
        assert_eq!(
            primary_of(json!([
                address("ada@example.com", true, false),
                address("old@example.com", false, true),
            ])),
            Some(Email {
                address: "ada@example.com".to_owned(),
                verified: false,
            })
        );
        assert_eq!(
            primary_of(json!([address("old@example.com", false, true)])),
            None
        );
        assert_eq!(primary_of(json!([])), None);
    }
}
