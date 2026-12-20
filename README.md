# laravel-socialite-bitbucket

Bitbucket Cloud sign-in for [Laravel Rust social login](https://laravel.com/rust/docs/social-login).

## Why

Bitbucket's login doesn't fit `social::user`: its token endpoint takes the OAuth consumer's key and secret by HTTP Basic auth, which the framework's token exchange doesn't send, and Bitbucket has no PKCE ([BCLOUD-23469](https://jira.atlassian.com/browse/BCLOUD-23469)). [`laravel-socialite-providers` 0.4.0](https://crates.io/crates/laravel-socialite-providers/0.4.0) covers the other providers and omits Bitbucket. This crate adds the [`Driver`](https://docs.rs/laravel-rust/0.4.0/laravel/auth/social/trait.Driver.html) and the two routes Bitbucket needs, and hands back the same `social::User` as the other providers.

## Requirements

Rust 1.99 or newer and `laravel-rust` 0.4.0. For `laravel-rust` 0.3, use `laravel-socialite-bitbucket = "0.1"`.

Remember-me logins made on laravel-rust 0.3 have no expiry date in 0.4, so remembered users sign in again once their sessions expire.

## Install

```toml
laravel-socialite-bitbucket = "0.2"
```

## At a glance

```rust
// src/app.rs: register the `bitbucket` driver, configured by the BITBUCKET_* variables in .env.
providers.add(laravel_socialite_bitbucket::BitbucketServiceProvider);

// routes/web.rs: send the user to Bitbucket, and take them back.
route.get("/auth/bitbucket/redirect", laravel_socialite_bitbucket::redirect);
route.get("/auth/bitbucket/callback", social::bitbucket_callback);

// In social::bitbucket_callback: check Bitbucket's answer, then log in as with any other provider.
let profile = laravel_socialite_bitbucket::callback(session, callback).await?; // a social::User
auth.login(&user).remember(true).await?;

// Later, to call Bitbucket's API for the user: a new token for the stored refresh token.
let token = laravel_socialite_bitbucket::refresh(refresh_token).await?;
```

Every setting, error and public item is in [docs/api.md](docs/api.md), and on [docs.rs](https://docs.rs/laravel-socialite-bitbucket).

## Contents

- [Setting up](#setting-up)
- [Adding the routes](#adding-the-routes)
- [Logging the user in](#logging-the-user-in)
- [Refreshing tokens](#refreshing-tokens)
- [Following a login in the log](#following-a-login-in-the-log)
- [Testing your app](#testing-your-app)
- [Limits](#limits)
- [License](#license)

## Setting up

Register the provider in `src/app.rs`, and give it a Bitbucket OAuth consumer's key and secret.

```rust
.with_providers(|providers| {
    providers.add(laravel_socialite_bitbucket::BitbucketServiceProvider);
})
```

```ini
BITBUCKET_CLIENT_ID=        # the consumer's Key
BITBUCKET_CLIENT_SECRET=    # the consumer's Secret
BITBUCKET_REDIRECT_URI=/auth/bitbucket/callback   # optional, this is the default
```

- In Bitbucket, open the workspace's **Workspace settings**, then **OAuth consumers** under **Apps and features**, and add a consumer. Its **Callback URL** is your callback URL, such as `https://example.com/auth/bitbucket/callback`, and it needs the **Account: Email** and **Account: Read** permissions.
- Bitbucket refuses a login that asks for more than the consumer's permissions, and sends the user back only to a URL under the consumer's callback URL, so local development needs a consumer of its own.
- The variables are read the way the built-in providers' are, and `BITBUCKET_REDIRECT_URI` may be a path on your application's URL.
- Until the key and secret are set, the redirect route answers `404`, and the log says which variables to set.

## Adding the routes

Bitbucket's login uses this crate's `redirect` and your own callback handler, next to your `{provider}` routes, which they take precedence over.

```rust
use laravel::auth::RedirectIfAuthenticated;
use laravel::prelude::*;

use crate::http::handlers::social;

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get(
            "/auth/bitbucket/redirect",
            laravel_socialite_bitbucket::redirect,
        );
        route.get("/auth/bitbucket/callback", social::bitbucket_callback);
    });
}
```

- `redirect` sends the user to Bitbucket, asking for their account and email address.
- Keep both routes in the `web` group: `redirect` keeps the login's state in the session, as `social::redirect` does.

## Logging the user in

Your callback handler turns Bitbucket's answer into a logged-in user, as for any other provider.

```rust
use laravel::auth::Auth;
use laravel::auth::social;
use laravel::prelude::*;
use laravel_socialite_bitbucket::Callback;

use crate::http::handlers::{dashboard, login};
use crate::models::User;

pub async fn bitbucket_callback(
    auth: Auth<User>,
    session: Session,
    callback: Query<Callback>,
) -> laravel::Result<Redirect> {
    let profile = match laravel_socialite_bitbucket::callback(session, callback).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(redirect!(login::show)),
        Err(error) => return Err(error.into()),
    };

    let Some(user) = find_or_create_user(&profile).await? else {
        return Ok(redirect!(login::show)
            .with("status", "We couldn't confirm your email address."));
    };
    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
```

- `callback` checks the state, exchanges the code, and returns the same `social::User` that `social::user` does, so the rest of the [social login guide](https://laravel.com/rust/docs/social-login#logging-the-user-in) applies unchanged. `find_or_create_user` is the guide's.
- The user's `id` is the account's `uuid`, braces included, as Laravel's PHP Socialite stores it, so users stored by a PHP application keep their `provider_id`. The Atlassian `account_id` is in `raw["account_id"]`. Every field is in [docs/api.md](docs/api.md#the-user).
- `email` is the primary address, verified when the user confirmed it. For an unconfirmed one, `verified_email()` is `None`, and the guide's handler sends the user back to the login page. A consumer without **Account: Email** gets no `email` at all, and the log says why.
- A user who cancels at Bitbucket gets `social::Error::Denied`. The other errors are in [docs/api.md](docs/api.md#errors).

## Refreshing tokens

To call Bitbucket's API for the user later, trade their token's refresh token for a new token once it expires.

```rust
let token = laravel_socialite_bitbucket::refresh(refresh_token).await?;
```

- Store `profile.token` [encrypted](https://laravel.com/rust/docs/social-login#retrieving-user-details) when the user logs in. Bitbucket's access tokens expire after an hour or two, and `token.expires_at` says when.
- Store the new token whole: each refresh replaces the refresh token, and the old one stops working shortly after.
- A refresh token unused for three months expires, and the user has to log in again.

## Following a login in the log

Turn on the crate's debug lines to see where a login stops.

```ini
LOG_LEVEL=info,laravel_socialite_bitbucket=debug
```

The log then shows the redirect and its `redirect_uri`, a callback without a code, the token exchange, and the profile's `uuid`.

## Testing your app

`social::fake()` doesn't cover these routes, so fake Bitbucket's token endpoint and API with `client::fake()` instead.

[tests/bitbucket.rs](tests/bitbucket.rs) fakes `bitbucket.org/site/oauth2/access_token`, `api.bitbucket.org/2.0/user` and `api.bitbucket.org/2.0/user/emails`, and signs a user in from the redirect to the dashboard. This README's code, apart from At a glance, is in it word for word. A real login needs a consumer whose callback URL your browser can reach.

## Limits

- Bitbucket Cloud only. Bitbucket Data Center and Server have their own OAuth 2.0 endpoints, consumers and user API on your server's address, and this crate doesn't support them.
- `redirect` doesn't answer an Inertia visit with a `409`, as `social::redirect` does. Link to it with a plain `<a>`, not an Inertia `<Link>`.
- `callback` looks for the primary address on the first page of the user's addresses, which holds 10.
- The crate is tested against a faked Bitbucket only, and hasn't been tried with a real consumer yet.

## License

MIT. See [LICENSE](LICENSE).
