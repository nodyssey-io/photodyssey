//! Sharing, as admins manage it.

mod common;

use axum::http::{Method, StatusCode, header};
use common::Call;
use common::media::video;
use common::sharing::{Library, Options, UNKNOWN, parse_address, photo};
use jiff::SignedDuration;
use serde_json::{Value, json};

async fn library() -> Library {
    Library::new(
        "photos",
        &[
            photo("a.jpg", &["-XMP-dc:Subject=sea"]),
            photo("b.jpg", &[]),
            photo("c.jpg", &[]),
            photo("d.jpg", &[]),
        ],
    )
    .await
}

fn change(name: &str, options: &Options, expires_at: Option<&str>) -> Value {
    json!({ "name": name, "options": options.json(), "expiresAt": expires_at })
}

#[tokio::test]
async fn every_route_wants_an_admin() {
    let library = library().await;
    let trip = library.create("Album", "Trip", None).await;
    let options = Options::DEFAULT.json();
    for (method, path, body) in [
        (Method::GET, "/share-links".to_owned(), None),
        (
            Method::POST,
            "/share-links".to_owned(),
            Some(json!({ "refNode": trip, "name": "", "options": options, "expiresAt": null })),
        ),
        (
            Method::PUT,
            format!("/share-links/{UNKNOWN}"),
            Some(change("", &Options::DEFAULT, None)),
        ),
        (Method::DELETE, format!("/share-links/{UNKNOWN}"), None),
        (
            Method::POST,
            format!("/share-links/{UNKNOWN}/address"),
            None,
        ),
        (
            Method::POST,
            format!("/share-links/{UNKNOWN}/preview"),
            None,
        ),
        (
            Method::POST,
            "/share-previews".to_owned(),
            Some(json!({ "refNode": trip, "options": options })),
        ),
        (
            Method::POST,
            "/media-sharing".to_owned(),
            Some(json!({ "selection": library.list(&["a.jpg"]), "neverShared": true })),
        ),
    ] {
        let mut call = Call::new(method, &format!("/api/admin{path}"));
        if let Some(body) = &body {
            call = call.json(body);
        }
        let reply = library.application.send(call).await;
        reply.assert_problem(401, "authentication_required");
    }
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // The life of a link.
async fn links_are_created_changed_and_revoked() {
    let library = library().await;
    let trip = library.create("Album", "Trip", None).await;
    let other = library.create("Album", "Other", None).await;

    let new = |ref_node: &str, name: &str, expires_at: Value| {
        json!({
            "refNode": ref_node, "name": name, "options": Options::DEFAULT.json(),
            "expiresAt": expires_at,
        })
    };
    let reply = library
        .call(
            Method::POST,
            "/share-links",
            Some(&new(&trip, "  Family  ", Value::Null)),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    let created = reply.json();
    let (link, secret) = parse_address(&created);
    assert!(secret.len() >= 40);
    assert_eq!(
        created["address"],
        format!("{}/share/{link}#{secret}", common::ORIGIN)
    );
    let entry = &created["shareLink"];
    assert_eq!(entry["name"], "Family");
    assert_eq!(entry["refNode"]["identifier"], trip.as_str());
    assert_eq!(entry["options"], Options::DEFAULT.json());
    assert_eq!(entry["expired"], false);
    assert_eq!(entry["lastOpenedAt"], Value::Null);

    for (body, status, code) in [
        (new(UNKNOWN, "", Value::Null), 404, "not_found"),
        (
            new(&trip, "", json!("2026-12-23T10:00:00Z")),
            422,
            "invalid_expiry",
        ),
        (new(&trip, "", json!("tomorrow")), 400, "malformed_request"),
    ] {
        let reply = library
            .call(Method::POST, "/share-links", Some(&body))
            .await;
        reply.assert_problem(status, code);
    }

    // A preview is not an opening, and gives the cookie a guest would have.
    let reply = library
        .call(Method::POST, &format!("/share-links/{link}/preview"), None)
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    assert!(
        reply
            .header(header::SET_COOKIE)
            .unwrap()
            .starts_with(&format!("__Secure-photodyssey_share_{link}="))
    );
    let preview = common::sharing::Guest {
        link: link.clone(),
        secret: String::new(),
        cookie: reply.cookie(),
    };
    library.seen(&preview, "").await;
    let links = library.get("/share-links").await;
    assert_eq!(links["shareLinks"][0]["lastOpenedAt"], Value::Null);
    library.open(&link, &secret).await;
    let links = library.get("/share-links").await;
    assert_eq!(
        links["shareLinks"][0]["lastOpenedAt"],
        "2026-12-23T10:00:00Z"
    );

    // Newest first, and those of one ref.
    library.application.advance(SignedDuration::from_hours(1));
    let second = library
        .post(
            "/share-links",
            &new(&other, "Second", json!("2026-12-23T12:00:00Z")),
        )
        .await;
    let (second, _) = parse_address(&second);
    let listed = |value: &Value| -> Vec<String> {
        value["shareLinks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["identifier"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        listed(&library.get("/share-links").await),
        [second.clone(), link.clone()]
    );
    assert_eq!(
        listed(&library.get(&format!("/share-links?ref={trip}")).await),
        std::slice::from_ref(&link)
    );
    let shared: Vec<(String, bool)> = library.get("/refs?type=Album").await["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap().to_owned(),
                one["shared"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shared,
        [("Other".to_owned(), true), ("Trip".to_owned(), true)]
    );

    // Expired: listed, no longer a mark on its ref, and renamed without a new expiry.
    library.application.advance(SignedDuration::from_hours(2));
    let links = library.get("/share-links").await;
    assert_eq!(links["shareLinks"][0]["expired"], true);
    assert_eq!(
        library.get(&format!("/refs/{other}")).await["shared"],
        false
    );
    let renamed = library
        .success(
            Method::PUT,
            &format!("/share-links/{second}"),
            Some(&change(
                "Renamed",
                &Options::NOTHING,
                Some("2026-12-23T12:00:00Z"),
            )),
        )
        .await;
    assert_eq!(renamed["name"], "Renamed");
    assert_eq!(renamed["options"], Options::NOTHING.json());
    let reply = library
        .call(
            Method::PUT,
            &format!("/share-links/{second}"),
            Some(&change("", &Options::NOTHING, Some("2026-12-23T09:00:00Z"))),
        )
        .await;
    reply.assert_problem(422, "invalid_expiry");

    library
        .success(Method::DELETE, &format!("/share-links/{second}"), None)
        .await;
    assert_eq!(listed(&library.get("/share-links").await), [link]);
    for (method, path, body) in [
        (
            Method::PUT,
            format!("/share-links/{second}"),
            Some(change("", &Options::DEFAULT, None)),
        ),
        (Method::DELETE, format!("/share-links/{second}"), None),
        (Method::POST, format!("/share-links/{second}/address"), None),
        (Method::POST, format!("/share-links/{second}/preview"), None),
    ] {
        let reply = library.call(method, &path, body.as_ref()).await;
        reply.assert_problem(404, "not_found");
    }
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One library, asked about in turn.
async fn a_preview_and_the_marks_of_photos_tell_what_is_shared() {
    let library = library().await;
    let trip = library.create("Album", "Trip", None).await;
    let day = library.create("Album", "Day", Some(&trip)).await;
    let alice = library.create("Person", "Alice", None).await;
    let link = library.link(&trip, "", &Options::DEFAULT).await;

    // Attaching to what is under a shared ref says so.
    let result = library.attach(&["a.jpg", "b.jpg"], &[&day]).await;
    assert_eq!(result["sharedThrough"][0]["name"], "Trip");
    let result = library.attach(&["a.jpg", "b.jpg"], &[&day]).await;
    assert_eq!(result["sharedThrough"], json!([]));
    let result = library.attach(&["a.jpg"], &[&alice]).await;
    assert_eq!(result["sharedThrough"], json!([]));
    library.attach(&["c.jpg"], &[&trip]).await;
    library.caption("d.jpg", "At [[Album/Trip]]").await;

    let body = json!({
        "selection": library.list(&["c.jpg"]), "neverShared": true,
    });
    assert_eq!(
        library.post("/media-sharing", &body).await["changedCount"],
        1
    );
    assert_eq!(
        library.post("/media-sharing", &body).await["changedCount"],
        0
    );

    let a = format!("/media/{}", library.id("a.jpg"));
    let detail = library.get(&a).await;
    assert_eq!(detail["neverShared"], false);
    assert_eq!(detail["sharedThrough"][0]["name"], "Trip");
    let detail = library
        .get(&format!("/media/{}", library.id("c.jpg")))
        .await;
    assert_eq!(detail["neverShared"], true);
    assert_eq!(detail["sharedThrough"], json!([]));
    let detail = library
        .get(&format!("/media/{}", library.id("d.jpg")))
        .await;
    assert_eq!(detail["sharedThrough"], json!([]));

    let preview = library
        .post(
            "/share-previews",
            &json!({ "refNode": trip, "options": Options::DEFAULT.json() }),
        )
        .await;
    assert_eq!(preview["itemCount"], 2);
    assert_eq!(preview["neverSharedCount"], 1);
    assert_eq!(preview["mentionedOnlyCount"], 1);
    let refs: Vec<(&str, u64)> = preview["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["refNode"]["name"].as_str().unwrap(),
                one["itemCount"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(refs, [("Day", 2), ("Trip", 2), ("Alice", 1), ("sea", 1)]);
    let reply = library
        .call(
            Method::POST,
            "/share-previews",
            Some(&json!({ "refNode": UNKNOWN, "options": Options::DEFAULT.json() })),
        )
        .await;
    reply.assert_problem(404, "not_found");

    let summary = library
        .post(
            "/selection-summaries",
            &json!({ "selection": library.list(&["a.jpg", "c.jpg"]) }),
        )
        .await;
    assert_eq!(summary["neverSharedCount"], 1);

    // Which refs have a text to publish, whether the option is on or off.
    library
        .change(&alice, json!({ "description": "Since school" }))
        .await;
    // A text that says nothing once what guests may not see is left out, and one that
    // goes with the captions.
    let hidden = library.create("Person", "Bob", None).await;
    library
        .change(&hidden, json!({ "description": "Never carried" }))
        .await;
    library
        .change(&day, json!({ "description": "Inside the share" }))
        .await;
    for options in [
        Options::DEFAULT,
        Options {
            ref_texts: true,
            ..Options::DEFAULT
        },
    ] {
        let preview = library
            .post(
                "/share-previews",
                &json!({ "refNode": trip, "options": options.json() }),
            )
            .await;
        assert_eq!(preview["refTextCount"], 1);
        let marked: Vec<&str> = preview["refs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["hasText"].as_bool().unwrap())
            .map(|one| one["refNode"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(marked, ["Alice"]);
    }

    // The preview shows what the guest then gets.
    let guest = library.guest(link).await;
    assert_eq!(library.seen(&guest, "").await["itemCount"], 2);
}

/// Removing a source directory says how many photos would lose something: a mark is such.
/// More refs than a preview lists: those with a text are all counted.
#[tokio::test]
async fn a_preview_counts_the_texts_of_the_refs_it_does_not_list() {
    let library = library().await;
    let trip = library.create("Album", "Trip", None).await;
    library.attach(&["a.jpg"], &[&trip]).await;
    let mut people = Vec::new();
    for index in 0..205 {
        let person = library
            .create("Person", &format!("Person {index:03}"), None)
            .await;
        people.push(person);
    }
    let people: Vec<&str> = people.iter().map(String::as_str).collect();
    for some in people.chunks(50) {
        library.attach(&["a.jpg"], some).await;
    }
    for person in &people {
        library
            .change(person, json!({ "description": "Said" }))
            .await;
    }
    let preview = library
        .post(
            "/share-previews",
            &json!({ "refNode": trip, "options": Options::DEFAULT.json() }),
        )
        .await;
    assert_eq!(preview["refs"].as_array().unwrap().len(), 200);
    assert_eq!(preview["refTextCount"], 205);
}

#[tokio::test]
async fn a_never_shared_mark_counts_as_an_annotation() {
    let library = library().await;
    let annotated = async || {
        library.get("/source-directories").await["sourceDirectories"][0]["annotatedItemCount"]
            .clone()
    };
    let mark = async |never_shared: bool| {
        library.never_share(&["b.jpg"], never_shared).await;
    };
    assert_eq!(annotated().await, 0);
    mark(true).await;
    assert_eq!(annotated().await, 1);
    library.caption("b.jpg", "words").await;
    library.caption("b.jpg", "").await;
    assert_eq!(annotated().await, 1);
    mark(false).await;
    assert_eq!(annotated().await, 0);
}

#[tokio::test]
async fn videos_are_counted_apart_among_shared_items() {
    let mut library = library().await;
    video(&library.path("e.mp4"), "64x48", "1", &[]);
    library.rescan().await;
    let trip = library.create("Album", "Trip", None).await;
    library.attach(&["a.jpg", "e.mp4"], &[&trip]).await;
    let preview = async || {
        library
            .post(
                "/share-previews",
                &json!({ "refNode": trip, "options": Options::DEFAULT.json() }),
            )
            .await
    };
    let guest = library.share(&trip, &Options::DEFAULT).await;
    for counts in [preview().await, library.seen(&guest, "").await] {
        assert_eq!(counts["itemCount"], 2);
        assert_eq!(counts["videoCount"], 1);
    }
    library.never_share(&["e.mp4"], true).await;
    for counts in [preview().await, library.seen(&guest, "").await] {
        assert_eq!(counts["itemCount"], 1);
        assert_eq!(counts["videoCount"], 0);
    }
}
