//! The library routes of the HTTP contract.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::media::{age, image, run, tag, video};
use common::{Call, ORIGIN, TestApplication};
use http_body_util::BodyExt as _;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt as _;

const ADMIN: &str = "/api/admin";

struct Fixture {
    application: TestApplication,
    root: TempDir,
    cookie: String,
}

impl Fixture {
    async fn new() -> Self {
        let root = TempDir::new().unwrap();
        let application = TestApplication::with_source_roots(vec![root.path().to_path_buf()]).await;
        let cookie = application.sign_in().await;
        Self {
            application,
            root,
            cookie,
        }
    }

    fn path(&self, name: &str) -> String {
        let root = self.root.path().canonicalize().unwrap();
        root.join(name).to_str().unwrap().to_owned()
    }

    async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> common::Reply {
        let mut call = Call::new(method, &format!("{ADMIN}{path}")).cookie(&self.cookie);
        if let Some(body) = body {
            call = call.json(body);
        }
        self.application.send(call).await
    }

    async fn get(&self, path: &str) -> common::Reply {
        self.call(Method::GET, path, None).await
    }

    async fn ok(&self, path: &str) -> Value {
        let reply = self.get(path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {}", reply.text);
        assert_eq!(reply.header(header::CACHE_CONTROL), Some("no-store"));
        reply.json()
    }

    async fn settle(&self) {
        let indexer = self.application.library.indexer();
        indexer.scans_finished().await;
        while indexer.process_next().await.unwrap() {}
    }

    /// The status, headers and body of a file route.
    async fn file(
        &self,
        path: &str,
        range: Option<&str>,
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut request = Request::builder()
            .uri(format!("{ADMIN}{path}"))
            .header(header::COOKIE, &self.cookie)
            .header(header::ORIGIN, ORIGIN)
            .header(header::ACCEPT_ENCODING, "gzip");
        if let Some(range) = range {
            request = request.header(header::RANGE, range);
        }
        let response = self
            .application
            .router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, body.to_vec())
    }

    /// Three photos over two months and one without a date, indexed.
    async fn with_photos() -> (Self, String) {
        let fixture = Self::new().await;
        for (name, date, shade) in [
            ("photos/a.jpg", Some("2026:07:14 09:30:00"), 10),
            ("photos/b.jpg", Some("2026:07:02 18:00:00"), 60),
            ("photos/c d.jpg", Some("2025:12:31 23:59:59"), 120),
            ("photos/undated.jpg", None, 200),
        ] {
            let path = fixture.root.path().join(name);
            image(&path, 64, 48, shade);
            if let Some(date) = date {
                tag(&path, &[&format!("-DateTimeOriginal={date}")]);
            }
        }
        let body = json!({ "path": fixture.path("photos") });
        let reply = fixture
            .call(Method::POST, "/source-directories", Some(&body))
            .await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
        let identifier = reply.json()["identifier"].as_str().unwrap().to_owned();
        fixture.settle().await;
        (fixture, identifier)
    }
}

#[tokio::test]
async fn directory_entries() {
    let fixture = Fixture::new().await;
    std::fs::create_dir_all(fixture.root.path().join("b/inner")).unwrap();
    std::fs::create_dir(fixture.root.path().join("A")).unwrap();
    std::fs::create_dir(fixture.root.path().join(".hidden")).unwrap();
    let root = fixture.path("");
    let root = root.trim_end_matches('/');

    let roots = fixture.ok("/directory-entries").await;
    assert_eq!(roots["path"], Value::Null);
    assert_eq!(roots["directories"][0]["path"], root);
    let listing = fixture.ok(&format!("/directory-entries?path={root}")).await;
    assert_eq!(listing["parent"], Value::Null);
    assert_eq!(listing["directories"][0]["name"], "A");
    assert_eq!(listing["directories"][1]["name"], "b");
    assert_eq!(listing["directories"].as_array().unwrap().len(), 2);
    let inner = fixture
        .ok(&format!("/directory-entries?path={root}/b"))
        .await;
    assert_eq!(inner["parent"], root);

    fixture
        .get("/directory-entries?path=/etc")
        .await
        .assert_problem(403, "path_not_allowed");
    fixture
        .get(&format!("/directory-entries?path={root}/absent"))
        .await
        .assert_problem(404, "directory_not_found");
}

#[tokio::test]
async fn source_directories() {
    let (fixture, identifier) = Fixture::with_photos().await;
    let list = fixture.ok("/source-directories").await;
    let source = &list["sourceDirectories"][0];
    assert_eq!(source["identifier"], identifier.as_str());
    assert_eq!(source["path"], fixture.path("photos"));
    assert_eq!(source["itemCount"], 4);
    assert_eq!(source["state"], "available");
    assert_eq!(source["scanning"], false);
    assert!(source["lastScannedAt"].is_string());

    for (path, status, code) in [
        ("/etc".to_owned(), 403, "path_not_allowed"),
        (fixture.path("absent"), 404, "directory_not_found"),
        (fixture.path("photos"), 409, "source_directory_overlaps"),
        (fixture.path(""), 409, "source_directory_overlaps"),
    ] {
        let body = json!({ "path": path });
        fixture
            .call(Method::POST, "/source-directories", Some(&body))
            .await
            .assert_problem(status, code);
    }

    let scan = format!("/source-directories/{identifier}/scan");
    for _ in 0..2 {
        let reply = fixture.call(Method::POST, &scan, None).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.text);
    }
    fixture.settle().await;

    let path = format!("/source-directories/{identifier}");
    let reply = fixture.call(Method::DELETE, &path, None).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    fixture
        .call(Method::DELETE, &path, None)
        .await
        .assert_problem(404, "not_found");
    fixture
        .call(Method::POST, &scan, None)
        .await
        .assert_problem(404, "not_found");
    assert_eq!(fixture.ok("/dates").await["totalCount"], 0);
}

#[tokio::test]
async fn indexing_status_and_failures() {
    let fixture = Fixture::new().await;
    let paused = json!({ "paused": true });
    let reply = fixture
        .call(Method::PUT, "/indexing-status", Some(&paused))
        .await;
    assert_eq!(reply.json()["state"], "paused");
    std::fs::create_dir(fixture.root.path().join("photos")).unwrap();
    let broken = fixture.root.path().join("photos/broken.jpg");
    std::fs::write(&broken, "nothing").unwrap();
    age(&broken, 60);
    let body = json!({ "path": fixture.path("photos") });
    fixture
        .call(Method::POST, "/source-directories", Some(&body))
        .await;
    fixture.settle().await;
    assert_eq!(
        fixture.ok("/indexing-status").await,
        json!({ "state": "paused", "pendingCount": 1, "processedCount": 0, "failedCount": 0 })
    );

    let running = json!({ "paused": false });
    let reply = fixture
        .call(Method::PUT, "/indexing-status", Some(&running))
        .await;
    assert_eq!(reply.json()["state"], "processing");
    fixture.settle().await;
    assert_eq!(
        fixture.ok("/indexing-status").await,
        json!({ "state": "idle", "pendingCount": 0, "processedCount": 0, "failedCount": 1 })
    );
    assert_eq!(
        fixture.ok("/indexing-failures").await,
        json!({ "failures": [
            { "path": fixture.path("photos/broken.jpg"), "reason": "unsupported" }
        ] })
    );
    fixture
        .call(Method::PUT, "/indexing-status", Some(&json!({})))
        .await
        .assert_problem(400, "malformed_request");
}

#[tokio::test]
async fn dates_and_timeline() {
    let (fixture, _) = Fixture::with_photos().await;
    assert_eq!(
        fixture.ok("/dates").await,
        json!({ "totalCount": 4, "undatedCount": 1, "years": [
            { "year": 2026, "count": 2, "months": [
                { "month": 7, "count": 2, "days": [
                    { "day": 14, "count": 1 }, { "day": 2, "count": 1 } ] } ] },
            { "year": 2025, "count": 1, "months": [
                { "month": 12, "count": 1, "days": [{ "day": 31, "count": 1 }] } ] },
        ] })
    );
    assert_eq!(
        fixture.ok("/timeline").await,
        json!({ "totalCount": 4, "refTypeCoverage": [], "months": [
            { "month": "2026-07", "count": 2, "days": null },
            { "month": "2025-12", "count": 1, "days": null },
            { "month": "undated", "count": 1, "days": null },
        ] })
    );
    for (filter, total) in [("2026", 2), ("2026-07-02", 1), ("undated", 1), ("2024", 0)] {
        let timeline = fixture.ok(&format!("/timeline?date={filter}")).await;
        assert_eq!(timeline["totalCount"], total, "{filter}");
    }

    let month = fixture.ok("/timeline/2026-07").await;
    assert_eq!(month["month"], "2026-07");
    let item = &month["items"][0];
    assert_eq!(item["capturedAtLocal"], "2026-07-14T09:30:00");
    assert_eq!(month["items"][1]["capturedAtLocal"], "2026-07-02T18:00:00");
    let mut keys: Vec<_> = item
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "capturedAtLocal",
            "durationSeconds",
            "hasMotion",
            "height",
            "highDynamicRange",
            "identifier",
            "imageVersion",
            "inheritedRefTypes",
            "mediaKind",
            "missing",
            "placeholder",
            "rating",
            "refTypes",
            "width",
        ]
    );
    assert_eq!(item["mediaKind"], "photo");
    assert!(
        data_encoding::BASE64
            .decode(item["placeholder"].as_str().unwrap().as_bytes())
            .is_ok()
    );
    let day = fixture.ok("/timeline/2026-07?date=2026-07-02").await;
    assert_eq!(day["items"].as_array().unwrap().len(), 1);
    let other = fixture.ok("/timeline/2026-07?date=2025").await;
    assert_eq!(other["items"], json!([]));
    let undated = fixture.ok("/timeline/undated").await;
    assert_eq!(undated["items"][0]["capturedAtLocal"], Value::Null);

    for path in [
        "/timeline?date=2026-13",
        "/timeline?date=",
        "/timeline/2026",
        "/timeline/2026-07?date=july",
    ] {
        fixture
            .get(path)
            .await
            .assert_problem(400, "malformed_request");
    }
}

#[tokio::test]
async fn the_timeline_in_either_order_and_by_day() {
    let (fixture, _) = Fixture::with_photos().await;
    let day = |day: &str| json!({ "day": day, "count": 1 });
    let july = |days: Value| json!({ "month": "2026-07", "count": 2, "days": days });
    let december = json!({ "month": "2025-12", "count": 1, "days": [day("2025-12-31")] });
    let undated = json!({ "month": "undated", "count": 1, "days": null });
    assert_eq!(
        fixture.ok("/timeline?days=true").await,
        json!({ "totalCount": 4, "refTypeCoverage": [], "months": [
            july(json!([day("2026-07-14"), day("2026-07-02")])), december, undated,
        ] })
    );
    assert_eq!(
        fixture.ok("/timeline?order=ascending&days=true").await,
        json!({ "totalCount": 4, "refTypeCoverage": [], "months": [
            december, july(json!([day("2026-07-02"), day("2026-07-14")])), undated,
        ] })
    );
    assert_eq!(
        fixture.ok("/timeline?order=descending&days=false").await,
        fixture.ok("/timeline").await
    );
    assert_eq!(
        fixture
            .ok("/timeline?date=undated&order=ascending&days=true")
            .await,
        json!({ "totalCount": 1, "refTypeCoverage": [], "months": [undated] })
    );

    let newest_first = fixture.ok("/timeline/2026-07").await;
    assert_eq!(
        fixture.ok("/timeline/2026-07?order=descending").await,
        newest_first
    );
    let oldest_first = fixture.ok("/timeline/2026-07?order=ascending").await;
    let mut reversed = newest_first["items"].as_array().unwrap().clone();
    reversed.reverse();
    assert_eq!(oldest_first["items"], json!(reversed));
    assert_eq!(
        fixture.ok("/timeline/undated?order=ascending").await,
        fixture.ok("/timeline/undated").await
    );

    for path in [
        "/timeline?order=oldest",
        "/timeline?days=yes",
        "/timeline/2026-07?order=",
    ] {
        fixture
            .get(path)
            .await
            .assert_problem(400, "malformed_request");
    }
}

#[tokio::test]
async fn a_media_item_and_its_files() {
    let (fixture, _) = Fixture::with_photos().await;
    let month = fixture.ok("/timeline/2025-12").await;
    let identifier = month["items"][0]["identifier"].as_str().unwrap().to_owned();
    let version = month["items"][0]["imageVersion"]
        .as_str()
        .unwrap()
        .to_owned();
    let detail = fixture.ok(&format!("/media/{identifier}")).await;
    assert_eq!(detail["width"], 64);
    assert_eq!(detail["capturePrecision"], "instant");
    assert_eq!(detail["captureDateUncertain"], false);
    for key in ["camera", "lens", "latitude", "captureOffsetMinutes"] {
        assert_eq!(detail[key], Value::Null, "{key}");
    }
    let original = fixture.path("photos/c d.jpg");
    let bytes = std::fs::read(&original).unwrap();
    assert_eq!(
        detail["files"],
        json!([{ "path": original, "sizeBytes": bytes.len(), "status": "present" }])
    );

    for size in ["thumbnail", "preview", "full"] {
        let path = format!("/media/{identifier}/images/{size}?version={version}");
        let (status, headers, body) = fixture.file(&path, None).await;
        assert_eq!(status, StatusCode::OK, "{size}");
        assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(
            headers[header::CACHE_CONTROL],
            "private, max-age=31536000, immutable"
        );
        assert!(!headers.contains_key(header::CONTENT_ENCODING));
        assert!(body.starts_with(&[0xFF, 0xD8]));
    }

    let path = format!("/media/{identifier}/original");
    let (status, headers, body) = fixture.file(&path, None).await;
    assert_eq!((status, &body), (StatusCode::OK, &bytes));
    assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        headers[header::CONTENT_DISPOSITION],
        "attachment; filename=\"c d.jpg\"; filename*=UTF-8''c%20d.jpg"
    );
    let (status, headers, body) = fixture.file(&path, Some("bytes=2-9")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, &bytes[2..10]);
    assert_eq!(
        headers[header::CONTENT_RANGE],
        format!("bytes 2-9/{}", bytes.len()).as_str()
    );

    std::fs::remove_file(&original).unwrap();
    fixture
        .get(&path)
        .await
        .assert_problem(404, "original_missing");

    let unknown = "00000000-0000-4000-8000-000000000000";
    for path in [
        format!("/media/{unknown}"),
        format!("/media/{unknown}/images/preview"),
        format!("/media/{unknown}/original"),
        "/media/nonsense".to_owned(),
        format!("/media/{identifier}/images/huge"),
    ] {
        fixture.get(&path).await.assert_problem(404, "not_found");
    }
}

#[tokio::test]
async fn an_image_that_is_gone_is_not_available() {
    let (fixture, _) = Fixture::with_photos().await;
    let month = fixture.ok("/timeline/undated").await;
    let identifier = month["items"][0]["identifier"].as_str().unwrap().to_owned();
    let path = format!("/media/{identifier}/images/thumbnail");
    let (status, ..) = fixture.file(&path, None).await;
    assert_eq!(status, StatusCode::OK);
    let store = fixture.application.library.indexer().store().clone();
    let bytes = std::fs::read(fixture.path("photos/undated.jpg")).unwrap();
    store.remove(blake3::hash(&bytes).as_bytes());
    fixture
        .get(&path)
        .await
        .assert_problem(404, "image_not_available");
}

#[tokio::test]
async fn json_is_compressed() {
    let (fixture, _) = Fixture::with_photos().await;
    let (status, headers, _) = fixture.file("/timeline/2026-07", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_ENCODING], "gzip");
}

#[tokio::test]
async fn every_library_route_needs_a_session() {
    let fixture = Fixture::new().await;
    let identifier = "00000000-0000-4000-8000-000000000000";
    let source = format!("/source-directories/{identifier}");
    let media = format!("/media/{identifier}");
    for (method, path) in [
        (Method::GET, "/directory-entries".to_owned()),
        (Method::GET, "/source-directories".to_owned()),
        (Method::POST, "/source-directories".to_owned()),
        (Method::DELETE, source.clone()),
        (Method::POST, format!("{source}/scan")),
        (Method::GET, "/indexing-status".to_owned()),
        (Method::PUT, "/indexing-status".to_owned()),
        (Method::GET, "/indexing-failures".to_owned()),
        (Method::GET, "/dates".to_owned()),
        (Method::GET, "/timeline".to_owned()),
        (Method::GET, "/timeline/undated".to_owned()),
        (Method::GET, media.clone()),
        (Method::GET, format!("{media}/images/preview")),
        (Method::GET, format!("{media}/original")),
    ] {
        fixture
            .application
            .send(Call::new(method, &format!("{ADMIN}{path}")))
            .await
            .assert_problem(401, "authentication_required");
    }
    fixture
        .application
        .send(
            Call::new(Method::POST, "/api/admin/source-directories")
                .cookie(&fixture.cookie)
                .origin(Some("https://elsewhere.example")),
        )
        .await
        .assert_problem(403, "origin_not_allowed");
}

#[tokio::test]
async fn photos_are_browsed_by_folder() {
    let fixture = Fixture::new().await;
    for (name, shade) in [
        ("trip/a.jpg", 40),
        ("trip/day/b.jpg", 120),
        ("trip2/c.jpg", 200),
    ] {
        let path = fixture.root.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image(&path, 64, 48, shade);
        age(&path, 3600);
    }
    let added = fixture
        .call(
            Method::POST,
            "/source-directories",
            Some(&json!({ "path": fixture.path("") })),
        )
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text);
    fixture.settle().await;

    let tree = fixture.ok("/folders").await;
    let source = &tree["folders"][0];
    assert_eq!(source["count"], 3);
    let trip = &source["children"][0];
    assert_eq!(trip["name"], "trip");
    assert_eq!(trip["count"], 2);
    assert_eq!(trip["children"][0]["count"], 1);

    let folder = trip["key"].as_str().unwrap();
    // `trip2` is not inside `trip`.
    let timeline = fixture.ok(&format!("/timeline?folder={folder}")).await;
    assert_eq!(timeline["totalCount"], 2);
    let month = timeline["months"][0]["month"].as_str().unwrap();
    let items = fixture
        .ok(&format!("/timeline/{month}?folder={folder}/day"))
        .await;
    assert_eq!(items["items"].as_array().unwrap().len(), 1);

    // Acting on everything shown acts on the folder only.
    let summary = fixture
        .call(
            Method::POST,
            "/selection-summaries",
            Some(&json!({ "selection": {
                "kind": "filter", "date": null, "folder": folder,
                "refs": [], "direct": false, "excluded": [],
            } })),
        )
        .await;
    assert_eq!(summary.json()["itemCount"], 2, "{}", summary.text);

    let refused = fixture.get(&format!("/timeline?folder={folder}/..")).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn photos_without_their_original_are_marked_and_filtered() {
    let (fixture, source) = Fixture::with_photos().await;
    std::fs::remove_file(fixture.root.path().join("photos/b.jpg")).unwrap();
    let scan = fixture
        .call(
            Method::POST,
            &format!("/source-directories/{source}/scan"),
            None,
        )
        .await;
    assert!(scan.status.is_success(), "{}", scan.text);
    fixture.settle().await;

    let month = fixture.ok("/timeline/2026-07").await;
    let marks: Vec<bool> = month["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["missing"].as_bool().unwrap())
        .collect();
    // Newest first: `a`, then `b`.
    assert_eq!(marks, [false, true]);

    let timeline = fixture.ok("/timeline?missing=true").await;
    assert_eq!(timeline["totalCount"], 1);
    let only = fixture.ok("/timeline/2026-07?missing=true").await;
    assert_eq!(only["items"].as_array().unwrap().len(), 1);
    assert_eq!(only["items"][0]["missing"], true);

    let summary = fixture
        .call(
            Method::POST,
            "/selection-summaries",
            Some(&json!({ "selection": {
                "kind": "filter", "date": null, "folder": null,
                "refs": [], "direct": false, "missing": true, "excluded": [],
            } })),
        )
        .await;
    assert_eq!(summary.json()["itemCount"], 1, "{}", summary.text);
}

#[tokio::test]
async fn a_video_is_converted_when_asked_for_then_served_in_parts() {
    let fixture = Fixture::new().await;
    let photos = fixture.root.path().join("photos");
    std::fs::create_dir(&photos).unwrap();
    video(
        &photos.join("clip.mp4"),
        "320x240",
        "2",
        &[
            "-f",
            "lavfi",
            "-i",
            "sine=duration=2",
            "-vf",
            "setparams=color_primaries=bt2020:color_trc=arib-std-b67:colorspace=bt2020nc",
            "-metadata",
            "creation_time=2026-11-16T11:21:42Z",
            "-metadata",
            "location=+48.1234+012.5678/",
            "-metadata",
            "title=SECRETWORD",
        ],
    );
    let body = json!({ "path": fixture.path("photos") });
    fixture
        .call(Method::POST, "/source-directories", Some(&body))
        .await;
    fixture.settle().await;
    let month = fixture.ok("/timeline/2026-11").await;
    let identifier = month["items"][0]["identifier"].as_str().unwrap().to_owned();
    let address = format!("/media/{identifier}/video");

    fixture.get(&address).await.assert_problem(404, "not_found");
    let status = format!("{address}/status");
    assert_eq!(fixture.ok(&status).await["state"], "preparing");
    let mut state = Value::Null;
    for _ in 0..300 {
        state = fixture.ok(&status).await;
        if state["state"] != "preparing" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(state, json!({ "state": "ready", "percentage": 100 }));

    let (status, headers, whole) = fixture.file(&address, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "video/mp4");
    assert!(!headers.contains_key(header::LAST_MODIFIED));
    let (status, headers, part) = fixture.file(&address, Some("bytes=10-19")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers[header::CONTENT_RANGE],
        format!("bytes 10-19/{}", whole.len())
    );
    assert_eq!(part, whole[10..20]);

    let copy = fixture.root.path().join("converted.mp4");
    std::fs::write(&copy, &whole).unwrap();
    let probe = run(
        "ffprobe",
        [
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            copy.to_str().unwrap(),
        ],
    );
    for expected in [
        "codec_name=h264",
        "codec_name=aac",
        "pix_fmt=yuv420p",
        "color_transfer=bt709",
        "width=320",
    ] {
        assert!(probe.contains(expected), "{expected} in {probe}");
    }
    for private in ["SECRETWORD", "2026-11", "48.1234"] {
        assert!(!probe.contains(private), "{private} in {probe}");
    }
}
