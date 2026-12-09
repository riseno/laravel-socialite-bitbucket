//! Bitbucket Cloud sign-in on Laravel Rust's social login.
//!
//! [`Bitbucket`] is a [`Driver`](laravel::auth::social::Driver) registered as `bitbucket` by
//! [`BitbucketServiceProvider`]. Bitbucket's login doesn't fit `social::user`: its token endpoint
//! takes the OAuth consumer's key and secret by HTTP Basic auth, which the framework's token
//! exchange doesn't send, and it has no PKCE. So [`redirect`] starts the login, [`callback`]
//! finishes it with the [`social::User`] the session login consumes, and [`refresh`] renews the
//! user's token.

mod config;
mod driver;
mod login;
mod profile;
mod provider;
mod tokens;

use laravel::auth::social;

pub use driver::Bitbucket;
pub use login::{Callback, callback, redirect};
pub use provider::BitbucketServiceProvider;
pub use tokens::refresh;

/// Provider name, and the prefix of the `BITBUCKET_*` variables.
pub const PROVIDER: &str = "bitbucket";

fn provider_error(message: impl Into<String>) -> social::Error {
    social::Error::Provider(message.into())
}
