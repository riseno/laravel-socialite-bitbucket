# laravel-socialite-bitbucket

Bitbucket Cloud sign-in for [Laravel Rust social login](https://laravel.com/rust/docs/social-login). This crate is a [`Driver`](https://docs.rs/laravel-rust/0.3.0/laravel/auth/social/trait.Driver.html) on the framework's existing extension point. [`laravel-socialite-providers` 0.2.0](https://crates.io/crates/laravel-socialite-providers/0.2.0) covers GitLab and other providers, and omits Bitbucket.

Requires Rust 1.99 or newer and `laravel-rust` 0.3.0. Register the provider in `src/app.rs`:

```rust
.with_providers(|providers| {
    providers.add(laravel_socialite_bitbucket::BitbucketServiceProvider);
})
```

## Configuration

In Bitbucket, open the workspace's **Workspace settings**, then **OAuth consumers** under **Apps and features**, and add a consumer. Its **Callback URL** is your callback URL, such as `https://example.com/auth/bitbucket/callback`, and under **Permissions** it needs **Account: Email** and **Account: Read**. Bitbucket refuses a login that asks for more than the consumer's permissions, and sends the user back only to a URL under the consumer's callback URL, so local development needs a consumer of its own. Then set the consumer's key and secret:

```ini
BITBUCKET_CLIENT_ID=        # the consumer's Key
BITBUCKET_CLIENT_SECRET=    # the consumer's Secret
BITBUCKET_REDIRECT_URI=/auth/bitbucket/callback   # optional, this is the default
```

These are read the way the built-in providers' variables are, and `BITBUCKET_REDIRECT_URI` may be a path on your application's URL. Until the key and secret are set, the redirect route responds `404` and logs which variables to set.

## Routes

Bitbucket doesn't fit `social::user`. Its token endpoint takes the consumer's key and secret by HTTP Basic auth, which is the only way Atlassian documents, and the framework's token exchange sends them in the form instead. Bitbucket also has no PKCE ([BCLOUD-23469](https://jira.atlassian.com/browse/BCLOUD-23469)), while `social::redirect` always sends a code challenge. So use this crate's `redirect` and `callback` for Bitbucket, next to your `{provider}` routes, which they take precedence over:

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

`redirect` keeps the login's state in the session, as `social::redirect` does, so keep both routes in the `web` group. It answers an Inertia visit with a plain redirect, so link to it with an `<a>` rather than a `<Link>`.

`callback` checks the state, exchanges the code, and returns the same `social::User` that `social::user` does, so the rest of the [social login guide](https://laravel.com/rust/docs/social-login#logging-the-user-in) applies unchanged:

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

`find_or_create_user` is the one from the guide.

## The user

| Field | From Bitbucket |
| --- | --- |
| `id` | The account's `uuid`, such as `{a3b9c0d1-...}`, braces included |
| `nickname` | `nickname` |
| `name` | `display_name` |
| `email` | The primary address from `/2.0/user/emails`, verified when its `is_confirmed` is `true` |
| `avatar` | `links.avatar.href` |
| `token` | The access token, its refresh token, when it expires, and the granted `scopes` |
| `raw` | The `/2.0/user` response |

The ID is the `uuid` rather than the Atlassian `account_id`: it's Bitbucket's own ID for the account, and Laravel's PHP Socialite uses it too, so users stored by a PHP application keep their `provider_id`. The `account_id`, which other Atlassian products know the user by, is in `raw["account_id"]`.

A user whose primary address isn't confirmed has an `email` that isn't verified, so `verified_email()` is `None` and the guide's handler sends them back to the login page. When the consumer lacks the **Account: Email** permission, the user has no `email` at all, and the log says why.

## Refreshing tokens

Bitbucket's access tokens expire after an hour or two, and `token.expires_at` says when. To call Bitbucket's API for the user later, store `token` [encrypted](https://laravel.com/rust/docs/social-login#retrieving-user-details), and trade its `refresh` for a new token once it expires:

```rust
let token = laravel_socialite_bitbucket::refresh(refresh_token).await?;
```

Store the new token whole: each refresh replaces the refresh token, and the old one stops working shortly after. A refresh token unused for three months expires, and the user has to log in again.

## Bitbucket Data Center

This crate is for Bitbucket Cloud. Bitbucket Data Center and Server, which you run yourself, have their own OAuth 2.0 endpoints, consumers, and user API on your server's address, and this crate doesn't support them.

## Logging

With `laravel_socialite_bitbucket=debug` in `LOG_LEVEL`, the log follows each login: the redirect and its `redirect_uri`, a callback without a code, the token exchange, and the profile's `uuid`.

## Testing

`social::fake()` doesn't cover these routes. Fake Bitbucket's token endpoint and API with `client::fake()` instead, as `tests/bitbucket.rs` does. A real login needs a Bitbucket OAuth consumer whose callback URL your browser can reach.

## License

MIT. See [LICENSE](LICENSE).
