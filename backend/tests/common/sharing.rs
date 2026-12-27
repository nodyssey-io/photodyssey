//! A library to share: an admin who organises it through the admin routes, and guests who
//! read it through theirs.

// Each test binary uses its own part of these helpers.
#![allow(dead_code)]

use std::collections::HashMap;

use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::media::{image, tag};
use super::{Call, PASSWORD, Reply, TestApplication, sign_in_call};
use photodyssey::configuration::HttpSettings;

pub const ADMIN: &str = "/api/admin";
pub const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

/// A photo file to make, with the tags `exiftool` writes into it.
pub struct Photo<'a> {
    pub name: &'a str,
    pub tags: Vec<String>,
}

pub fn photo<'a>(name: &'a str, tags: &[&str]) -> Photo<'a> {
    Photo {
        name,
        tags: tags.iter().map(|&tag| tag.to_owned()).collect(),
    }
}

pub struct Library {
    pub application: TestApplication,
    pub root: TempDir,
    /// Where the photos are, under the root.
    pub directory: String,
    pub cookie: String,
    pub source: String,
    /// Identifiers by file name.
    pub photos: HashMap<String, String>,
    shade: u8,
}

#[allow(clippy::struct_excessive_bools)] // Independent choices, each on or off.
#[derive(Clone)]
pub struct Options {
    pub captions: bool,
    pub ref_texts: bool,
    pub date: bool,
    pub camera: bool,
    pub location: bool,
    pub originals: bool,
}

impl Options {
    pub const DEFAULT: Self = Self {
        captions: true,
        ref_texts: false,
        date: true,
        camera: false,
        location: false,
        originals: false,
    };
    pub const EVERYTHING: Self = Self {
        captions: true,
        ref_texts: true,
        date: true,
        camera: true,
        location: true,
        originals: true,
    };
    pub const NOTHING: Self = Self {
        captions: false,
        ref_texts: false,
        date: false,
        camera: false,
        location: false,
        originals: false,
    };

    pub fn all() -> Vec<Self> {
        (0..64_u8)
            .map(|bits| Self {
                captions: bits & 1 != 0,
                date: bits & 2 != 0,
                camera: bits & 4 != 0,
                location: bits & 8 != 0,
                originals: bits & 16 != 0,
                ref_texts: bits & 32 != 0,
            })
            .collect()
    }

    pub fn json(&self) -> Value {
        json!({
            "includeCaptions": self.captions,
            "includeRefTexts": self.ref_texts,
            "includeCaptureDate": self.date,
            "includeCameraMetadata": self.camera,
            "includeLocation": self.location,
            "allowOriginalDownload": self.originals,
        })
    }
}

/// A guest who opened a link.
pub struct Guest {
    pub link: String,
    pub secret: String,
    pub cookie: String,
}

impl Guest {
    pub fn base(&self) -> String {
        format!("/api/guest/{}", self.link)
    }
}

impl Library {
    pub async fn new(directory: &str, photos: &[Photo<'_>]) -> Self {
        Self::with_settings(super::settings(), directory, photos).await
    }

    pub async fn with_settings(
        settings: HttpSettings,
        directory: &str,
        photos: &[Photo<'_>],
    ) -> Self {
        let root = TempDir::new().unwrap();
        let application = TestApplication::with_settings_and_source_roots(
            settings,
            vec![root.path().to_path_buf()],
        )
        .await;
        let cookie = application.sign_in().await;
        std::fs::create_dir_all(root.path().join(directory)).unwrap();
        let mut library = Self {
            application,
            root,
            directory: directory.to_owned(),
            cookie,
            source: String::new(),
            photos: HashMap::new(),
            shade: 0,
        };
        for one in photos {
            library.write(one);
        }
        let path = library.root.path().canonicalize().unwrap();
        let reply = library
            .post(
                "/source-directories",
                &json!({ "path": path.to_str().unwrap() }),
            )
            .await;
        reply["identifier"]
            .as_str()
            .unwrap()
            .clone_into(&mut library.source);
        library.settle().await;
        library.name_photos().await;
        library
    }

    /// Signs another admin in, who does what follows.
    pub async fn work_as(&mut self, username: &str, display_name: &str) {
        self.application
            .accounts
            .create(username, display_name, PASSWORD.to_owned())
            .await
            .unwrap();
        let reply = self
            .application
            .send(sign_in_call(username, PASSWORD))
            .await;
        self.cookie = reply.cookie();
    }

    pub fn path(&self, name: &str) -> std::path::PathBuf {
        self.root.path().join(&self.directory).join(name)
    }

    pub fn write(&mut self, one: &Photo<'_>) {
        self.shade += 9;
        let path = self.path(one.name);
        image(&path, 64, 48, self.shade);
        if !one.tags.is_empty() {
            let tags: Vec<&str> = one.tags.iter().map(String::as_str).collect();
            tag(&path, &tags);
        }
    }

    pub async fn settle(&self) {
        let indexer = self.application.library.indexer();
        indexer.scans_finished().await;
        while indexer.process_next().await.unwrap() {}
    }

    pub async fn add(&mut self, photos: &[Photo<'_>]) {
        for one in photos {
            self.write(one);
        }
        self.rescan().await;
    }

    pub async fn rescan(&mut self) {
        let path = format!("/source-directories/{}/scan", self.source);
        let reply = self.call(Method::POST, &path, None).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.text);
        self.settle().await;
        self.name_photos().await;
    }

    async fn name_photos(&mut self) {
        let timeline = self.get("/timeline").await;
        for month in timeline["months"].as_array().unwrap() {
            let month = month["month"].as_str().unwrap().to_owned();
            let items = self.get(&format!("/timeline/{month}")).await;
            for item in items["items"].as_array().unwrap() {
                let identifier = item["identifier"].as_str().unwrap();
                let detail = self.get(&format!("/media/{identifier}")).await;
                for file in detail["files"].as_array().unwrap() {
                    let path = file["path"].as_str().unwrap();
                    let name = path.rsplit('/').next().unwrap().to_owned();
                    self.photos.insert(name, identifier.to_owned());
                }
            }
        }
    }

    pub fn id(&self, name: &str) -> &str {
        &self.photos[name]
    }

    pub async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> Reply {
        let mut call = Call::new(method, &format!("{ADMIN}{path}")).cookie(&self.cookie);
        if let Some(body) = body {
            call = call.json(body);
        }
        self.application.send(call).await
    }

    pub async fn success(&self, method: Method, path: &str, body: Option<&Value>) -> Value {
        let reply = self.call(method, path, body).await;
        assert!(reply.status.is_success(), "{path}: {}", reply.text);
        if reply.status == StatusCode::NO_CONTENT {
            Value::Null
        } else {
            reply.json()
        }
    }

    pub async fn get(&self, path: &str) -> Value {
        self.success(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Value {
        self.success(Method::POST, path, Some(body)).await
    }

    pub async fn create(&self, ref_type: &str, name: &str, parent: Option<&str>) -> String {
        let reply = self
            .post(
                "/refs",
                &json!({ "refType": ref_type, "name": name, "parent": parent }),
            )
            .await;
        reply["identifier"].as_str().unwrap().to_owned()
    }

    /// The identifier of a ref made from the metadata of files.
    pub async fn named(&self, ref_type: &str, name: &str) -> String {
        let list = self.get(&format!("/refs?type={ref_type}")).await;
        list["refs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["name"] == name)
            .unwrap_or_else(|| panic!("{ref_type}/{name} in {list}"))["identifier"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Changes some fields of a ref, leaving the others.
    pub async fn change(&self, identifier: &str, fields: Value) {
        let detail = self.get(&format!("/refs/{identifier}")).await;
        let parent = detail["ancestors"]
            .as_array()
            .unwrap()
            .last()
            .map(|parent| parent["identifier"].clone());
        let cover = detail["cover"]["identifier"].clone();
        let mut body = json!({
            "revision": detail["revision"],
            "refType": detail["refType"],
            "name": detail["name"],
            "parent": parent,
            "aliases": detail["aliases"],
            "description": detail["description"]["raw"],
            "cover": cover,
        });
        for (name, value) in fields.as_object().unwrap() {
            body[name] = value.clone();
        }
        self.success(Method::PUT, &format!("/refs/{identifier}"), Some(&body))
            .await;
    }

    pub fn list(&self, names: &[&str]) -> Value {
        let identifiers: Vec<&str> = names.iter().map(|name| self.id(name)).collect();
        json!({ "kind": "list", "identifiers": identifiers })
    }

    pub async fn attach(&self, names: &[&str], refs: &[&str]) -> Value {
        let body =
            json!({ "selection": self.list(names), "action": { "kind": "attach", "refs": refs } });
        self.post("/media-operations", &body).await
    }

    pub async fn detach(&self, names: &[&str], refs: &[&str]) -> Value {
        let body =
            json!({ "selection": self.list(names), "action": { "kind": "detach", "refs": refs } });
        self.post("/media-operations", &body).await
    }

    pub async fn caption(&self, name: &str, text: &str) {
        let identifier = self.id(name);
        let revision = self.get(&format!("/media/{identifier}")).await["captionRevision"].clone();
        self.success(
            Method::PUT,
            &format!("/media/{identifier}/caption"),
            Some(&json!({ "text": text, "revision": revision })),
        )
        .await;
    }

    pub async fn never_share(&self, names: &[&str], never_shared: bool) -> Value {
        let body = json!({ "selection": self.list(names), "neverShared": never_shared });
        self.post("/media-sharing", &body).await
    }

    /// A new link on a ref: its identifier and the secret of its address.
    pub async fn link(&self, ref_node: &str, name: &str, options: &Options) -> (String, String) {
        let body = json!({
            "refNode": ref_node, "name": name, "options": options.json(), "expiresAt": null,
        });
        let created = self.post("/share-links", &body).await;
        parse_address(&created)
    }

    pub async fn set_options(&self, link: &str, options: &Options) {
        self.success(
            Method::PUT,
            &format!("/share-links/{link}"),
            Some(&json!({ "name": "", "options": options.json(), "expiresAt": null })),
        )
        .await;
    }

    pub async fn open(&self, link: &str, secret: &str) -> Reply {
        self.application
            .send(
                Call::new(Method::POST, &format!("/api/guest/{link}/session"))
                    .json(&json!({ "secret": secret })),
            )
            .await
    }

    pub async fn guest(&self, link: (String, String)) -> Guest {
        let (link, secret) = link;
        let reply = self.open(&link, &secret).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
        Guest {
            cookie: reply.cookie(),
            link,
            secret,
        }
    }

    /// A guest of a new link on a ref.
    pub async fn share(&self, ref_node: &str, options: &Options) -> Guest {
        let link = self.link(ref_node, "", options).await;
        self.guest(link).await
    }

    /// A request of a guest, under the routes of the link.
    pub async fn visit(&self, guest: &Guest, path: &str) -> Reply {
        self.application
            .send(
                Call::new(Method::GET, &format!("{}{path}", guest.base()))
                    .origin(None)
                    .cookie(&guest.cookie),
            )
            .await
    }

    pub async fn seen(&self, guest: &Guest, path: &str) -> Value {
        let reply = self.visit(guest, path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {}", reply.text);
        reply.json()
    }

    /// Every photo of the library.
    pub fn every_photo(&self) -> Vec<String> {
        let mut found: Vec<String> = self.photos.values().cloned().collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Every ref of the library.
    pub async fn every_ref(&self) -> Vec<String> {
        let mut found = Vec::new();
        for key in self.every_type().await {
            let list = self.get(&format!("/refs?type={key}")).await;
            found.extend(
                list["refs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|one| one["identifier"].as_str().unwrap().to_owned()),
            );
        }
        let mut next = 0;
        while next < found.len() {
            let list = self.get(&format!("/refs/{}/children", found[next])).await;
            for one in list["refs"].as_array().unwrap() {
                let identifier = one["identifier"].as_str().unwrap().to_owned();
                if !found.contains(&identifier) {
                    found.push(identifier);
                }
            }
            next += 1;
        }
        found.sort_unstable();
        found
    }

    pub async fn every_type(&self) -> Vec<String> {
        self.get("/ref-types").await["refTypes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["key"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The addresses of every guest route that reads, for everything the library holds.
    /// The routes are those of the `OpenAPI` document: one without a case here fails.
    pub async fn every_guest_address(&self) -> Vec<String> {
        let photos = self.every_photo();
        let refs = self.every_ref().await;
        let types = self.every_type().await;
        let mut months: Vec<String> = self.get("/timeline").await["months"]
            .as_array()
            .unwrap()
            .iter()
            .map(|month| month["month"].as_str().unwrap().to_owned())
            .collect();
        if !months.iter().any(|month| month == "undated") {
            months.push("undated".to_owned());
        }
        let filters: Vec<String> = [
            "",
            "?days=true",
            "?days=true&order=ascending",
            "?date=undated",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(
            months
                .iter()
                .filter(|month| *month != "undated")
                .map(|month| format!("?date={month}")),
        )
        .chain(refs.iter().map(|one| format!("?refs={one}")))
        .chain(refs.iter().map(|one| format!("?refs={one}&direct=true")))
        .collect();

        let document = serde_json::to_value(photodyssey::http::openapi_document()).unwrap();
        let mut addresses = Vec::new();
        for (template, operations) in document["paths"].as_object().unwrap() {
            let Some(route) = template.strip_prefix("/api/guest/{shareLinkIdentifier}") else {
                continue;
            };
            if operations.get("get").is_none() {
                assert_eq!(route, "/session", "a guest route that writes: {template}");
                continue;
            }
            match route {
                "" | "/dates" | "/ref-types" => addresses.push(route.to_owned()),
                "/timeline" => {
                    addresses.extend(filters.iter().map(|query| format!("/timeline{query}")));
                }
                "/view-refs" => {
                    addresses.extend(filters.iter().map(|query| format!("/view-refs{query}")));
                }
                "/timeline/{month}" => {
                    for month in &months {
                        addresses.push(format!("/timeline/{month}"));
                        addresses.push(format!("/timeline/{month}?order=ascending"));
                        addresses.extend(
                            refs.iter()
                                .map(|one| format!("/timeline/{month}?refs={one}")),
                        );
                    }
                }
                "/media/{identifier}" => {
                    addresses.extend(photos.iter().map(|one| format!("/media/{one}")));
                }
                "/media/{identifier}/images/{size}" => {
                    for one in &photos {
                        for size in ["thumbnail", "preview", "full"] {
                            addresses.push(format!("/media/{one}/images/{size}"));
                        }
                    }
                }
                "/media/{identifier}/original" => {
                    addresses.extend(photos.iter().map(|one| format!("/media/{one}/original")));
                }
                "/media/{identifier}/video" => {
                    addresses.extend(photos.iter().map(|one| format!("/media/{one}/video")));
                }
                "/media/{identifier}/video/status" => {
                    addresses.extend(
                        photos
                            .iter()
                            .map(|one| format!("/media/{one}/video/status")),
                    );
                }
                "/refs" => addresses.extend(types.iter().map(|key| format!("/refs?type={key}"))),
                "/refs/{identifier}" => {
                    addresses.extend(refs.iter().map(|one| format!("/refs/{one}")));
                }
                "/refs/{identifier}/children" => {
                    addresses.extend(refs.iter().map(|one| format!("/refs/{one}/children")));
                }
                _ => panic!("no isolation case for the guest route {template}"),
            }
        }
        assert!(addresses.len() > 20);
        addresses
    }
}

/// The link identifier and the secret of a created or replaced address.
pub fn parse_address(created: &Value) -> (String, String) {
    let address = created["address"].as_str().unwrap();
    let (path, secret) = address.split_once('#').unwrap();
    let link = path.rsplit('/').next().unwrap();
    (link.to_owned(), secret.to_owned())
}

/// Status, headers and body: everything a guest is given.
pub fn everything(reply: &Reply) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let mut headers: Vec<(String, String)> = reply
        .headers
        .iter()
        .filter(|(name, _)| *name != header::SET_COOKIE)
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    headers.sort();
    (reply.status.as_u16(), headers, reply.bytes.clone())
}
