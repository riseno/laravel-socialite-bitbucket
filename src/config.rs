use laravel::auth::social::{self, Provider};
use laravel::config::social::Credentials;

use crate::PROVIDER;

/// The OAuth consumer's key and secret, from `BITBUCKET_CLIENT_ID` and `BITBUCKET_CLIENT_SECRET`,
/// read as the built-in providers read theirs.
pub(crate) fn credentials() -> Result<Credentials, social::Error> {
    laravel::config()
        .social
        .client(PROVIDER)
        .cloned()
        .ok_or_else(|| {
            tracing::warn!(
                "set BITBUCKET_CLIENT_ID and BITBUCKET_CLIENT_SECRET to log in with Bitbucket"
            );
            social::Error::NotConfigured(Provider::new(PROVIDER))
        })
}

/// `BITBUCKET_REDIRECT_URI`, where a path is relative to the application's URL, or
/// `/auth/bitbucket/callback`.
pub(crate) fn callback_url(credentials: &Credentials) -> String {
    laravel::url::to(
        credentials
            .redirect
            .as_deref()
            .unwrap_or("/auth/bitbucket/callback"),
    )
}
