//! Refs, captions and operations, through the HTTP routes.

mod common;

use axum::http::{Method, StatusCode};
use common::media::{age, image, tag};
use common::{Call, TestApplication};
use jiff::SignedDuration;
use photodyssey::domain::{
    CaptureDate, Exposure, MediaKind, SourceDirectoryIdentifier, system_clock,
};
use photodyssey::services::Annotations;
use photodyssey::storage::{Database, FoundFile, NewItem, ScanChanges};
use serde_json::{Value, json};
use tempfile::TempDir;

const ADMIN: &str = "/api/admin";
const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

struct Fixture {
    application: TestApplication,
    root: TempDir,
    cookie: String,
    source: String,
    /// Identifiers of the photos, in the order of their names.
    photos: Vec<String>,
}

/// A photo to make: name, month of 2026 if dated, and tags to write.
type Photo<'a> = (&'a str, Option<u32>, &'a [&'a str]);

impl Fixture {
    async fn empty() -> Self {
        let root = TempDir::new().unwrap();
        let application = TestApplication::with_source_roots(vec![root.path().to_path_buf()]).await;
        let cookie = application.sign_in().await;
        Self {
            application,
            root,
            cookie,
            source: String::new(),
            photos: Vec::new(),
        }
    }

    async fn new(photos: &[Photo<'_>]) -> Self {
        let mut fixture = Self::empty().await;
        for (index, (name, month, tags)) in photos.iter().enumerate() {
            fixture.write(name, u8::try_from(index * 20 + 10).unwrap(), *month, tags);
        }
        let path = fixture.root.path().canonicalize().unwrap();
        let reply = fixture
            .post(
                "/source-directories",
                &json!({ "path": path.to_str().unwrap() }),
            )
            .await;
        reply["identifier"]
            .as_str()
            .unwrap()
            .clone_into(&mut fixture.source);
        fixture.settle().await;
        let names: Vec<&str> = photos.iter().map(|photo| photo.0).collect();
        fixture.photos = fixture.identifiers(&names).await;
        fixture
    }

    /// Three photos: July, June, and one without a date.
    async fn three() -> Self {
        Self::new(&[
            ("a.jpg", Some(7), &[]),
            ("b.jpg", Some(6), &[]),
            ("c.jpg", None, &[]),
        ])
        .await
    }

    fn write(&self, name: &str, shade: u8, month: Option<u32>, tags: &[&str]) {
        let path = self.root.path().join(name);
        image(&path, 64, 48, shade);
        let mut arguments: Vec<String> = tags.iter().map(|&tag| tag.to_owned()).collect();
        if let Some(month) = month {
            arguments.push(format!("-DateTimeOriginal=2026:{month:02}:14 09:30:00"));
        }
        if !arguments.is_empty() {
            let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
            tag(&path, &arguments);
        }
    }

    async fn settle(&self) {
        let indexer = self.application.library.indexer();
        indexer.scans_finished().await;
        while indexer.process_next().await.unwrap() {}
    }

    async fn rescan(&self) {
        let path = format!("/source-directories/{}/scan", self.source);
        let reply = self.call(Method::POST, &path, None).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.text);
        self.settle().await;
    }

    async fn identifiers(&self, names: &[&str]) -> Vec<String> {
        let timeline = self.get("/timeline").await;
        let mut found = vec![String::new(); names.len()];
        for month in timeline["months"].as_array().unwrap() {
            let month = month["month"].as_str().unwrap();
            for item in self.get(&format!("/timeline/{month}")).await["items"]
                .as_array()
                .unwrap()
            {
                let identifier = item["identifier"].as_str().unwrap();
                let detail = self.media(identifier).await;
                let path = detail["files"][0]["path"].as_str().unwrap().to_owned();
                if let Some(index) = names.iter().position(|name| path.ends_with(name)) {
                    identifier.clone_into(&mut found[index]);
                }
            }
        }
        found
    }

    async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> common::Reply {
        let mut call = Call::new(method, &format!("{ADMIN}{path}")).cookie(&self.cookie);
        if let Some(body) = body {
            call = call.json(body);
        }
        self.application.send(call).await
    }

    async fn success(&self, method: Method, path: &str, body: Option<&Value>) -> Value {
        let reply = self.call(method, path, body).await;
        assert!(reply.status.is_success(), "{path}: {}", reply.text);
        if reply.status == StatusCode::NO_CONTENT {
            Value::Null
        } else {
            reply.json()
        }
    }

    async fn get(&self, path: &str) -> Value {
        self.success(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: &Value) -> Value {
        self.success(Method::POST, path, Some(body)).await
    }

    async fn refused(&self, method: Method, path: &str, body: Value, status: u16, code: &str) {
        let body = (!body.is_null()).then_some(body);
        self.call(method, path, body.as_ref())
            .await
            .assert_problem(status, code);
    }

    async fn create(&self, ref_type: &str, name: &str, parent: Option<&str>) -> String {
        let reply = self
            .post(
                "/refs",
                &json!({ "refType": ref_type, "name": name, "parent": parent }),
            )
            .await;
        reply["identifier"].as_str().unwrap().to_owned()
    }

    async fn detail(&self, identifier: &str) -> Value {
        self.get(&format!("/refs/{identifier}")).await
    }

    /// The body that would leave a ref as it is.
    async fn unchanged(&self, identifier: &str) -> Value {
        let detail = self.detail(identifier).await;
        let parent = detail["ancestors"]
            .as_array()
            .unwrap()
            .last()
            .map(|parent| parent["identifier"].clone());
        json!({
            "revision": detail["revision"],
            "refType": detail["refType"],
            "name": detail["name"],
            "parent": parent,
            "aliases": detail["aliases"],
            "description": detail["description"]["raw"],
            "cover": null,
        })
    }

    async fn change(&self, identifier: &str, fields: Value) -> Value {
        let mut body = self.unchanged(identifier).await;
        for (name, value) in fields.as_object().unwrap() {
            body[name] = value.clone();
        }
        self.success(Method::PUT, &format!("/refs/{identifier}"), Some(&body))
            .await
    }

    async fn media(&self, identifier: &str) -> Value {
        self.get(&format!("/media/{identifier}")).await
    }

    async fn raw(&self, photo: usize) -> String {
        self.media(&self.photos[photo]).await["caption"]["raw"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn caption(&self, photo: usize, text: &str) -> Value {
        let identifier = &self.photos[photo];
        let revision = self.media(identifier).await["captionRevision"].clone();
        self.success(
            Method::PUT,
            &format!("/media/{identifier}/caption"),
            Some(&json!({ "text": text, "revision": revision })),
        )
        .await
    }

    /// `Type/Name:origin+origin`, sorted.
    async fn carried(&self, photo: usize) -> Vec<String> {
        let media = self.media(&self.photos[photo]).await;
        let mut carried: Vec<String> = media["refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                let origins: Vec<&str> = entry["origins"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|origin| origin.as_str().unwrap())
                    .collect();
                format!("{}:{}", path(&entry["refNode"]), origins.join("+"))
            })
            .collect();
        carried.sort_unstable();
        carried
    }

    fn list(&self, photos: &[usize]) -> Value {
        let identifiers: Vec<&String> = photos.iter().map(|&photo| &self.photos[photo]).collect();
        json!({ "kind": "list", "identifiers": identifiers })
    }

    async fn apply(&self, photos: &[usize], action: Value) -> Value {
        let body = json!({ "selection": self.list(photos), "action": action });
        self.post("/media-operations", &body).await
    }

    async fn undo(&self, operation: &Value) -> Value {
        let identifier = operation["identifier"].as_str().unwrap();
        self.post(&format!("/media-operations/{identifier}/undo"), &json!({}))
            .await
    }

    async fn total(&self, query: &str) -> u64 {
        self.get(&format!("/timeline?{query}")).await["totalCount"]
            .as_u64()
            .unwrap()
    }

    /// The identifiers of the refs a suggestion search finds, as paths.
    async fn suggested(&self, text: &str) -> Vec<String> {
        let found = self.get(&format!("/ref-suggestions?text={text}")).await;
        found["refs"].as_array().unwrap().iter().map(path).collect()
    }

    async fn find(&self, ref_type: &str, name: &str) -> Value {
        let list = self.get(&format!("/refs?type={ref_type}")).await;
        list["refs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["name"] == name)
            .unwrap_or_else(|| panic!("{ref_type}/{name} in {list}"))
            .clone()
    }
}

fn path(label: &Value) -> String {
    label["ancestors"]
        .as_array()
        .unwrap()
        .iter()
        .chain(std::iter::once(label))
        .map(|node| {
            format!(
                "{}/{}",
                node["refType"].as_str().unwrap(),
                node["name"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[tokio::test]
async fn every_new_route_needs_a_session() {
    let application = TestApplication::new().await;
    let item = format!("{ADMIN}/refs/{UNKNOWN}");
    for (method, route) in [
        (Method::GET, format!("{ADMIN}/ref-types")),
        (Method::POST, format!("{ADMIN}/ref-types")),
        (Method::PUT, format!("{ADMIN}/ref-types/Album")),
        (Method::DELETE, format!("{ADMIN}/ref-types/Album")),
        (Method::GET, format!("{ADMIN}/refs?type=Album")),
        (Method::POST, format!("{ADMIN}/refs")),
        (Method::GET, item.clone()),
        (Method::PUT, item.clone()),
        (Method::DELETE, item.clone()),
        (Method::GET, format!("{item}/children")),
        (Method::PUT, format!("{item}/display")),
        (Method::POST, format!("{item}/merge")),
        (Method::GET, format!("{item}/backlinks")),
        (Method::GET, format!("{item}/counts")),
        (Method::GET, format!("{ADMIN}/ref-suggestions?text=a")),
        (Method::POST, format!("{ADMIN}/text-previews")),
        (Method::PUT, format!("{ADMIN}/media/{UNKNOWN}/caption")),
        (Method::POST, format!("{ADMIN}/selection-summaries")),
        (Method::POST, format!("{ADMIN}/media-operations")),
        (
            Method::POST,
            format!("{ADMIN}/media-operations/{UNKNOWN}/undo"),
        ),
    ] {
        let reply = application
            .send(Call::new(method, &route).json(&json!({})))
            .await;
        reply.assert_problem(401, "authentication_required");
    }
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, read from top to bottom.
async fn ref_types() {
    let fixture = Fixture::empty().await;
    let types = fixture.get("/ref-types").await;
    let types = types["refTypes"].as_array().unwrap();
    let keys: Vec<&str> = types
        .iter()
        .map(|one| one["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "Album",
            "Person",
            "Country",
            "Region",
            "City",
            "Place",
            "Event",
            "Activity",
            "Animal",
            "Photographer",
            "Keyword",
            "Camera",
            "Lens"
        ]
    );
    assert_eq!(types[2]["names"], json!({ "en": "Country", "fr": "Pays" }));
    assert_eq!(types[0]["visibleToGuests"], false);
    assert_eq!(types[1]["visibleToGuests"], true);
    for one in types {
        let order = if one["key"] == "Album" {
            "ascending"
        } else {
            "descending"
        };
        assert_eq!(one["sortOrder"], order, "{}", one["key"]);
        assert_eq!(one["grouping"], "month", "{}", one["key"]);
    }

    let new = |key: &str, fr: Value| json!({ "key": key, "names": { "en": null, "fr": fr }, "icon": "star", "color": "pink", "sortOrder": "ascending", "grouping": "day" });
    let created = fixture
        .post("/ref-types", &new(" Boat ", json!("Bateau")))
        .await;
    assert_eq!(created["key"], "Boat");
    assert_eq!(created["builtIn"], false);
    assert_eq!(created["refCount"], 0);
    assert_eq!(created["sortOrder"], "ascending");
    assert_eq!(created["grouping"], "day");
    for (body, status, code) in [
        (new("boat", Value::Null), 409, "ref_type_exists"),
        (new("BATEAU", Value::Null), 409, "ref_type_exists"),
        (new("Truc", json!("evenement")), 409, "ref_type_exists"),
        (new("a/b", Value::Null), 422, "invalid_name"),
        (new(&"a".repeat(61), Value::Null), 422, "invalid_name"),
        (json!({ "key": "X" }), 400, "malformed_request"),
    ] {
        fixture
            .refused(Method::POST, "/ref-types", body, status, code)
            .await;
    }

    let change = json!({
        "names": { "en": "Ship", "fr": "Navire" }, "icon": "tag", "color": "red",
        "visibleToGuests": false, "sortOrder": "ascending", "grouping": "none",
    });
    let updated = fixture
        .success(Method::PUT, "/ref-types/Boat", Some(&change))
        .await;
    assert_eq!(updated["names"]["fr"], "Navire");
    assert_eq!(updated["visibleToGuests"], false);
    let built_in = fixture
        .success(Method::PUT, "/ref-types/Country", Some(&change))
        .await;
    assert_eq!(built_in["names"]["fr"], "Pays");
    assert_eq!(built_in["color"], "red");
    assert_eq!(built_in["sortOrder"], "ascending");
    assert_eq!(built_in["grouping"], "none");
    let listed = fixture.get("/ref-types").await;
    assert_eq!(listed["refTypes"][2]["grouping"], "none");
    let mut unknown = change.clone();
    unknown["grouping"] = json!("week");
    fixture
        .refused(
            Method::PUT,
            "/ref-types/Country",
            unknown,
            400,
            "malformed_request",
        )
        .await;
    fixture
        .refused(Method::PUT, "/ref-types/Nope", change, 404, "not_found")
        .await;

    let boat = fixture.create("Boat", "Calypso", None).await;
    for key in ["Boat", "Album"] {
        fixture
            .refused(
                Method::DELETE,
                &format!("/ref-types/{key}"),
                Value::Null,
                409,
                "ref_type_in_use",
            )
            .await;
    }
    fixture
        .success(Method::DELETE, &format!("/refs/{boat}"), None)
        .await;
    fixture
        .success(Method::DELETE, "/ref-types/Boat", None)
        .await;
    fixture
        .refused(
            Method::DELETE,
            "/ref-types/Boat",
            Value::Null,
            404,
            "not_found",
        )
        .await;
}

#[tokio::test]
async fn the_display_of_a_ref() {
    let fixture = Fixture::empty().await;
    let trip = fixture.create("Album", "Trip", None).await;
    let other = fixture.create("Album", "Other", None).await;
    let display = |identifier: &str| format!("/refs/{identifier}/display");
    let detail = fixture.detail(&trip).await;
    assert_eq!(detail["sortOrder"], Value::Null);
    assert_eq!(detail["grouping"], Value::Null);

    let chosen = json!({ "sortOrder": "descending", "grouping": "day" });
    let set = fixture
        .success(Method::PUT, &display(&trip), Some(&chosen))
        .await;
    assert_eq!(set["sortOrder"], "descending");
    assert_eq!(set["grouping"], "day");
    assert_eq!(set["revision"], detail["revision"]);

    // An edit started before the display changed does not conflict, and keeps it.
    let mut body = fixture.unchanged(&trip).await;
    body["revision"] = detail["revision"].clone();
    body["name"] = json!("Journey");
    let renamed = fixture
        .success(Method::PUT, &format!("/refs/{trip}"), Some(&body))
        .await;
    assert_eq!(renamed["sortOrder"], "descending");
    assert_eq!(renamed["grouping"], "day");

    let merged = fixture
        .post(&format!("/refs/{trip}/merge"), &json!({ "into": other }))
        .await;
    assert_eq!(merged["sortOrder"], Value::Null);
    assert_eq!(merged["grouping"], Value::Null);
    let one = fixture
        .success(
            Method::PUT,
            &display(&other),
            Some(&json!({ "sortOrder": null, "grouping": "none" })),
        )
        .await;
    assert_eq!(one["sortOrder"], Value::Null);
    assert_eq!(one["grouping"], "none");
    let source = fixture.create("Album", "Source", None).await;
    fixture
        .success(Method::PUT, &display(&source), Some(&chosen))
        .await;
    let kept = fixture
        .post(&format!("/refs/{source}/merge"), &json!({ "into": other }))
        .await;
    assert_eq!(kept["sortOrder"], Value::Null);
    assert_eq!(kept["grouping"], "none");
    let back = json!({ "sortOrder": null, "grouping": null });
    let followed = fixture
        .success(Method::PUT, &display(&other), Some(&back))
        .await;
    assert_eq!(followed["grouping"], Value::Null);

    for identifier in [UNKNOWN, "nonsense", trip.as_str()] {
        fixture
            .refused(
                Method::PUT,
                &display(identifier),
                chosen.clone(),
                404,
                "not_found",
            )
            .await;
    }
    fixture
        .refused(
            Method::PUT,
            &display(&other),
            json!({ "sortOrder": "newest", "grouping": null }),
            400,
            "malformed_request",
        )
        .await;
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, read from top to bottom.
async fn refs_and_their_errors() {
    let fixture = Fixture::empty().await;
    let france = fixture.create("Country", " France ", None).await;
    let paris = fixture.create("City", "Paris", Some(&france)).await;
    let marais = fixture.create("Place", "Le Marais", Some(&paris)).await;
    let shinjuku = fixture.create("Place", "Shinjuku", None).await;
    fixture.create("City", "Paris", None).await;

    let new = |ref_type: &str, name: &str, parent: Option<&str>| json!({ "refType": ref_type, "name": name, "parent": parent });
    for (body, status, code) in [
        (new("City", "PARIS", Some(&france)), 409, "ref_exists"),
        (new("Country", "france", None), 409, "ref_exists"),
        (new("City", "  ", None), 422, "invalid_name"),
        (new("City", &"x".repeat(201), None), 422, "invalid_name"),
        (new("Nope", "Paris", None), 404, "not_found"),
        (new("City", "Lyon", Some(UNKNOWN)), 404, "not_found"),
    ] {
        fixture
            .refused(Method::POST, "/refs", body, status, code)
            .await;
    }

    // Only those without an ancestor of the type are first.
    let places = fixture.get("/refs?type=Place").await;
    let listed: Vec<String> = places["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(path)
        .collect();
    assert_eq!(
        listed,
        [
            "Country/France/City/Paris/Place/Le Marais",
            "Place/Shinjuku"
        ]
    );
    assert_eq!(fixture.find("Country", "France").await["childCount"], 1);
    let children = fixture.get(&format!("/refs/{france}/children")).await;
    assert_eq!(children["refs"][0]["identifier"], paris.as_str());
    for route in ["", "/children", "/backlinks", "/counts"] {
        fixture
            .refused(
                Method::GET,
                &format!("/refs/{UNKNOWN}{route}"),
                Value::Null,
                404,
                "not_found",
            )
            .await;
    }
    fixture
        .refused(
            Method::GET,
            "/refs?type=Nope",
            Value::Null,
            404,
            "not_found",
        )
        .await;
    fixture
        .refused(Method::GET, "/refs", Value::Null, 400, "malformed_request")
        .await;

    let item = format!("/refs/{france}");
    let body = fixture.unchanged(&france).await;
    for (field, value, status, code) in [
        ("parent", json!(marais), 422, "ref_cycle"),
        ("parent", json!(france), 422, "ref_cycle"),
        ("name", json!(""), 422, "invalid_name"),
        ("aliases", json!([" "]), 422, "invalid_name"),
        ("revision", json!(99), 409, "revision_conflict"),
        ("cover", json!(UNKNOWN), 404, "not_found"),
        (
            "description",
            json!("a".repeat(20_001)),
            422,
            "text_too_long",
        ),
    ] {
        let mut changed = body.clone();
        changed[field] = value;
        fixture
            .refused(Method::PUT, &item, changed, status, code)
            .await;
    }
    let mut taken = fixture.unchanged(&shinjuku).await;
    taken["name"] = json!("le marais");
    taken["parent"] = json!(paris);
    fixture
        .refused(
            Method::PUT,
            &format!("/refs/{shinjuku}"),
            taken,
            409,
            "ref_exists",
        )
        .await;

    let changed = fixture
        .change(
            &france,
            json!({ "aliases": ["Frankreich", "france", "Frankreich"] }),
        )
        .await;
    assert_eq!(changed["aliases"], json!(["Frankreich"]));
    assert!(changed["revision"].as_i64().unwrap() > body["revision"].as_i64().unwrap());
    // The same edit again is now outdated.
    fixture
        .refused(Method::PUT, &item, body, 409, "revision_conflict")
        .await;
    fixture
        .refused(
            Method::POST,
            "/refs",
            new("Country", "frankreich", None),
            409,
            "ref_exists",
        )
        .await;
    for (into, status, code) in [
        (france.as_str(), 422, "ref_cycle"),
        (marais.as_str(), 422, "ref_cycle"),
        (UNKNOWN, 404, "not_found"),
    ] {
        fixture
            .refused(
                Method::POST,
                &format!("/refs/{france}/merge"),
                json!({ "into": into }),
                status,
                code,
            )
            .await;
    }
}

#[tokio::test]
async fn captions_are_read_and_written_in_full() {
    let fixture = Fixture::three().await;
    let france = fixture.create("Country", "France", None).await;
    fixture.create("City", "Paris", Some(&france)).await;
    let usa = fixture.create("Country", "USA", None).await;
    fixture.create("City", "Paris", Some(&usa)).await;
    fixture.create("City", "Lyon", Some(&france)).await;

    let text = "é [[ville/lyon|la ville]] #[[Pays/france]], *ok* 𝄞 [[City/Paris]] \
                [[Planet/Mars]] [[City]] #Personne/Bob #sunset";
    let saved = fixture.caption(0, text).await;
    let raw = "é [[Country/France/City/Lyon|la ville]] #Country/France, *ok* 𝄞 [[City/Paris]] \
               [[Planet/Mars]] [[City]] #Person/Bob #sunset";
    assert_eq!(saved["caption"]["raw"], raw);
    assert_eq!(saved["captionRevision"], 1);
    let issues = saved["caption"]["issues"].as_array().unwrap();
    let codes: Vec<&str> = issues
        .iter()
        .map(|one| one["code"].as_str().unwrap())
        .collect();
    assert_eq!(
        codes,
        ["ambiguous_ref", "unknown_ref_type", "malformed_ref"]
    );
    assert_eq!(issues[0]["candidates"].as_array().unwrap().len(), 2);
    let start = raw
        .split("[[City/Paris]]")
        .next()
        .unwrap()
        .encode_utf16()
        .count();
    assert_eq!(issues[0]["start"], start);
    assert_eq!(issues[0]["end"], start + 14);
    let tags: Vec<String> = saved["caption"]["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(path)
        .collect();
    assert_eq!(tags, ["Country/France", "Person/Bob"]);
    let content = &saved["caption"]["content"][0]["children"];
    assert_eq!(content[0], json!({ "kind": "text", "text": "é " }));
    assert_eq!(content[1]["kind"], "refLink");
    assert_eq!(content[1]["label"], "la ville");
    assert_eq!(content[1]["refNode"]["name"], "Lyon");
    assert_eq!(content[3]["kind"], "emphasis");
    assert_eq!(
        fixture.carried(0).await,
        [
            "Country/France/City/Lyon:caption",
            "Country/France:caption",
            "Person/Bob:caption"
        ]
    );

    // Saving what is there changes nothing; an outdated revision is refused.
    assert_eq!(fixture.caption(0, raw).await["captionRevision"], 1);
    let item = format!("/media/{}/caption", fixture.photos[0]);
    for (body, status, code) in [
        (
            json!({ "text": "x", "revision": 0 }),
            409,
            "revision_conflict",
        ),
        (
            json!({ "text": "a".repeat(20_001), "revision": 1 }),
            422,
            "text_too_long",
        ),
        (
            json!({ "text": "a\u{0}b", "revision": 1 }),
            400,
            "malformed_request",
        ),
        (json!({ "text": "x" }), 400, "malformed_request"),
    ] {
        fixture
            .refused(Method::PUT, &item, body, status, code)
            .await;
    }
    fixture
        .refused(
            Method::PUT,
            &format!("/media/{UNKNOWN}/caption"),
            json!({ "text": "x", "revision": 0 }),
            404,
            "not_found",
        )
        .await;
    // A long text of characters that JSON escapes is still accepted.
    fixture.caption(1, &"\n\"é".repeat(6000)).await;
    fixture.caption(0, "").await;
    assert_eq!(fixture.carried(0).await, [] as [String; 0]);
}

#[tokio::test]
async fn previews_change_nothing() {
    let fixture = Fixture::empty().await;
    let preview = fixture
        .post(
            "/text-previews",
            &json!({ "text": "See [[Country/Japan/City/Kyoto]] #Person/Ann [[Nope/x]]" }),
        )
        .await;
    assert_eq!(
        preview["newRefs"],
        json!([
            { "refType": "Country", "name": "Japan", "ancestors": [] },
            { "refType": "City", "name": "Kyoto",
              "ancestors": [{ "refType": "Country", "name": "Japan" }] },
            { "refType": "Person", "name": "Ann", "ancestors": [] },
        ])
    );
    assert_eq!(preview["text"]["tags"], json!([]));
    assert_eq!(preview["text"]["issues"][0]["code"], "unknown_ref_type");
    assert_eq!(
        preview["text"]["content"][0]["children"],
        json!([{ "kind": "text", "text": "See Kyoto [[Nope/x]]" }])
    );
    assert_eq!(fixture.get("/refs?type=Country").await["refs"], json!([]));
    fixture
        .refused(
            Method::POST,
            "/text-previews",
            json!({ "text": "a".repeat(20_001) }),
            422,
            "text_too_long",
        )
        .await;
}

#[tokio::test]
async fn renaming_and_moving_rewrite_every_text() {
    let fixture = Fixture::three().await;
    let france = fixture.create("Country", "France", None).await;
    let paris = fixture.create("City", "Paris", Some(&france)).await;
    let album = fixture.create("Album", "Trip", None).await;
    fixture
        .change(
            &album,
            json!({ "description": "In [[City/Paris|town]]  #City/Paris" }),
        )
        .await;
    fixture
        .caption(0, "A [[City/Paris]] `[[City/Paris]]`\t#City/Paris.")
        .await;
    let revision = fixture.media(&fixture.photos[0]).await["captionRevision"].clone();
    // An operation that keeps an older text which mentions the ref.
    let operation = fixture
        .apply(
            &[0],
            json!({ "kind": "caption", "mode": "replace", "text": "new [[City/Paris]]" }),
        )
        .await;

    fixture
        .change(&paris, json!({ "name": "Paris la Ville" }))
        .await;
    assert_eq!(
        fixture.raw(0).await,
        "new [[Country/France/City/Paris la Ville]]"
    );
    assert!(
        fixture.media(&fixture.photos[0]).await["captionRevision"].as_i64() > revision.as_i64()
    );
    assert_eq!(
        fixture.detail(&album).await["description"]["raw"],
        "In [[Country/France/City/Paris la Ville|town]]  #[[Country/France/City/Paris la Ville]]"
    );
    assert_eq!(
        fixture.get(&format!("/refs/{paris}/backlinks")).await["refs"][0]["identifier"],
        album.as_str()
    );
    // What is put back follows the new name too.
    assert_eq!(
        fixture.undo(&operation).await,
        json!({ "changedCount": 1, "skippedCount": 0 })
    );
    assert_eq!(
        fixture.raw(0).await,
        "A [[Country/France/City/Paris la Ville]] `[[City/Paris]]`\t\
         #[[Country/France/City/Paris la Ville]]."
    );

    // Moving the parent and retyping rewrite descendants.
    let europe = fixture.create("Region", "Europe", None).await;
    fixture.change(&france, json!({ "parent": europe })).await;
    assert!(
        fixture
            .raw(0)
            .await
            .starts_with("A [[Region/Europe/Country/France/City/Paris la Ville]]")
    );
    fixture
        .change(&paris, json!({ "refType": "Place", "name": "P/1" }))
        .await;
    assert!(
        fixture
            .raw(0)
            .await
            .starts_with("A [[Region/Europe/Country/France/Place/P\\/1]]")
    );
    assert_eq!(
        fixture.carried(0).await,
        ["Region/Europe/Country/France/Place/P/1:caption"]
    );
    assert_eq!(fixture.total(&format!("refs={europe}")).await, 1);
    assert_eq!(fixture.find("Region", "Europe").await["mediaCount"], 1);

    // A description typed while the ref moves is read against the tree as it was.
    let changed = fixture
        .change(
            &europe,
            json!({ "name": "Europa", "description": "me [[Region/Europe]] [[Person/New]]" }),
        )
        .await;
    assert_eq!(
        changed["description"]["raw"],
        "me [[Region/Europa]] [[Person/New]]"
    );
}

#[tokio::test]
async fn merging_moves_everything_and_keeps_each_origin() {
    let keyword: &[&str] = &["-XMP-dc:Subject=Japon"];
    let mut fixture = Fixture::new(&[
        ("a.jpg", Some(7), keyword),
        ("b.jpg", Some(6), &[]),
        ("c.jpg", None, &[]),
    ])
    .await;
    let keyword_ref = fixture.find("Keyword", "Japon").await["identifier"]
        .as_str()
        .unwrap()
        .to_owned();
    let japan = fixture.create("Country", "Japan", None).await;
    let tokyo = fixture.create("City", "Tokyo", Some(&keyword_ref)).await;
    let other_tokyo = fixture.create("City", "tokyo", Some(&japan)).await;
    fixture.create("Place", "Ueno", Some(&tokyo)).await;
    fixture.change(&keyword_ref, json!({ "description": "from keywords [[Keyword/Japon/City/Tokyo]]", "aliases": ["Nippon"]})).await;
    fixture
        .change(
            &japan,
            json!({ "description": "the country", "cover": fixture.photos[1] }),
        )
        .await;
    let manual = fixture
        .apply(&[0, 1], json!({ "kind": "attach", "refs": [keyword_ref] }))
        .await;
    fixture
        .caption(
            1,
            "#Keyword/Japon [[Keyword/Japon/City/Tokyo/Place/Ueno|u]]",
        )
        .await;

    let merged = fixture
        .post(
            &format!("/refs/{keyword_ref}/merge"),
            &json!({ "into": japan }),
        )
        .await;
    assert_eq!(merged["identifier"], japan.as_str());
    assert_eq!(merged["aliases"], json!(["Japon", "Nippon"]));
    assert_eq!(
        merged["description"]["raw"],
        "the country\n\nfrom keywords [[Country/Japan/City/tokyo]]"
    );
    assert_eq!(merged["childCount"], 1);
    assert_eq!(merged["mediaCount"], 2);
    assert_eq!(fixture.carried(0).await, ["Country/Japan:manual+metadata"]);
    assert_eq!(
        fixture.carried(1).await,
        [
            "Country/Japan/City/tokyo/Place/Ueno:caption",
            "Country/Japan:manual+caption"
        ]
    );
    assert_eq!(
        fixture.raw(1).await,
        "#Country/Japan [[Country/Japan/City/tokyo/Place/Ueno|u]]"
    );
    fixture
        .refused(
            Method::GET,
            &format!("/refs/{keyword_ref}"),
            Value::Null,
            404,
            "not_found",
        )
        .await;
    fixture
        .refused(
            Method::GET,
            &format!("/refs/{tokyo}"),
            Value::Null,
            404,
            "not_found",
        )
        .await;
    assert_eq!(fixture.detail(&other_tokyo).await["childCount"], 1);
    assert_eq!(fixture.total(&format!("refs={japan}&direct=true")).await, 2);

    // Later imports follow the merge.
    fixture.write("d.jpg", 250, Some(5), keyword);
    fixture.rescan().await;
    fixture.photos = fixture
        .identifiers(&["a.jpg", "b.jpg", "c.jpg", "d.jpg"])
        .await;
    assert_eq!(fixture.carried(3).await, ["Country/Japan:metadata"]);
    assert_eq!(fixture.get("/refs?type=Keyword").await["refs"], json!([]));
    assert_eq!(fixture.find("Country", "Japan").await["mediaCount"], 3);

    // The earlier attachment can still be undone, without touching other origins.
    assert_eq!(
        fixture.undo(&manual).await,
        json!({ "changedCount": 2, "skippedCount": 0 })
    );
    assert_eq!(fixture.carried(0).await, ["Country/Japan:metadata"]);
}

#[tokio::test]
async fn undoing_after_a_merge_never_removes_what_the_target_already_had() {
    let fixture = Fixture::three().await;
    let kept = fixture.create("Person", "Ann", None).await;
    let source = fixture.create("Person", "Anne", None).await;
    fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [kept] }))
        .await;
    let added = fixture
        .apply(&[0, 1], json!({ "kind": "attach", "refs": [source] }))
        .await;
    fixture
        .post(&format!("/refs/{source}/merge"), &json!({ "into": kept }))
        .await;
    assert_eq!(
        fixture.undo(&added).await,
        json!({ "changedCount": 1, "skippedCount": 1 })
    );
    assert_eq!(fixture.carried(0).await, ["Person/Ann:manual"]);
    assert_eq!(fixture.carried(1).await, [] as [String; 0]);
}

#[tokio::test]
async fn deleting_a_ref_keeps_the_words_and_the_photos() {
    let tags: &[&str] = &["-IPTC:Keywords=Old", "-Model=X100"];
    let mut fixture = Fixture::new(&[("a.jpg", Some(7), tags), ("b.jpg", Some(6), &[])]).await;
    let old = fixture.find("Keyword", "Old").await["identifier"]
        .as_str()
        .unwrap()
        .to_owned();
    let parent = fixture.create("Country", "Spain", None).await;
    let middle = fixture.create("Region", "North", Some(&parent)).await;
    let child = fixture.create("City", "Bilbao", Some(&middle)).await;
    let homonym = fixture.create("City", "Bilbao", Some(&parent)).await;
    let album = fixture.create("Album", "Notes", None).await;
    fixture
        .change(
            &album,
            json!({ "description": "[[Region/North]] is [[Region/North/City/Bilbao|there]]" }),
        )
        .await;
    fixture
        .apply(&[1], json!({ "kind": "attach", "refs": [child, middle] }))
        .await;
    let text =
        "Go [[Country/Spain/Region/North]] [[Region/North|up\\]]] #Region/North now #Keyword/Old";
    fixture.caption(1, text).await;

    fixture
        .success(Method::DELETE, &format!("/refs/{middle}"), None)
        .await;
    assert_eq!(fixture.raw(1).await, "Go North up\\]  now #Keyword/Old");
    assert_eq!(
        fixture.detail(&album).await["description"]["raw"],
        "North is [[Country/Spain/City/Bilbao|there]]"
    );
    assert_eq!(
        fixture.carried(1).await,
        ["Country/Spain/City/Bilbao:manual", "Keyword/Old:caption"]
    );
    fixture
        .refused(
            Method::GET,
            &format!("/refs/{child}"),
            Value::Null,
            404,
            "not_found",
        )
        .await;
    assert_eq!(fixture.detail(&homonym).await["mediaCount"], 1);
    assert_eq!(fixture.find("Country", "Spain").await["mediaCount"], 1);
    assert_eq!(fixture.total("").await, 2);

    // A deleted ref is not made again by a later import.
    fixture
        .success(Method::DELETE, &format!("/refs/{old}"), None)
        .await;
    assert_eq!(fixture.raw(1).await, "Go North up\\]  now ");
    fixture.write("c.jpg", 250, Some(5), tags);
    fixture.rescan().await;
    fixture.photos = fixture.identifiers(&["a.jpg", "b.jpg", "c.jpg"]).await;
    assert_eq!(fixture.carried(2).await, ["Camera/X100:metadata"]);
    assert_eq!(fixture.get("/refs?type=Keyword").await["refs"], json!([]));
    fixture
        .refused(
            Method::DELETE,
            &format!("/refs/{old}"),
            Value::Null,
            404,
            "not_found",
        )
        .await;
}

#[tokio::test]
async fn a_changed_file_refreshes_only_what_its_metadata_gave() {
    let fixture = Fixture::new(&[(
        "a.jpg",
        Some(7),
        &[
            "-IPTC:Keywords=one",
            "-IPTC:Keywords=2026",
            "-XMP-dc:Subject=one",
            "-Make=SONY",
            "-Model=ILCE-7M4",
            "-LensModel=FE 24-70mm F2.8/GM",
        ],
    )])
    .await;
    assert_eq!(
        fixture.carried(0).await,
        [
            "Camera/Sony ILCE-7M4:metadata",
            "Keyword/2026:metadata",
            "Keyword/one:metadata",
            "Lens/FE 24-70mm F2.8/GM:metadata"
        ]
    );
    let extra = fixture.create("Person", "Me", None).await;
    fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [extra] }))
        .await;
    fixture.caption(0, "#Keyword/one").await;
    tag(
        &fixture.root.path().join("a.jpg"),
        &["-IPTC:Keywords=two", "-XMP-dc:Subject="],
    );
    fixture.rescan().await;
    assert_eq!(
        fixture.carried(0).await,
        [
            "Camera/Sony ILCE-7M4:metadata",
            "Keyword/one:caption",
            "Keyword/two:metadata",
            "Lens/FE 24-70mm F2.8/GM:metadata",
            "Person/Me:manual"
        ]
    );
    assert_eq!(fixture.raw(0).await, "#Keyword/one");

    // Removing the files removes the attachments, not the refs.
    fixture
        .success(
            Method::DELETE,
            &format!("/source-directories/{}", fixture.source),
            None,
        )
        .await;
    assert_eq!(fixture.find("Person", "Me").await["mediaCount"], 0);
}

#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn operations_on_a_selection_can_be_undone() {
    let tags: &[&str] = &["-Model=X100"];
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), tags),
        ("b.jpg", Some(6), &[]),
        ("c.jpg", None, &[]),
    ])
    .await;
    let ann = fixture.create("Person", "Ann", None).await;
    let camera = fixture.find("Camera", "X100").await["identifier"].clone();
    fixture.caption(1, "with [[Person/Ann]]").await;

    let attached = fixture
        .apply(&[0, 1, 2], json!({ "kind": "attach", "refs": [ann] }))
        .await;
    assert_eq!(attached["changedCount"], 3);
    assert_eq!(attached["stillCarriedCount"], 0);
    let again = fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [ann] }))
        .await;
    assert_eq!(
        again,
        json!({
            "identifier": null, "changedCount": 0, "stillCarriedCount": 0, "sharedThrough": [],
        })
    );

    let detached = fixture
        .apply(&[0, 1], json!({ "kind": "detach", "refs": [ann, camera] }))
        .await;
    assert_eq!(detached["changedCount"], 2);
    assert_eq!(detached["stillCarriedCount"], 1);
    assert_eq!(fixture.carried(0).await, [] as [String; 0]);
    assert_eq!(fixture.carried(1).await, ["Person/Ann:caption"]);
    // One item is attached again meanwhile: it is left as it is.
    fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [ann] }))
        .await;
    assert_eq!(
        fixture.undo(&detached).await,
        json!({ "changedCount": 1, "skippedCount": 1 })
    );
    assert_eq!(fixture.carried(0).await, ["Person/Ann:manual"]);
    assert_eq!(fixture.carried(1).await, ["Person/Ann:manual+caption"]);
    // The first attachment: the first item was detached and attached anew since.
    fixture.application.advance(SignedDuration::from_secs(5));
    let undone = fixture.undo(&attached).await;
    assert_eq!(
        undone["changedCount"].as_u64().unwrap() + undone["skippedCount"].as_u64().unwrap(),
        3
    );
    let identifier = attached["identifier"].as_str().unwrap();
    fixture
        .refused(
            Method::POST,
            &format!("/media-operations/{identifier}/undo"),
            json!({}),
            409,
            "operation_already_undone",
        )
        .await;
    fixture
        .refused(
            Method::POST,
            &format!("/media-operations/{UNKNOWN}/undo"),
            json!({}),
            404,
            "not_found",
        )
        .await;

    // Captions: the three modes.
    let mode = |mode: &str, text: &str| json!({ "kind": "caption", "mode": mode, "text": text });
    let filled = fixture
        .apply(&[0, 1, 2], mode("fillEmpty", "filled #Event/Party"))
        .await;
    assert_eq!(filled["changedCount"], 2);
    let appended = fixture.apply(&[0, 1], mode("append", "more")).await;
    assert_eq!(appended["changedCount"], 2);
    assert_eq!(fixture.raw(0).await, "filled #Event/Party\n\nmore");
    assert_eq!(fixture.raw(1).await, "with [[Person/Ann]]\n\nmore");
    assert_eq!(
        fixture.apply(&[0], mode("append", " ")).await["identifier"],
        Value::Null
    );
    let cleared = fixture.apply(&[0, 1, 2], mode("replace", "")).await;
    assert_eq!(cleared["changedCount"], 3);
    assert!(
        fixture
            .carried(2)
            .await
            .iter()
            .all(|one| !one.starts_with("Event"))
    );
    fixture.caption(2, "typed since").await;
    assert_eq!(
        fixture.undo(&cleared).await,
        json!({ "changedCount": 2, "skippedCount": 1 })
    );
    assert_eq!(fixture.raw(0).await, "filled #Event/Party\n\nmore");
    assert!(
        fixture
            .carried(0)
            .await
            .contains(&"Event/Party:caption".to_owned())
    );
    assert_eq!(fixture.raw(2).await, "typed since");

    // Operations older than 30 days are forgotten at start.
    fixture
        .application
        .advance(SignedDuration::from_hours(31 * 24));
    fixture.application.library.start().await.unwrap();
    fixture.application.library.shutdown().await;
    let cookie = fixture.application.sign_in().await;
    let identifier = appended["identifier"].as_str().unwrap();
    fixture
        .application
        .send(
            Call::new(
                Method::POST,
                &format!("{ADMIN}/media-operations/{identifier}/undo"),
            )
            .cookie(&cookie),
        )
        .await
        .assert_problem(404, "not_found");
}

#[tokio::test]
async fn capture_dates_are_shifted_set_and_given_back() {
    let fixture = Fixture::three().await;
    let date =
        async |photo: usize| fixture.media(&fixture.photos[photo]).await["capturedAtLocal"].clone();

    let shifted = fixture
        .apply(&[0, 1, 2], json!({ "kind": "shiftDate", "minutes": -600 }))
        .await;
    // The one without a date is left as it is.
    assert_eq!(shifted["changedCount"], 2);
    assert_eq!(date(0).await, "2026-07-13T23:30:00");
    assert_eq!(date(1).await, "2026-06-13T23:30:00");
    assert_eq!(date(2).await, Value::Null);
    assert_eq!(fixture.total("date=2026-07-13").await, 1);

    let set = json!({ "kind": "setDate", "date": "1987-07-14T09:30:05" });
    let dated = fixture.apply(&[0, 2], set.clone()).await;
    assert_eq!(dated["changedCount"], 2);
    assert_eq!(date(2).await, "1987-07-14T09:30:05");
    assert_eq!(fixture.total("date=undated").await, 0);
    assert_eq!(fixture.apply(&[0, 2], set).await["identifier"], Value::Null);
    let selection = json!({ "selection": { "kind": "list", "identifiers": fixture.photos } });
    assert_eq!(
        fixture.post("/selection-summaries", &selection).await["dateRange"],
        json!({ "first": "1987-07-14T09:30:05", "last": "2026-06-13T23:30:00" })
    );

    // The first photo was changed since: it is left alone.
    assert_eq!(
        fixture.undo(&shifted).await,
        json!({ "changedCount": 1, "skippedCount": 1 })
    );
    assert_eq!(date(1).await, "2026-06-14T09:30:00");
    fixture.undo(&dated).await;
    assert_eq!(date(0).await, "2026-07-13T23:30:00");
    assert_eq!(date(2).await, Value::Null);
    assert_eq!(fixture.total("date=undated").await, 1);

    for action in [
        json!({ "kind": "setDate", "date": "2026-02-30T09:30:00" }),
        json!({ "kind": "shiftDate", "minutes": 100_000_000 }),
    ] {
        let body = json!({
            "selection": { "kind": "list", "identifiers": fixture.photos }, "action": action,
        });
        fixture
            .refused(
                Method::POST,
                "/media-operations",
                body,
                400,
                "malformed_request",
            )
            .await;
    }
}

#[tokio::test]
async fn a_date_set_by_hand_survives_a_change_of_the_file() {
    let fixture = Fixture::three().await;
    let set = json!({ "kind": "setDate", "date": "1987-07-14T09:30:00" });
    fixture.apply(&[0, 1], set).await;
    let sources = fixture.get("/source-directories").await.to_string();
    assert!(sources.contains("\"annotatedItemCount\":2"), "{sources}");
    // One gets a content never seen, the other the content of an item known already.
    fixture.write("a.jpg", 200, Some(3), &[]);
    fixture.overwrite("b.jpg", "c.jpg");
    fixture.rescan().await;

    for photo in [0, 2] {
        let detail = fixture.media(&fixture.photos[photo]).await;
        assert_eq!(detail["capturedAtLocal"], "1987-07-14T09:30:00", "{photo}");
    }
}

#[tokio::test]
async fn operations_are_refused_as_a_whole() {
    let fixture = Fixture::three().await;
    let ann = fixture.create("Person", "Ann", None).await;
    fixture.caption(1, &"a".repeat(19_999)).await;
    let body =
        |selection: Value, action: Value| json!({ "selection": selection, "action": action });
    let all = fixture.list(&[0, 1, 2]);
    let attach = |refs: Value| json!({ "kind": "attach", "refs": refs });
    let filter = |refs: Value, date: Value| json!({ "kind": "filter", "date": date, "refs": refs, "direct": false, "excluded": [] });
    for (body, status, code) in [
        (
            body(all.clone(), attach(json!([ann, UNKNOWN]))),
            404,
            "not_found",
        ),
        (
            body(all.clone(), attach(json!([]))),
            400,
            "malformed_request",
        ),
        (
            body(filter(json!([UNKNOWN]), Value::Null), attach(json!([ann]))),
            404,
            "not_found",
        ),
        (
            body(filter(json!([]), json!("junk")), attach(json!([ann]))),
            400,
            "malformed_request",
        ),
        (
            body(
                json!({ "kind": "list", "identifiers": ["x"] }),
                attach(json!([ann])),
            ),
            400,
            "malformed_request",
        ),
        (
            body(
                all.clone(),
                json!({ "kind": "caption", "mode": "append", "text": "[[Person/Zed]]" }),
            ),
            422,
            "text_too_long",
        ),
    ] {
        fixture
            .refused(Method::POST, "/media-operations", body, status, code)
            .await;
    }
    // Nothing of the refused append was kept, not even the ref it would have created.
    assert_eq!(fixture.raw(0).await, "");
    assert_eq!(
        fixture.get("/refs?type=Person").await["refs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // A list of 100,000 identifiers passes; unknown ones are ignored.
    let many: Vec<String> = std::iter::repeat_n(UNKNOWN.to_owned(), 99_999)
        .chain([fixture.photos[0].clone()])
        .collect();
    let result = fixture
        .post(
            "/media-operations",
            &body(
                json!({ "kind": "list", "identifiers": many }),
                attach(json!([ann])),
            ),
        )
        .await;
    assert_eq!(result["changedCount"], 1);
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, read from top to bottom.
async fn filters_summaries_and_counts() {
    let fixture = Fixture::three().await;
    let japan = fixture.create("Country", "Japan", None).await;
    let tokyo = fixture.create("City", "Tokyo", Some(&japan)).await;
    let ann = fixture.create("Person", "Ann", None).await;
    fixture
        .apply(&[0, 2], json!({ "kind": "attach", "refs": [tokyo] }))
        .await;
    fixture
        .apply(&[1], json!({ "kind": "attach", "refs": [japan] }))
        .await;
    fixture
        .apply(&[0, 1], json!({ "kind": "attach", "refs": [ann] }))
        .await;
    fixture.caption(0, "[[City/Tokyo]]").await;

    assert_eq!(fixture.total(&format!("refs={japan}")).await, 3);
    assert_eq!(fixture.total(&format!("refs={japan}&direct=true")).await, 1);
    assert_eq!(fixture.total(&format!("refs={japan},{ann}")).await, 2);
    assert_eq!(
        fixture
            .total(&format!("refs={ann},{japan}&direct=true"))
            .await,
        1
    );
    assert_eq!(fixture.total(&format!("refs={japan}&date=2026")).await, 2);
    assert_eq!(
        fixture.total(&format!("refs={japan}&date=2026-07")).await,
        1
    );
    assert_eq!(
        fixture.total(&format!("refs={japan}&date=undated")).await,
        1
    );
    let timeline = fixture.get(&format!("/timeline?refs={japan}")).await;
    assert_eq!(
        timeline["months"],
        json!([
            { "month": "2026-07", "count": 1, "days": null },
            { "month": "2026-06", "count": 1, "days": null },
            { "month": "undated", "count": 1, "days": null },
        ])
    );
    let oldest_first = fixture
        .get(&format!("/timeline?refs={japan}&order=ascending&days=true"))
        .await;
    assert_eq!(
        oldest_first["months"],
        json!([
            { "month": "2026-06", "count": 1, "days": [{ "day": "2026-06-14", "count": 1 }] },
            { "month": "2026-07", "count": 1, "days": [{ "day": "2026-07-14", "count": 1 }] },
            { "month": "undated", "count": 1, "days": null },
        ])
    );
    let first = fixture
        .get(&format!("/timeline/2026-07?refs={japan}&order=ascending"))
        .await;
    assert_eq!(first["items"][0]["identifier"], fixture.photos[0].as_str());
    let month = fixture
        .get(&format!("/timeline/2026-07?refs={japan},{ann}"))
        .await;
    assert_eq!(month["items"][0]["identifier"], fixture.photos[0].as_str());
    let undated = fixture
        .get(&format!("/timeline/undated?refs={japan}"))
        .await;
    assert_eq!(
        undated["items"][0]["identifier"],
        fixture.photos[2].as_str()
    );
    let outside = fixture
        .get(&format!("/timeline/2026-07?refs={japan}&date=2025"))
        .await;
    assert_eq!(outside["items"], json!([]));
    for (query, status, code) in [
        (format!("refs={UNKNOWN}"), 404, "not_found"),
        (
            [ann.as_str(); 11].join(",").replacen("", "refs=", 1),
            400,
            "malformed_request",
        ),
        ("direct=maybe".to_owned(), 400, "malformed_request"),
    ] {
        for route in ["/timeline?", "/timeline/2026-07?"] {
            fixture
                .refused(
                    Method::GET,
                    &format!("{route}{query}"),
                    Value::Null,
                    status,
                    code,
                )
                .await;
        }
    }

    assert_eq!(
        fixture.get(&format!("/refs/{japan}/counts")).await,
        json!({ "here": 3, "library": 3 })
    );
    assert_eq!(
        fixture
            .get(&format!("/refs/{japan}/counts?refs={ann}"))
            .await,
        json!({ "here": 2, "library": 3 })
    );
    assert_eq!(
        fixture
            .get(&format!("/refs/{tokyo}/counts?date=2026-07-14"))
            .await,
        json!({ "here": 1, "library": 2 })
    );
    assert_eq!(
        fixture
            .get(&format!("/refs/{ann}/counts?date=undated"))
            .await,
        json!({ "here": 0, "library": 2 })
    );

    let summary = |selection: Value| json!({ "selection": selection });
    let everything = json!({
        "kind": "filter", "date": null, "refs": [], "direct": false, "excluded": [],
    });
    let all = fixture
        .post("/selection-summaries", &summary(everything))
        .await;
    assert_eq!(all["itemCount"], 3);
    assert_eq!(all["captionedCount"], 1);
    assert_eq!(all["commonCaption"], Value::Null);
    assert_eq!(all["refCount"], 3);
    let counts: Vec<(String, u64, u64)> = all["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                path(&one["refNode"]),
                one["itemCount"].as_u64().unwrap(),
                one["detachableCount"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        counts,
        [
            ("Country/Japan/City/Tokyo".to_owned(), 2, 2),
            ("Person/Ann".to_owned(), 2, 2),
            ("Country/Japan".to_owned(), 1, 1),
        ]
    );
    let sought = fixture
        .post(
            "/selection-summaries",
            &json!({
                "selection": {
                    "kind": "filter", "date": null, "refs": [], "direct": false, "excluded": [],
                },
                "search": "tok",
            }),
        )
        .await;
    assert_eq!(sought["refCount"], 1);
    assert_eq!(
        path(&sought["refs"][0]["refNode"]),
        "Country/Japan/City/Tokyo"
    );
    let filtered = fixture
        .post(
            "/selection-summaries",
            &summary(json!({
                "kind": "filter", "date": "2026", "refs": [japan], "direct": false,
                "excluded": [fixture.photos[1]],
            })),
        )
        .await;
    assert_eq!(filtered["itemCount"], 1);
    assert_eq!(
        filtered["commonCaption"]["raw"],
        "[[Country/Japan/City/Tokyo]]"
    );
    assert_eq!(
        filtered["commonCaption"]["content"][0]["children"][0]["kind"],
        "refLink"
    );
    fixture
        .refused(
            Method::POST,
            "/selection-summaries",
            json!({}),
            400,
            "malformed_request",
        )
        .await;
}

#[tokio::test]
async fn a_view_expects_the_types_nearly_all_its_items_have() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &[]),
        ("b.jpg", Some(7), &[]),
        ("c.jpg", Some(7), &[]),
        ("d.jpg", Some(7), &[]),
        ("e.jpg", Some(7), &[]),
    ])
    .await;
    let japan = fixture.create("Country", "Japan", None).await;
    let tokyo = fixture.create("City", "Tokyo", Some(&japan)).await;
    let ann = fixture.create("Person", "Ann", None).await;
    fixture
        .apply(&[0, 1, 2, 3], json!({ "kind": "attach", "refs": [tokyo] }))
        .await;
    fixture
        .apply(&[0, 1, 2], json!({ "kind": "attach", "refs": [ann] }))
        .await;

    // Four of five have a city, and so a country; three of five have a person.
    let timeline = fixture.get("/timeline").await;
    assert_eq!(
        timeline["refTypeCoverage"],
        json!([
            { "refType": "City", "percentage": 80 },
            { "refType": "Country", "percentage": 80 },
            { "refType": "Person", "percentage": 60 },
        ])
    );
    let month = fixture.get("/timeline/2026-07").await;
    let first = month["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["identifier"] == fixture.photos[0].as_str())
        .unwrap();
    assert_eq!(first["inheritedRefTypes"], json!(["Country"]));

    // Too few items to say what they usually have.
    let narrowed = fixture.get(&format!("/timeline?refs={ann}")).await;
    assert_eq!(narrowed["refTypeCoverage"], json!([]));
}

#[tokio::test]
async fn suggestions_find_names_aliases_parents_and_types() {
    let fixture = Fixture::three().await;
    let japan = fixture.create("Country", "Japan", None).await;
    fixture
        .change(&japan, json!({ "aliases": ["Nippon"] }))
        .await;
    fixture.create("City", "Kyoto", Some(&japan)).await;
    fixture.create("Person", "Éloïse Japhet", None).await;
    fixture.create("Animal", "Japy", None).await;
    let inside = fixture.create("Event", "Carajas", None).await;
    fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [inside] }))
        .await;

    assert_eq!(
        fixture.suggested("jap").await,
        [
            "Country/Japan",
            "Animal/Japy",
            "Person/Éloïse Japhet",
            "Country/Japan/City/Kyoto"
        ]
    );
    assert_eq!(fixture.suggested("japan").await[0], "Country/Japan");
    assert_eq!(fixture.suggested("eloise").await, ["Person/Éloïse Japhet"]);
    let alias = fixture.get("/ref-suggestions?text=nipp").await;
    assert_eq!(alias["refs"][0]["matchedAlias"], "Nippon");
    assert_eq!(
        fixture.suggested("Ville/ky").await,
        ["Country/Japan/City/Kyoto"]
    );
    assert_eq!(fixture.suggested("pays/nip").await, ["Country/Japan"]);
    assert_eq!(fixture.suggested("zzz").await, Vec::<String>::new());
    // The most recently used first, when nothing is typed.
    fixture.application.advance(SignedDuration::from_secs(60));
    fixture
        .apply(&[1], json!({ "kind": "attach", "refs": [japan] }))
        .await;
    assert_eq!(fixture.suggested("").await[0], "Country/Japan");
    let limited = fixture.get("/ref-suggestions?text=a&limit=2").await;
    assert_eq!(limited["refs"].as_array().unwrap().len(), 2);
    fixture
        .refused(
            Method::GET,
            "/ref-suggestions?limit=x",
            Value::Null,
            400,
            "malformed_request",
        )
        .await;
}

impl Fixture {
    /// Writes over a file what another one holds.
    fn overwrite(&self, name: &str, with: &str) {
        let path = self.root.path().join(name);
        std::fs::write(&path, std::fs::read(self.root.path().join(with)).unwrap()).unwrap();
        age(&path, 3600);
    }

    async fn add_source(&self, directory: &str) -> String {
        let path = self.root.path().join(directory).canonicalize().unwrap();
        let reply = self
            .post(
                "/source-directories",
                &json!({ "path": path.to_str().unwrap() }),
            )
            .await;
        self.settle().await;
        reply["identifier"].as_str().unwrap().to_owned()
    }

    /// The `annotatedItemCount` of a source directory.
    async fn annotated(&self, source: &str) -> u64 {
        let list = self.get("/source-directories").await;
        list["sourceDirectories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["identifier"] == source)
            .unwrap()["annotatedItemCount"]
            .as_u64()
            .unwrap()
    }
}

#[tokio::test]
async fn annotations_follow_a_file_that_takes_the_content_of_another_item() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &[]),
        ("b.jpg", Some(6), &[]),
        ("c.jpg", Some(5), &[]),
        ("d.jpg", Some(4), &[]),
        ("e.jpg", Some(3), &[]),
        ("f.jpg", Some(2), &[]),
    ])
    .await;
    let me = fixture.create("Person", "Me", None).await;
    let tagged = fixture
        .apply(&[0], json!({ "kind": "attach", "refs": [me] }))
        .await;
    fixture.caption(0, "From [[Person/Ann]]").await;
    fixture.caption(1, "With [[Person/Bob]]").await;
    let covered = fixture
        .change(&me, json!({ "cover": fixture.photos[0] }))
        .await;
    assert_eq!(covered["cover"]["identifier"], fixture.photos[0]);
    // Onto an item without a caption, then onto one with the same caption.
    fixture.caption(2, "Alone #Person/Cid").await;
    fixture.caption(4, "Same").await;
    fixture.caption(5, "Same").await;

    fixture.overwrite("a.jpg", "b.jpg");
    fixture.overwrite("c.jpg", "d.jpg");
    fixture.overwrite("e.jpg", "f.jpg");
    fixture.rescan().await;

    assert_eq!(
        fixture.raw(1).await,
        "With [[Person/Bob]]\n\nFrom [[Person/Ann]]"
    );
    assert_eq!(
        fixture.carried(1).await,
        [
            "Person/Ann:caption",
            "Person/Bob:caption",
            "Person/Me:manual"
        ]
    );
    assert_eq!(fixture.raw(3).await, "Alone #Person/Cid");
    assert_eq!(fixture.carried(3).await, ["Person/Cid:caption"]);
    assert_eq!(fixture.raw(5).await, "Same");
    assert_eq!(
        fixture.detail(&me).await["cover"]["identifier"],
        fixture.photos[1]
    );
    for photo in [0, 2, 4] {
        fixture
            .call(
                Method::GET,
                &format!("/media/{}", fixture.photos[photo]),
                None,
            )
            .await
            .assert_problem(404, "not_found");
    }
    assert_eq!(fixture.find("Person", "Me").await["mediaCount"], 1);
    assert_eq!(fixture.find("Person", "Ann").await["mediaCount"], 1);
    assert_eq!(fixture.undo(&tagged).await["changedCount"], 0);
    assert_eq!(fixture.carried(1).await.len(), 3);
}

#[tokio::test]
async fn an_item_with_another_file_keeps_its_annotations() {
    let fixture = Fixture::new(&[("a.jpg", Some(7), &[]), ("b.jpg", Some(6), &[])]).await;
    fixture.caption(0, "Kept #Person/Ann").await;
    std::fs::copy(
        fixture.root.path().join("a.jpg"),
        fixture.root.path().join("copy.jpg"),
    )
    .unwrap();
    fixture.rescan().await;

    fixture.overwrite("a.jpg", "b.jpg");
    fixture.rescan().await;

    assert_eq!(fixture.raw(0).await, "Kept #Person/Ann");
    assert_eq!(fixture.raw(1).await, "");
    assert_eq!(fixture.carried(1).await, [] as [&str; 0]);
}

#[tokio::test]
async fn a_missing_file_keeps_the_annotations_when_the_other_one_changes() {
    let fixture = Fixture::new(&[("a.jpg", Some(7), &[]), ("b.jpg", Some(6), &[])]).await;
    fixture.caption(0, "Kept #Person/Ann").await;
    let copy = fixture.root.path().join("copy.jpg");
    std::fs::copy(fixture.root.path().join("a.jpg"), &copy).unwrap();
    fixture.rescan().await;
    let elsewhere = TempDir::new().unwrap();
    let away = elsewhere.path().join("copy.jpg");

    // The copy goes away in the same scan that finds the other file changed.
    std::fs::copy(&copy, &away).unwrap();
    std::fs::remove_file(&copy).unwrap();
    fixture.overwrite("a.jpg", "b.jpg");
    fixture.rescan().await;

    let kept = fixture.media(&fixture.photos[0]).await;
    assert_eq!(kept["caption"]["raw"], "Kept #Person/Ann");
    assert_eq!(kept["files"][0]["status"], "missing");
    assert_eq!(fixture.raw(1).await, "");

    std::fs::copy(&away, &copy).unwrap();
    fixture.rescan().await;
    let back = fixture.media(&fixture.photos[0]).await;
    assert_eq!(back["caption"]["raw"], "Kept #Person/Ann");
    assert_eq!(back["files"][0]["status"], "present");
}

#[tokio::test]
async fn source_directories_count_the_annotations_that_removing_them_would_lose() {
    let fixture = Fixture::empty().await;
    for (name, shade, tags) in [
        ("one/manual.jpg", 10, &[][..]),
        ("one/caption.jpg", 30, &[][..]),
        ("one/metadata.jpg", 50, &["-Model=X100"][..]),
        ("one/shared.jpg", 70, &[][..]),
    ] {
        std::fs::create_dir_all(fixture.root.path().join("one")).unwrap();
        fixture.write(name, shade, Some(7), tags);
    }
    std::fs::create_dir_all(fixture.root.path().join("two")).unwrap();
    std::fs::copy(
        fixture.root.path().join("one/shared.jpg"),
        fixture.root.path().join("two/shared.jpg"),
    )
    .unwrap();
    let one = fixture.add_source("one").await;
    let two = fixture.add_source("two").await;
    let mut fixture = fixture;
    fixture.photos = fixture
        .identifiers(&["manual.jpg", "caption.jpg", "metadata.jpg", "shared.jpg"])
        .await;
    // The shared item may be listed under its other file first.
    if fixture.photos[3].is_empty() {
        fixture.photos = fixture
            .identifiers(&[
                "manual.jpg",
                "caption.jpg",
                "metadata.jpg",
                "two/shared.jpg",
            ])
            .await;
    }
    assert_eq!(fixture.annotated(&one).await, 0);

    let me = fixture.create("Person", "Me", None).await;
    let attached = fixture
        .apply(&[0, 3], json!({ "kind": "attach", "refs": [me] }))
        .await;
    fixture.caption(1, "Words").await;
    fixture.caption(0, "More").await;
    assert_eq!(fixture.annotated(&one).await, 2);
    assert_eq!(fixture.annotated(&two).await, 0);

    fixture.caption(0, "").await;
    assert_eq!(fixture.annotated(&one).await, 2);
    fixture.undo(&attached).await;
    assert_eq!(fixture.annotated(&one).await, 1);
    fixture.caption(3, "Both").await;

    // A missing file is still lost with its directory.
    std::fs::remove_file(fixture.root.path().join("one/caption.jpg")).unwrap();
    fixture.source.clone_from(&one);
    fixture.rescan().await;
    assert_eq!(fixture.annotated(&one).await, 1);

    fixture
        .success(Method::DELETE, &format!("/source-directories/{one}"), None)
        .await;
    assert_eq!(fixture.annotated(&two).await, 1);
}

/// The other way a file reaches a content that has an item: two readings of it finishing at
/// once, so that neither found it known beforehand.
#[tokio::test]
async fn recording_a_content_that_got_known_in_the_meantime_moves_the_annotations() {
    let directory = TempDir::new().unwrap();
    let database = Database::open(directory.path()).await.unwrap();
    let source = SourceDirectoryIdentifier::random();
    let now = jiff::Timestamp::now();
    database
        .insert_source_directory(source, b"/photos", now)
        .await
        .unwrap();
    let scan = |names: &[&str], modified_ns| ScanChanges {
        changed: names
            .iter()
            .map(|name| FoundFile {
                relative_path: name.as_bytes().to_vec(),
                path_key: name.as_bytes().to_vec(),
                size: 1,
                modified_ns,
            })
            .collect(),
        ..ScanChanges::default()
    };
    let item = NewItem {
        kind: MediaKind::Photo,
        format: "jpeg",
        width: 4,
        height: 3,
        duration_seconds: None,
        captured: CaptureDate::default(),
        high_dynamic_range: false,
        motion: None,
        exposure: Exposure::default(),
        placeholder: None,
        rendering_version: 1,
        metadata: "{}".to_owned(),
        keywords: Vec::new(),
        rating: None,
    };
    database
        .apply_scan_changes(source, &scan(&["a", "b"], 1))
        .await
        .unwrap();
    while let Some(job) = database.claim_job(now).await.unwrap() {
        let hash = blake3::hash(&job.relative_path);
        database
            .record_content(&job, hash.as_bytes(), &item, now)
            .await
            .unwrap();
    }
    let annotations = Annotations::new(database.clone(), system_clock());
    let items = database.list_undated().await.unwrap();
    for (entry, text) in items.iter().zip(["First", "Second"]) {
        annotations
            .update_caption(entry.identifier, text, 0)
            .await
            .unwrap();
    }

    database
        .apply_scan_changes(source, &scan(&["a"], 2))
        .await
        .unwrap();
    let job = database.claim_job(now).await.unwrap().unwrap();
    database
        .record_content(&job, blake3::hash(b"b").as_bytes(), &item, now)
        .await
        .unwrap();
    database.collect_orphans().await.unwrap();

    let remaining = database.list_undated().await.unwrap();
    assert_eq!(remaining.len(), 1);
    let kept = annotations
        .media_annotations(remaining[0].identifier)
        .await
        .unwrap();
    assert!(["First\n\nSecond", "Second\n\nFirst"].contains(&kept.caption.raw.as_str()));
}

impl Fixture {
    /// The stars of a photo and whether it counts for the filter from `least` stars.
    async fn stars(&self, photo: usize) -> u64 {
        self.media(&self.photos[photo]).await["rating"]
            .as_u64()
            .unwrap()
    }

    async fn all_stars(&self) -> Vec<u64> {
        let mut found = Vec::new();
        for photo in 0..self.photos.len() {
            found.push(self.stars(photo).await);
        }
        found
    }

    async fn rate(&self, photos: &[usize], rating: u8) -> Value {
        self.apply(photos, json!({ "kind": "setRating", "rating": rating }))
            .await
    }

    async fn common_rating(&self, photos: &[usize]) -> Value {
        let body = json!({ "selection": self.list(photos) });
        self.post("/selection-summaries", &body).await["rating"].clone()
    }

    async fn annotated_count(&self) -> u64 {
        self.get("/source-directories").await["sourceDirectories"][0]["annotatedItemCount"]
            .as_u64()
            .unwrap()
    }
}

#[tokio::test]
async fn stars_are_read_from_the_files() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &["-XMP-xmp:Rating=3"]),
        ("b.jpg", Some(7), &["-IFD0:Rating=4"]),
        ("c.jpg", Some(7), &["-XMP-xmp:Rating=-1"]),
        ("d.jpg", Some(7), &["-XMP-xmp:Rating=0"]),
        ("e.jpg", Some(7), &[]),
    ])
    .await;
    assert_eq!(fixture.all_stars().await, [3, 4, 0, 0, 0]);
    let month = fixture.get("/timeline/2026-07").await;
    for item in month["items"].as_array().unwrap() {
        let identifier = item["identifier"].as_str().unwrap();
        assert_eq!(item["rating"], fixture.media(identifier).await["rating"]);
    }
    // What the files say is not an annotation.
    assert_eq!(fixture.annotated_count().await, 0);
}

#[tokio::test]
async fn stars_follow_the_file_until_they_are_set_by_hand() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &["-XMP-xmp:Rating=2"]),
        ("b.jpg", Some(7), &["-XMP-xmp:Rating=2"]),
        ("c.jpg", Some(7), &["-XMP-xmp:Rating=2"]),
    ])
    .await;
    fixture.write("a.jpg", 100, Some(7), &["-XMP-xmp:Rating=5"]);
    fixture.write("b.jpg", 120, Some(7), &[]);
    fixture.rescan().await;
    assert_eq!(fixture.all_stars().await, [5, 0, 2]);

    // The value the file gave, chosen by hand, and no star, chosen by hand.
    let kept = fixture.rate(&[2], 2).await;
    assert_eq!(kept["changedCount"], 1);
    assert_eq!(fixture.rate(&[0], 0).await["changedCount"], 1);
    assert_eq!(fixture.rate(&[1], 0).await["changedCount"], 1);
    assert_eq!(fixture.annotated_count().await, 3);
    for (name, shade) in [("a.jpg", 140), ("b.jpg", 160), ("c.jpg", 180)] {
        fixture.write(name, shade, Some(7), &["-XMP-xmp:Rating=4"]);
    }
    fixture.rescan().await;
    assert_eq!(fixture.all_stars().await, [0, 0, 2]);

    // Given back to the file, as the file is now.
    assert_eq!(
        fixture.undo(&kept).await,
        json!({ "changedCount": 1, "skippedCount": 0 })
    );
    assert_eq!(fixture.stars(2).await, 4);
    assert_eq!(fixture.annotated_count().await, 2);
    fixture.write("c.jpg", 200, Some(7), &["-XMP-xmp:Rating=1"]);
    fixture.rescan().await;
    assert_eq!(fixture.stars(2).await, 1);
}

#[tokio::test]
async fn stars_are_set_on_a_selection_and_given_back() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &["-XMP-xmp:Rating=3"]),
        ("b.jpg", Some(6), &[]),
        ("c.jpg", None, &[]),
    ])
    .await;
    assert_eq!(fixture.common_rating(&[0, 1]).await, Value::Null);
    assert_eq!(fixture.common_rating(&[1, 2]).await, 0);
    assert_eq!(fixture.common_rating(&[]).await, Value::Null);

    let first = fixture.rate(&[0, 1, 2], 4).await;
    assert_eq!(first["changedCount"], 3);
    assert_eq!(fixture.all_stars().await, [4, 4, 4]);
    assert_eq!(fixture.common_rating(&[0, 1, 2]).await, 4);
    let again = fixture.rate(&[0, 1, 2], 4).await;
    assert_eq!(again["changedCount"], 0);
    assert_eq!(again["identifier"], Value::Null);

    // One was changed since: it is left alone.
    let second = fixture.rate(&[1], 1).await;
    assert_eq!(
        fixture.undo(&first).await,
        json!({ "changedCount": 2, "skippedCount": 1 })
    );
    assert_eq!(fixture.all_stars().await, [3, 1, 0]);
    assert_eq!(fixture.annotated_count().await, 1);
    // Back to the previous choice by hand, then to none.
    let third = fixture.rate(&[1], 5).await;
    fixture.undo(&third).await;
    assert_eq!(fixture.stars(1).await, 1);
    assert_eq!(fixture.annotated_count().await, 1);
    fixture.undo(&second).await;
    // The first operation gave the four stars the second one replaced.
    assert_eq!(fixture.stars(1).await, 4);

    for rating in [json!(6), json!(-1)] {
        let body = json!({
            "selection": fixture.list(&[0]),
            "action": { "kind": "setRating", "rating": rating },
        });
        fixture
            .refused(
                Method::POST,
                "/media-operations",
                body,
                400,
                "malformed_request",
            )
            .await;
    }
}

#[tokio::test]
async fn items_are_filtered_by_their_stars() {
    let fixture = Fixture::new(&[
        ("a.jpg", Some(7), &["-XMP-xmp:Rating=5"]),
        ("b.jpg", Some(6), &["-XMP-xmp:Rating=2"]),
        ("c.jpg", None, &["-XMP-xmp:Rating=3"]),
        ("d.jpg", Some(7), &[]),
    ])
    .await;
    for (query, total) in [
        ("rating=1", 3),
        ("rating=3", 2),
        ("rating=5", 1),
        ("rating=2&date=2026", 2),
        ("rating=2&date=2026-07", 1),
        ("rating=2&date=undated", 1),
        ("rating=2&missing=true", 0),
    ] {
        assert_eq!(fixture.total(query).await, total, "{query}");
    }
    let month = fixture.get("/timeline/2026-07?rating=1").await;
    assert_eq!(month["items"].as_array().unwrap().len(), 1);
    assert_eq!(month["items"][0]["identifier"], fixture.photos[0]);

    let me = fixture.create("Person", "Me", None).await;
    fixture
        .apply(&[0, 3], json!({ "kind": "attach", "refs": [me] }))
        .await;
    assert_eq!(fixture.total(&format!("refs={me}&rating=1")).await, 1);
    let folder = &fixture.source;
    assert_eq!(fixture.total(&format!("folder={folder}&rating=3")).await, 2);
    let counts = fixture.get(&format!("/refs/{me}/counts?rating=1")).await;
    assert_eq!(counts["here"], 1, "{counts}");

    let selection = json!({
        "kind": "filter", "date": null, "folder": null, "refs": [], "direct": false,
        "rating": 3, "excluded": [],
    });
    let summary = fixture
        .post("/selection-summaries", &json!({ "selection": selection }))
        .await;
    assert_eq!(summary["itemCount"], 2);
    assert_eq!(summary["rating"], Value::Null);
    let rated = fixture
        .post(
            "/media-operations",
            &json!({
                "selection": selection, "action": { "kind": "setRating", "rating": 1 },
            }),
        )
        .await;
    assert_eq!(rated["changedCount"], 2);
    assert_eq!(fixture.all_stars().await, [1, 2, 1, 0]);

    for query in ["rating=0", "rating=6", "rating=-1", "rating=many"] {
        fixture
            .refused(
                Method::GET,
                &format!("/timeline?{query}"),
                Value::Null,
                400,
                "malformed_request",
            )
            .await;
    }
    let mut none = selection;
    none["rating"] = json!(0);
    fixture
        .refused(
            Method::POST,
            "/selection-summaries",
            json!({ "selection": none }),
            400,
            "malformed_request",
        )
        .await;
}

#[tokio::test]
async fn stars_set_by_hand_follow_an_item_that_merges_into_another() {
    let fixture = Fixture::new(&[
        // Set by hand onto stars of a file.
        ("a.jpg", Some(7), &[]),
        ("b.jpg", Some(7), &["-XMP-xmp:Rating=5"]),
        // Both by hand: the highest wins, from either side.
        ("c.jpg", Some(7), &[]),
        ("d.jpg", Some(7), &[]),
        ("e.jpg", Some(7), &[]),
        ("f.jpg", Some(7), &[]),
        // Stars of a file give way to nothing.
        ("g.jpg", Some(7), &["-XMP-xmp:Rating=4"]),
        ("h.jpg", Some(7), &[]),
    ])
    .await;
    let first = fixture.rate(&[0], 2).await;
    fixture.rate(&[2], 4).await;
    fixture.rate(&[3], 1).await;
    fixture.rate(&[4], 1).await;
    fixture.rate(&[5], 3).await;
    for (from, onto) in [
        ("a.jpg", "b.jpg"),
        ("c.jpg", "d.jpg"),
        ("e.jpg", "f.jpg"),
        ("g.jpg", "h.jpg"),
    ] {
        fixture.overwrite(from, onto);
    }
    fixture.rescan().await;

    for (photo, stars) in [(1, 2), (3, 4), (5, 3), (7, 0)] {
        assert_eq!(fixture.stars(photo).await, stars, "{photo}");
    }
    assert_eq!(fixture.undo(&first).await["changedCount"], 0);
    assert_eq!(fixture.stars(1).await, 2);
}
