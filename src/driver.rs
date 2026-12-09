use laravel::auth::social::{self, Driver, Profile, Tokens};

use crate::provider_error;

/// Bitbucket Cloud. Register it with [`BitbucketServiceProvider`](crate::BitbucketServiceProvider).
#[derive(Debug, Clone, Copy, Default)]
pub struct Bitbucket;

impl Driver for Bitbucket {
    fn authorize_url(&self) -> String {
        "https://bitbucket.org/site/oauth2/authorize".to_owned()
    }

    fn token_url(&self) -> String {
        "https://bitbucket.org/site/oauth2/access_token".to_owned()
    }

    fn scopes(&self) -> &[&str] {
        &["account", "email"]
    }

    async fn user(&self, _tokens: &Tokens<'_>) -> Result<Profile, social::Error> {
        // `social::user` sends the consumer's secret in the token request's form, and Bitbucket
        // documents only HTTP Basic auth.
        Err(provider_error(
            "Bitbucket logins finish in `laravel_socialite_bitbucket::callback`, not `social::user`",
        ))
    }
}
