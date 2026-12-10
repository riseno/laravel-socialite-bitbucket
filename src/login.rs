use laravel::auth::social::{self, Driver, Provider};
use laravel::http::{Query, Redirect};
use laravel::session::Session;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::config::{callback_url, credentials};
use crate::services::{profile, tokens};
use crate::{Bitbucket, PROVIDER};

/// The session key of the login waiting for Bitbucket's callback.
const LOGIN: &str = "bitbucket_login";

/// What [`redirect`] keeps in the session for [`callback`].
#[derive(Serialize, Deserialize)]
struct Login {
    state: String,
    callback_url: String,
}

/// Sends the user to Bitbucket to log in, asking for their account and email address.
///
/// The login's random state waits in the session for [`callback`]. Bitbucket has no PKCE, so
/// there's no code challenge.
///
/// # Errors
///
/// Fails with [`social::Error::NotConfigured`], which responds with a `404`, until
/// `BITBUCKET_CLIENT_ID` and `BITBUCKET_CLIENT_SECRET` are set.
pub async fn redirect(session: Session) -> laravel::Result<Redirect> {
    let credentials = credentials()?;
    let login = Login {
        state: laravel::str::random(40),
        callback_url: callback_url(&credentials),
    };
    tracing::debug!(
        redirect_uri = login.callback_url,
        "Sending the user to Bitbucket to log in"
    );
    let redirect = Redirect::to(Bitbucket.authorize_url()).with_query([
        ("client_id", credentials.client_id.as_str()),
        ("redirect_uri", &login.callback_url),
        ("response_type", "code"),
        ("scope", &Bitbucket.scopes().join(" ")),
        ("state", &login.state),
    ]);
    session.put(LOGIN, &login);

    Ok(redirect)
}

/// The query Bitbucket sends the user back to the callback URL with.
#[laravel::query]
pub struct Callback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

impl Callback {
    /// The authorization code, or why Bitbucket didn't send one.
    fn code(&self) -> Result<&str, social::Error> {
        match (&self.error, &self.code) {
            (Some(error), _) if error == "access_denied" => Err(social::Error::Denied),
            (Some(error), _) => Err(social::Error::Provider(format!(
                "Bitbucket returned `{error}` to the callback{}",
                self.error_description
                    .as_ref()
                    .map(|description| format!(": {description}"))
                    .unwrap_or_default()
            ))),
            (None, Some(code)) => Ok(code),
            (None, None) => Err(social::Error::InvalidState),
        }
    }
}

/// Finishes the login that [`redirect`] started, and returns the user for the session login.
///
/// The callback's `state` must match the session's login, which works once. The code is then
/// exchanged for the user's token, with the consumer's key and secret sent by HTTP Basic auth, and
/// the token reads the user's profile and primary email address. The user's `id` is their Bitbucket
/// `uuid`, and `email` is verified when Bitbucket says they confirmed it.
///
/// # Errors
///
/// Fails with [`social::Error::Denied`] when the user cancelled at Bitbucket,
/// [`social::Error::InvalidState`] when the callback doesn't belong to a login this session
/// started, [`social::Error::NotConfigured`] as [`redirect`] does, and [`social::Error::Provider`]
/// when Bitbucket reports an error or its responses can't be read.
pub async fn callback(
    session: Session,
    Query(callback): Query<Callback>,
) -> Result<social::User, social::Error> {
    let login: Option<Login> = session.pull(LOGIN);
    let code = callback
        .code()
        .inspect_err(|error| tracing::debug!("Bitbucket sent no code: {error}"))?;
    let login = login
        .filter(|login| {
            callback
                .state
                .as_deref()
                .is_some_and(|state| bool::from(state.as_bytes().ct_eq(login.state.as_bytes())))
        })
        .ok_or(social::Error::InvalidState)?;

    let token = tokens::exchange(&credentials()?, code, &login.callback_url).await?;
    tracing::debug!("Exchanged the code for the user's Bitbucket token");
    let profile = profile::fetch(&token.access).await?;
    tracing::debug!(uuid = profile.id, "Read the user's Bitbucket profile");

    Ok(social::User {
        provider: Provider::new(PROVIDER),
        id: profile.id,
        name: profile.name,
        nickname: profile.nickname,
        email: profile.email,
        avatar: profile.avatar,
        token,
        raw: profile.raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(query: &str) -> Callback {
        serde_urlencoded::from_str(query).expect("the query should parse")
    }

    #[test]
    fn the_callback_carries_a_code() {
        assert_eq!(query("code=c0de&state=abc").code().unwrap(), "c0de");
    }

    #[test]
    fn errors_are_typed() {
        assert!(matches!(
            query("error=access_denied&error_description=denied&state=abc").code(),
            Err(social::Error::Denied)
        ));
        assert!(matches!(
            query("error=invalid_scope&error_description=Email+isn%27t+granted").code(),
            Err(social::Error::Provider(message))
                if message == "Bitbucket returned `invalid_scope` to the callback: Email isn't granted"
        ));
        assert!(matches!(
            query("state=abc").code(),
            Err(social::Error::InvalidState)
        ));
    }
}
