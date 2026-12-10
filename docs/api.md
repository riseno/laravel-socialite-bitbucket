# laravel-socialite-bitbucket reference

Every public item is at the crate root, as `laravel_socialite_bitbucket::Name`. The [README](../README.md) shows how to use them, and [docs.rs](https://docs.rs/laravel-socialite-bitbucket) has the full documentation.

- [Items](#items)
- [Configuration](#configuration)
- [The user](#the-user)
- [Errors](#errors)
- [What Bitbucket is sent](#what-bitbucket-is-sent)
- [The login in the session](#the-login-in-the-session)

## Items

| Item | What it does |
| --- | --- |
| `BitbucketServiceProvider` | Registers `Bitbucket` under `PROVIDER` |
| `Bitbucket` | The social `Driver`: Bitbucket's authorize and token URLs, and the scopes `account email`. Its `user` always fails with `social::Error::Provider`, since the login finishes in `callback` |
| `redirect(session: Session) -> laravel::Result<Redirect>` | Route handler that keeps a new [login](#the-login-in-the-session) in the session and redirects to Bitbucket |
| `callback(session: Session, callback: Query<Callback>) -> Result<social::User, social::Error>` | Checks the callback's `state` against the session's login, exchanges the code, and reads the user's profile and primary address. See [The user](#the-user) |
| `Callback` | The callback's query: `code`, `state`, `error` and `error_description`, each optional |
| `refresh(refresh_token: &str) -> Result<Token, social::Error>` | A new token for the user's refresh token. Panics outside an application context |
| `PROVIDER` | `"bitbucket"`: the driver's name, and the prefix of the variables |

## Configuration

These are read the way the built-in providers' variables are.

| Variable | Default | Meaning |
| --- | --- | --- |
| `BITBUCKET_CLIENT_ID` | empty | The OAuth consumer's Key |
| `BITBUCKET_CLIENT_SECRET` | empty | The OAuth consumer's Secret |
| `BITBUCKET_REDIRECT_URI` | `/auth/bitbucket/callback` | The callback URL, which must be under the consumer's Callback URL. A path is relative to the application's URL |

While the key or secret is empty, `redirect`, `callback` and `refresh` fail with `NotConfigured`, and a warning names the variables to set.

## The user

What `callback` fills in on `social::User`. An empty value is `None`.

| Field | Value |
| --- | --- |
| `provider` | `bitbucket` |
| `id` | The account's `uuid`, such as `{a3b9c0d1-...}`, braces included |
| `nickname` | `nickname` |
| `name` | `display_name` |
| `email` | The primary address from `/2.0/user/emails`, `verified` when its `is_confirmed` is `true`. `None` when the addresses can't be read, such as without the **Account: Email** permission, and a warning says why |
| `avatar` | `links.avatar.href` |
| `token` | `access_token`, `refresh_token`, `expires_at` from `expires_in`, and the granted `scopes` |
| `raw` | The `/2.0/user` response, including the Atlassian `account_id` |

## Errors

`redirect`, `callback` and `refresh` fail with these `social::Error` variants. Returned with `?`, each answers with its own status.

| Error | Status | When |
| --- | --- | --- |
| `NotConfigured` | 404 | `BITBUCKET_CLIENT_ID` or `BITBUCKET_CLIENT_SECRET` is empty |
| `Denied` | 403 | The user cancelled at Bitbucket (`error=access_denied`) |
| `InvalidState` | 403 | No login is waiting in the session, the callback's `state` doesn't match it, or Bitbucket sent no code |
| `Provider` | 502 | Bitbucket sent another error to the callback, the token endpoint couldn't be reached or refused the code or refresh token, a response can't be read, or the profile has no `uuid` |

## What Bitbucket is sent

| Request | Parameters |
| --- | --- |
| Redirect to `https://bitbucket.org/site/oauth2/authorize` | `client_id`, `redirect_uri`, `response_type=code`, `scope=account email` and `state` (40 random characters). No PKCE code challenge |
| `POST https://bitbucket.org/site/oauth2/access_token`, from `callback` | The key and secret by HTTP Basic auth, and the form `grant_type=authorization_code`, `code`, `redirect_uri` |
| `POST https://bitbucket.org/site/oauth2/access_token`, from `refresh` | The key and secret by HTTP Basic auth, and the form `grant_type=refresh_token`, `refresh_token` |
| `GET https://api.bitbucket.org/2.0/user` | The access token as a bearer token |
| `GET https://api.bitbucket.org/2.0/user/emails` | The access token as a bearer token. Only the first page, 10 addresses, is read |

## The login in the session

`redirect` puts the login under the session key `bitbucket_login`: its `state` and the `redirect_uri` it sent. `callback` pulls it from the session, so each login's callback works once, and compares the `state` in constant time.
