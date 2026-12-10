//! Signing in with Bitbucket from the redirect to a logged-in session, with Bitbucket's token
//! endpoint and API faked by `client::fake()`. The README's code, apart from At a glance, is in it
//! word for word, in the modules a Laravel app keeps it in.

use std::collections::HashMap;

use laravel::auth::social;
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{self, FakeHandler, HttpFake, Request};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const TOKEN_URL: &str = "https://bitbucket.org/site/oauth2/access_token";
/// `client-id:client-secret`, the consumer's key and secret.
const BASIC_AUTH: &str = "Basic Y2xpZW50LWlkOmNsaWVudC1zZWNyZXQ=";
const UUID: &str = "{c0ffee00-1234-4abc-9def-0123456789ab}";
const AVATAR: &str = "https://avatar-management.services.atlassian.com/ada/128";

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("BITBUCKET_CLIENT_ID", "client-id"),
            ("BITBUCKET_CLIENT_SECRET", "client-secret"),
        ])
        .with_providers(|providers| {
            providers.add(laravel_socialite_bitbucket::BitbucketServiceProvider);
        })
        .with_services(|app| {
            app.singleton(async |_| Ok(models::Users::default()));
        })
        .with_auth(|auth, _| {
            auth.session::<models::Users>();
            auth.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                routes::web::routes(route);
                routes::pages(route);
            });
        })
}

/// Ada's `/2.0/user/emails`: a confirmed primary address unless `confirmed` is false, and an old
/// confirmed one.
fn emails(confirmed: bool) -> Value {
    json!({
        "pagelen": 10,
        "page": 1,
        "size": 2,
        "values": [
            { "type": "email", "email": "old@example.com", "is_primary": false, "is_confirmed": true },
            { "type": "email", "email": "ada@example.com", "is_primary": true, "is_confirmed": confirmed },
        ],
    })
}

/// Fakes Bitbucket's token endpoint, and its API answering Ada's token with her profile and
/// `emails`.
fn fake_bitbucket(emails: impl Into<FakeHandler>) -> HttpFake {
    client::fake()
        .with(
            "bitbucket.org/site/oauth2/access_token",
            json!({
                "access_token": "a.bitbucket",
                "scopes": "account email",
                "expires_in": 7200,
                "refresh_token": "r.bitbucket",
                "token_type": "bearer",
                "state": "authorization_code",
            }),
        )
        .with("api.bitbucket.org/2.0/user", |request: &Request| {
            if !request.has_header("authorization", "Bearer a.bitbucket") {
                return FakeHandler::from(401);
            }
            json!({
                "type": "user",
                "uuid": UUID,
                "account_id": "557058:0f3c1a2b-4d5e-4f60-8172-839405a6b7c8",
                "nickname": "ada",
                "display_name": "Ada Lovelace",
                "account_status": "active",
                "links": {
                    "avatar": { "href": AVATAR },
                    "html": { "href": "https://bitbucket.org/%7Bc0ffee00-1234-4abc-9def-0123456789ab%7D/" },
                },
            })
            .into()
        })
        .with("api.bitbucket.org/2.0/user/emails", emails)
        .prevent_stray_requests()
}

/// Visits the redirect route, and returns its response with the authorization URL's query.
async fn start(app: &Application) -> (TestResponse, HashMap<String, String>) {
    let response = app.get("/auth/bitbucket/redirect").await;
    let location = response
        .header("location")
        .expect("the redirect has a location");
    let (url, query) = location.split_once('?').unwrap();
    assert_eq!(url, "https://bitbucket.org/site/oauth2/authorize");
    let query = serde_urlencoded::from_str(query).unwrap();

    (response, query)
}

/// Comes back from Bitbucket to the callback with `query`, in the session `started` began.
async fn finish(app: &Application, started: &TestResponse, query: &[(&str, &str)]) -> TestResponse {
    let query = serde_urlencoded::to_string(query).unwrap();

    app.get(format!("/auth/bitbucket/callback?{query}"))
        .with_cookies_from(started)
        .await
}

#[tokio::test]
async fn users_sign_in_with_bitbucket() {
    let app = configure().create();
    app.travel_to(Timestamp::from_second(NOW).unwrap());
    app.scope(async || {
        let (started, query) = start(&app).await;

        assert_eq!(query["client_id"], "client-id");
        assert_eq!(
            query["redirect_uri"],
            "http://localhost/auth/bitbucket/callback"
        );
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["scope"], "account email");
        assert_eq!(query["state"].len(), 40);
        assert_eq!(query.len(), 5, "Bitbucket gets no PKCE code challenge");

        let http = fake_bitbucket(emails(true));
        let logged_in = finish(
            &app,
            &started,
            &[("code", "c0de"), ("state", &query["state"])],
        )
        .await;
        logged_in
            .assert_redirect_to("/dashboard")
            .assert_authenticated();

        http.assert_sent(|request| {
            request.url() == TOKEN_URL
                && request.has_header("authorization", BASIC_AUTH)
                && request.data()
                    == json!({
                        "grant_type": "authorization_code",
                        "code": "c0de",
                        "redirect_uri": "http://localhost/auth/bitbucket/callback",
                    })
        });
        http.assert_sent(|request| {
            request.url() == "https://api.bitbucket.org/2.0/user/emails"
                && request.has_header("authorization", "Bearer a.bitbucket")
        });

        app.get("/dashboard")
            .with_cookies_from(&logged_in)
            .await
            .assert_ok()
            .assert_json(json!({
                "provider": "bitbucket",
                "id": UUID,
                "name": "Ada Lovelace",
                "nickname": "ada",
                "email": "ada@example.com",
                "avatar": AVATAR,
                "account_id": "557058:0f3c1a2b-4d5e-4f60-8172-839405a6b7c8",
                "token": {
                    "access": "a.bitbucket",
                    "refresh": "r.bitbucket",
                    "expires_at": Timestamp::from_second(NOW + 7200).unwrap(),
                    "scopes": ["account", "email"],
                },
            }));
    })
    .await;
}

#[tokio::test]
async fn users_without_a_confirmed_email_go_back_to_the_login_page() {
    // An unconfirmed primary address, and a consumer without the email permission.
    let unconfirmed: [FakeHandler; 2] = [emails(false).into(), FakeHandler::from(403)];
    for emails in unconfirmed {
        let app = configure().create();
        app.scope(async || {
            let (started, query) = start(&app).await;
            let _http = fake_bitbucket(emails);

            finish(
                &app,
                &started,
                &[("code", "c0de"), ("state", &query["state"])],
            )
            .await
            .assert_redirect_to("/")
            .assert_session_has("status", "We couldn't confirm your email address.")
            .assert_guest();
        })
        .await;
    }
}

#[tokio::test]
async fn a_state_from_another_login_is_refused() {
    let app = configure().create();
    app.scope(async || {
        let (started, query) = start(&app).await;
        let http = fake_bitbucket(emails(true));

        finish(
            &app,
            &started,
            &[("code", "c0de"), ("state", "not-this-login")],
        )
        .await
        .assert_status(403);
        // Each login's callback works once, so the session's login is gone.
        finish(
            &app,
            &started,
            &[("code", "c0de"), ("state", &query["state"])],
        )
        .await
        .assert_status(403);
        http.assert_nothing_sent();
    })
    .await;
}

#[tokio::test]
async fn a_cancelled_login_goes_back_to_the_login_page() {
    let app = configure().create();
    app.scope(async || {
        let (started, query) = start(&app).await;
        let http = fake_bitbucket(emails(true));

        finish(
            &app,
            &started,
            &[
                ("error", "access_denied"),
                ("error_description", "The user denied access."),
                ("state", &query["state"]),
            ],
        )
        .await
        .assert_redirect_to("/")
        .assert_guest();
        http.assert_nothing_sent();
    })
    .await;
}

#[tokio::test]
async fn a_code_bitbucket_refuses_fails_the_login() {
    let app = configure().create();
    app.scope(async || {
        let (started, query) = start(&app).await;
        let _http = client::fake()
            .with(
                "bitbucket.org/site/oauth2/access_token",
                client::response().status(400).json(json!({
                    "error": "invalid_grant",
                    "error_description": "The authorization code is invalid or expired.",
                })),
            )
            .prevent_stray_requests();

        finish(
            &app,
            &started,
            &[("code", "c0de"), ("state", &query["state"])],
        )
        .await
        .assert_status(502)
        .assert_guest();
    })
    .await;
}

#[tokio::test]
async fn tokens_refresh() -> Result<(), social::Error> {
    let app = configure().create();
    app.travel_to(Timestamp::from_second(NOW).unwrap());
    app.scope(async || {
        let http = client::fake()
            .with(
                "bitbucket.org/site/oauth2/access_token",
                json!({
                    "access_token": "a2.bitbucket",
                    "scopes": "account email",
                    "expires_in": 7200,
                    "refresh_token": "r2.bitbucket",
                    "token_type": "bearer",
                    "state": "refresh_token",
                }),
            )
            .prevent_stray_requests();
        let refresh_token = "r.bitbucket";

        let token = laravel_socialite_bitbucket::refresh(refresh_token).await?;

        assert_eq!(token.access, "a2.bitbucket");
        assert_eq!(token.refresh.as_deref(), Some("r2.bitbucket"));
        assert_eq!(
            token.expires_at,
            Some(Timestamp::from_second(NOW + 7200).unwrap())
        );
        http.assert_sent(|request| {
            request.url() == TOKEN_URL
                && request.has_header("authorization", BASIC_AUTH)
                && request.data()
                    == json!({ "grant_type": "refresh_token", "refresh_token": "r.bitbucket" })
        });
        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_callback_url_may_be_a_path_on_the_apps_url() {
    let app = configure()
        .with_envs([("BITBUCKET_REDIRECT_URI", "/login/bitbucket/callback")])
        .create();
    app.scope(async || {
        let (_, query) = start(&app).await;

        assert_eq!(
            query["redirect_uri"],
            "http://localhost/login/bitbucket/callback"
        );
    })
    .await;
}

#[tokio::test]
async fn bitbucket_is_not_found_until_its_consumer_is_set() {
    configure()
        .with_envs([("BITBUCKET_CLIENT_SECRET", "")])
        .create()
        .get("/auth/bitbucket/redirect")
        .await
        .assert_status(404);
}

mod routes {
    use laravel::auth::Authenticate;
    use laravel::prelude::*;

    use crate::http::handlers::{dashboard, login};

    pub mod web {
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
    }

    pub fn pages(route: &mut Router) {
        route.get("/", login::show);
        route.middleware(Authenticate).group(|route| {
            route.get("/dashboard", dashboard::show);
        });
    }
}

mod http {
    pub mod handlers {
        pub mod social {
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

            /// The guide's lookup, in memory: the user Bitbucket identified, or a new one with
            /// the address Bitbucket confirmed.
            async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
                let users = laravel::resolve::<crate::models::Users>().await?;
                let mut users = users.0.lock().expect("unpoisoned");
                if let Some(user) = users.get(&profile.id) {
                    return Ok(Some(user.clone()));
                }
                let Some(email) = profile.verified_email() else {
                    return Ok(None);
                };

                let user = User {
                    provider: profile.provider.clone(),
                    id: profile.id.clone(),
                    name: profile.name.clone(),
                    nickname: profile.nickname.clone(),
                    email: email.to_owned(),
                    avatar: profile.avatar.clone(),
                    account_id: profile.raw["account_id"].as_str().map(str::to_owned),
                    token: profile.token.clone(),
                    remember_token: None,
                };
                users.insert(user.id.clone(), user.clone());

                Ok(Some(user))
            }
        }

        pub mod login {
            #[laravel::auth::page(login)]
            pub async fn show() -> &'static str {
                "Log in with Bitbucket"
            }
        }

        pub mod dashboard {
            use laravel::prelude::*;

            use crate::models::User;

            /// The user as their login stored them.
            #[laravel::auth::page(home)]
            pub async fn show(Authenticated(user): Authenticated<User>) -> Json<User> {
                Json(user)
            }
        }
    }
}

mod models {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use laravel::auth::social::{Provider, Token};
    use laravel::auth::{Authenticatable, UserProvider};
    use laravel::hash::PasswordHash;
    use serde::Serialize;

    /// A Bitbucket user, with the token their login issued.
    #[derive(Clone, Serialize)]
    pub struct User {
        pub provider: Provider,
        /// Bitbucket's `uuid`.
        pub id: String,
        pub name: Option<String>,
        pub nickname: Option<String>,
        pub email: String,
        pub avatar: Option<String>,
        pub account_id: Option<String>,
        pub token: Token,
        #[serde(skip)]
        pub remember_token: Option<String>,
    }

    impl Authenticatable for User {
        type Id = String;

        fn auth_id(&self) -> String {
            self.id.clone()
        }

        fn auth_password(&self) -> Option<&PasswordHash> {
            None
        }

        fn remember_token(&self) -> Option<&str> {
            self.remember_token.as_deref()
        }
    }

    /// The users who signed in, by `uuid`.
    #[derive(Default)]
    pub struct Users(pub Mutex<HashMap<String, User>>);

    impl UserProvider for Users {
        type User = User;

        async fn find(&self, id: &String) -> laravel::Result<Option<User>> {
            Ok(self.0.lock().expect("unpoisoned").get(id).cloned())
        }

        async fn find_for_login(&self, _login: &str) -> laravel::Result<Option<User>> {
            Ok(None)
        }

        async fn update_password(
            &self,
            _user: &User,
            _password: &PasswordHash,
        ) -> laravel::Result<()> {
            Ok(())
        }

        async fn update_remember_token(&self, user: &User, token: &str) -> laravel::Result<()> {
            if let Some(user) = self.0.lock().expect("unpoisoned").get_mut(&user.id) {
                user.remember_token = Some(token.to_owned());
            }
            Ok(())
        }
    }
}
