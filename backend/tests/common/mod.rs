//! A whole application on a temporary database, with a clock the test can move.

// Each test binary uses its own part of these helpers.
#![allow(dead_code)]

pub mod media;
pub mod sharing;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt as _;
use jiff::{SignedDuration, Timestamp};
use photodyssey::authentication::ProviderKind;
use photodyssey::authentication::password::PasswordHashing;
use photodyssey::configuration::HttpSettings;
use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::Clock;
use photodyssey::http::application;
use photodyssey::services::{Accounts, Library};
use photodyssey::storage::Database;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt as _;

pub const ORIGIN: &str = "https://photos.example.org";
pub const PASSWORD: &str = "correct horse battery";
pub const COOKIE_NAME: &str = "__Host-photodyssey_session";

pub fn settings() -> HttpSettings {
    HttpSettings {
        admin_origin: ORIGIN.to_owned(),
        share_origin: ORIGIN.to_owned(),
        frontend_directory: None,
        client_address_header: None,
        insecure_cookies: false,
        identity_providers: vec![ProviderKind::Password],
    }
}

pub struct TestApplication {
    pub router: Router,
    pub accounts: Accounts,
    pub library: Library,
    now: Arc<Mutex<Timestamp>>,
    _data_directory: TempDir,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub text: String,
    /// The body as received, for what is not text.
    pub bytes: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).expect("a JSON body")
    }

    pub fn header(&self, name: header::HeaderName) -> Option<&str> {
        self.headers.get(name).map(|value| value.to_str().unwrap())
    }

    /// `name=value` of the cookie that the response sets.
    pub fn cookie(&self) -> String {
        let cookie = self.header(header::SET_COOKIE).expect("a cookie");
        cookie.split(';').next().unwrap().to_owned()
    }

    #[track_caller]
    pub fn assert_problem(&self, status: u16, code: &str) {
        assert_eq!(self.status.as_u16(), status, "{}", self.text);
        assert_eq!(
            self.header(header::CONTENT_TYPE),
            Some("application/problem+json")
        );
        let body = self.json();
        assert_eq!(body["type"], "about:blank");
        assert_eq!(body["status"], status);
        assert_eq!(body["code"], code);
        assert!(body["title"].is_string());
    }
}

/// A request from the admin interface.
pub struct Call {
    method: Method,
    path: String,
    origin: Option<String>,
    headers: Vec<(String, String)>,
    body: Option<String>,
    peer: [u8; 4],
}

impl Call {
    pub fn new(method: Method, path: &str) -> Self {
        Self {
            method,
            path: path.to_owned(),
            origin: Some(ORIGIN.to_owned()),
            headers: Vec::new(),
            body: None,
            peer: [192, 0, 2, 1],
        }
    }

    pub fn cookie(self, cookie: &str) -> Self {
        self.header("cookie", cookie)
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn origin(mut self, origin: Option<&str>) -> Self {
        self.origin = origin.map(str::to_owned);
        self
    }

    pub fn json(self, body: &Value) -> Self {
        self.raw_json(&body.to_string())
    }

    pub fn raw_json(mut self, body: &str) -> Self {
        self.body = Some(body.to_owned());
        self.header("content-type", "application/json")
    }

    pub fn peer(mut self, peer: [u8; 4]) -> Self {
        self.peer = peer;
        self
    }
}

pub fn sign_in_call(username: &str, password: &str) -> Call {
    Call::new(Method::POST, "/api/admin/session/password")
        .json(&json!({ "username": username, "password": password }))
}

impl TestApplication {
    pub async fn new() -> Self {
        Self::with_settings(settings()).await
    }

    /// An application with one account, `ada`.
    pub async fn with_settings(settings: HttpSettings) -> Self {
        Self::build(settings, Vec::new()).await
    }

    /// An application that may index what is under `source_roots`.
    pub async fn with_source_roots(source_roots: Vec<std::path::PathBuf>) -> Self {
        Self::build(settings(), source_roots).await
    }

    pub async fn with_settings_and_source_roots(
        settings: HttpSettings,
        source_roots: Vec<std::path::PathBuf>,
    ) -> Self {
        Self::build(settings, source_roots).await
    }

    async fn build(settings: HttpSettings, source_roots: Vec<std::path::PathBuf>) -> Self {
        let data_directory = TempDir::new().unwrap();
        let database = Database::open(data_directory.path()).await.unwrap();
        let now = Arc::new(Mutex::new("2026-12-23T10:00:00Z".parse().unwrap()));
        let shared = Arc::clone(&now);
        let clock: Clock = Arc::new(move || *shared.lock().unwrap());
        let accounts = Accounts::new(
            database.clone(),
            PasswordHashing::new().unwrap(),
            Arc::clone(&clock),
        );
        accounts
            .create("ada", "Ada Lovelace", PASSWORD.to_owned())
            .await
            .unwrap();
        let mut library_settings = LibrarySettings::new(data_directory.path().to_owned());
        library_settings.source_roots = source_roots;
        library_settings.settle_delay = std::time::Duration::ZERO;
        let library = Library::new(database.clone(), library_settings, Arc::clone(&clock));
        Self {
            router: application(settings, database, clock, library.clone()).unwrap(),
            accounts,
            library,
            now,
            _data_directory: data_directory,
        }
    }

    pub fn advance(&self, duration: SignedDuration) {
        *self.now.lock().unwrap() += duration;
    }

    pub async fn send(&self, call: Call) -> Reply {
        let mut builder = Request::builder().method(call.method).uri(call.path);
        if let Some(origin) = call.origin {
            builder = builder.header(header::ORIGIN, origin);
        }
        for (name, value) in call.headers {
            builder = builder.header(name, value);
        }
        let mut request = builder
            .body(call.body.map_or_else(Body::empty, Body::from))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from((call.peer, 40000))));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        Reply {
            status,
            headers,
            text: String::from_utf8_lossy(&body).into_owned(),
            bytes: body.to_vec(),
        }
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.send(Call::new(Method::GET, path).origin(None)).await
    }

    /// Signs `ada` in and returns the session cookie.
    pub async fn sign_in(&self) -> String {
        let reply = self.send(sign_in_call("ada", PASSWORD)).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        reply.cookie()
    }

    pub async fn session(&self, cookie: &str) -> Reply {
        self.send(
            Call::new(Method::GET, "/api/admin/session")
                .origin(None)
                .cookie(cookie),
        )
        .await
    }
}
