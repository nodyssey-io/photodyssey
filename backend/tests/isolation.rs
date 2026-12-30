//! The guest isolation suite (section 9 of the architecture): a guest response depends only
//! on shared photos, their visible refs and the shared texts. A failure here is a leak.

mod common;

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode, header};
use common::sharing::{Guest, Library, Options, UNKNOWN, everything, parse_address, photo};
use common::{COOKIE_NAME, Call, ORIGIN, PASSWORD, Reply, TestApplication, sign_in_call};
use jiff::SignedDuration;
use serde_json::{Value, json};

/// In everything that is outside the share, and in what is inside but never sent.
const MARKER: &str = "xmark";

const DIRECTORY: &str = "XMARKfolder";

/// The names of the files hold the marker: paths are never sent.
const ALBUM_PHOTO: &str = "XMARKa.jpg";
const SUB_ALBUM_PHOTO: &str = "XMARKb.jpg";
const UNDATED_PHOTO: &str = "XMARKc.jpg";
const OUTSIDE_PHOTO: &str = "XMARKd.jpg";
const NEVER_SHARED_PHOTO: &str = "XMARKe.jpg";

struct Shared {
    library: Library,
    trip: String,
    tokyo: String,
    alice: String,
    parent: String,
    private: String,
}

/// A shared album, `Trip`, with a sub-album, inside a library where everything else holds
/// the marker. What an option hides has words of its own.
#[allow(clippy::too_many_lines)] // One library, read from top to bottom.
async fn shared_library() -> Shared {
    let camera = [
        "-Make=CAMERAWORD",
        "-Model=CAMERAWORD body",
        "-LensModel=LENSWORD",
        "-ISO=12321",
    ];
    let place = [
        "-GPSLatitude=48.1234",
        "-GPSLatitudeRef=N",
        "-GPSLongitude=12.5678",
        "-GPSLongitudeRef=E",
    ];
    let album: Vec<&str> = camera
        .iter()
        .chain(&place)
        .chain(&[
            "-DateTimeOriginal=1987:07:14 09:30:00",
            "-XMP-dc:Subject=sea",
        ])
        .copied()
        .collect();
    let hidden = [
        "-Make=XMARKmake",
        "-Model=XMARKmodel",
        "-LensModel=XMARKlens",
        "-XMP-dc:Subject=XMARKkeyword",
        "-DateTimeOriginal=1987:07:20 10:00:00",
    ];
    let mut library = Library::new(
        DIRECTORY,
        &[
            photo(ALBUM_PHOTO, &album),
            photo(SUB_ALBUM_PHOTO, &["-DateTimeOriginal=1987:08:02 10:00:00"]),
            photo(UNDATED_PHOTO, &[]),
            photo(OUTSIDE_PHOTO, &hidden),
            photo(NEVER_SHARED_PHOTO, &hidden),
        ],
    )
    .await;
    library.work_as("xmarkadmin", "XMARK Admin").await;

    let parent = library.create("Album", "XMARKparent", None).await;
    let trip = library.create("Album", "Trip", Some(&parent)).await;
    let tokyo = library.create("Album", "Tokyo", Some(&trip)).await;
    let private = library.create("Album", "XMARKprivate", None).await;
    // A visible ref under one that guests may not see.
    let family = library.create("Album", "XMARKfamily", None).await;
    let alice = library.create("Person", "Alice", Some(&family)).await;
    let bob = library.create("Person", "XMARKbob", None).await;
    let carol = library.create("Person", "XMARKcarol", None).await;
    let zoe = library.create("Person", "Zoe", None).await;
    library
        .post(
            "/ref-types",
            &json!({
                "key": "XMARKtype", "names": { "en": "XMARKtypes", "fr": "XMARKgenres" },
                "icon": "star", "color": "pink", "sortOrder": "ascending", "grouping": "day",
            }),
        )
        .await;
    let custom = library.create("XMARKtype", "XMARKthing", None).await;

    library
        .attach(&[ALBUM_PHOTO, UNDATED_PHOTO], &[&trip])
        .await;
    library.attach(&[SUB_ALBUM_PHOTO], &[&tokyo]).await;
    library.attach(&[ALBUM_PHOTO], &[&alice]).await;
    library.attach(&[ALBUM_PHOTO], &[&private]).await;
    library
        .attach(&[OUTSIDE_PHOTO], &[&private, &bob, &alice, &custom])
        .await;
    library
        .attach(&[NEVER_SHARED_PHOTO], &[&trip, &carol])
        .await;
    library.never_share(&[NEVER_SHARED_PHOTO], true).await;

    library
        .caption(
            ALBUM_PHOTO,
            "CAPTIONWORD in [[City/Kyoto]] with [[Person/Zoe]] #Keyword/CAPTIONTAG \
             on [[Boat/Titanic]] #Boat/Titanic",
        )
        .await;
    library
        .caption(
            OUTSIDE_PHOTO,
            "XMARK words about [[Album/XMARKparent/Album/Trip]]",
        )
        .await;
    library.caption(NEVER_SHARED_PHOTO, "XMARK secret").await;

    // What is said of hidden refs stays hidden, their cover being shared or not.
    for hidden in [&parent, &private, &family, &bob, &carol] {
        library
            .change(
                hidden,
                json!({
                    "description": "XMARK text of a hidden ref",
                    "cover": library.id(ALBUM_PHOTO),
                }),
            )
            .await;
    }
    library
        .change(&zoe, json!({ "description": "ZOEWORD" }))
        .await;
    let sea = library.named("Keyword", "sea").await;
    library
        .change(&sea, json!({ "description": "SEAWORD" }))
        .await;
    let body = library.named("Camera", "Cameraword body").await;
    library
        .change(&body, json!({ "description": "GEARWORD" }))
        .await;

    library
        .change(
            &trip,
            json!({
                "aliases": ["XMARKalias"],
                "description": "DESCRIPTIONWORD with [[Person/Alice]] and [[Person/Zoe]] \
                                #Person/Alice #Person/Zoe",
                "cover": library.id(OUTSIDE_PHOTO),
            }),
        )
        .await;
    library
        .change(
            &tokyo,
            json!({ "description": "SUBWORD", "cover": library.id(SUB_ALBUM_PHOTO) }),
        )
        .await;
    library
        .change(
            &alice,
            json!({
                "aliases": ["XMARKalicia"],
                "description": "ALICEWORD said of Alice in general",
                "cover": library.id(ALBUM_PHOTO),
            }),
        )
        .await;
    for name in ["XMARK family", "XMARK friends"] {
        library.link(&private, name, &Options::EVERYTHING).await;
    }
    Shared {
        library,
        trip,
        tokyo,
        alice,
        parent,
        private,
    }
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    let needle = needle.to_ascii_lowercase();
    haystack
        .to_ascii_lowercase()
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// What a reply says, headers included.
fn said(reply: &Reply) -> Vec<u8> {
    let (_, headers, mut body) = everything(reply);
    for (name, value) in headers {
        // The policy of the whole server, and nothing of the library.
        if name != header::CONTENT_SECURITY_POLICY.as_str() {
            body.extend_from_slice(format!("\n{name}: {value}").as_bytes());
        }
    }
    body
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // Every route with every option.
async fn nothing_outside_the_share_appears_on_any_route_with_any_option() {
    let Shared { library, trip, .. } = shared_library().await;
    let mut guest = library.share(&trip, &Options::DEFAULT).await;
    // The name of the link is for admins.
    library
        .success(
            Method::PUT,
            &format!("/share-links/{}", guest.link),
            Some(&json!({
                "name": "XMARK name", "options": Options::DEFAULT.json(), "expiresAt": null,
            })),
        )
        .await;
    let addresses = library.every_guest_address().await;
    let opened = library.open(&guest.link, &guest.secret).await;
    assert!(!contains(&said(&opened), MARKER));
    guest.cookie = opened.cookie();

    // Words that must appear exactly when their option is on.
    let mut shown = BTreeSet::new();
    for options in Options::all() {
        library
            .success(
                Method::PUT,
                &format!("/share-links/{}", guest.link),
                Some(&json!({
                    "name": "XMARK name", "options": options.json(), "expiresAt": null,
                })),
            )
            .await;
        // Half of the combinations are enough where the texts of other refs do not show:
        // every option still meets both states of this one on every route.
        let ones = [
            options.captions,
            options.date,
            options.camera,
            options.location,
            options.originals,
        ]
        .into_iter()
        .filter(|&on| on)
        .count();
        let gated: [(bool, &[&str]); 8] = [
            (
                options.captions,
                &[
                    "CAPTIONWORD",
                    "CAPTIONTAG",
                    "Kyoto",
                    "DESCRIPTIONWORD",
                    "SUBWORD",
                ],
            ),
            (options.date, &["1987-07-14", "1987-08-02", "\"year\":1987"]),
            (options.camera, &["CAMERAWORD", "LENSWORD", "12321"]),
            (options.location, &["48.1234", "12.5678"]),
            (options.originals, &["attachment;"]),
            (options.ref_texts, &["ALICEWORD", "SEAWORD"]),
            // Zoe is only in a caption, and the camera is only there when it is asked for.
            (options.ref_texts && options.captions, &["ZOEWORD"]),
            (options.ref_texts && options.camera, &["GEARWORD"]),
        ];
        for address in &addresses {
            let of_refs = address.is_empty() || address.starts_with("/ref");
            if !of_refs && options.ref_texts != (ones % 2 == 1) {
                continue;
            }
            let reply = library.visit(&guest, address).await;
            let context = format!("{address} with {}: {}", options.json(), reply.text);
            assert!([200, 404].contains(&reply.status.as_u16()), "{context}");
            let said = said(&reply);
            assert!(!contains(&said, MARKER), "{context}");
            // An original keeps what its file holds, and is only sent when allowed.
            let original = address.ends_with("/original") && reply.status == StatusCode::OK;
            assert!(!original || options.originals, "{context}");
            if original {
                shown.insert("attachment;");
                continue;
            }
            // A month asked for is named in the answer, dated or not; no other is.
            if !options.date && !address.contains("1987") {
                assert!(!contains(&said, "1987"), "{context}");
            }
            for (allowed, words) in gated {
                for &word in words {
                    if contains(&said, word) {
                        assert!(allowed, "{word} in {context}");
                        shown.insert(word);
                    }
                }
            }
        }
    }
    // The test would prove nothing if the guest saw nothing.
    assert_eq!(
        shown.into_iter().collect::<Vec<_>>(),
        [
            "\"year\":1987",
            "12.5678",
            "12321",
            "1987-07-14",
            "1987-08-02",
            "48.1234",
            "ALICEWORD",
            "CAMERAWORD",
            "CAPTIONTAG",
            "CAPTIONWORD",
            "DESCRIPTIONWORD",
            "GEARWORD",
            "Kyoto",
            "LENSWORD",
            "SEAWORD",
            "SUBWORD",
            "ZOEWORD",
            "attachment;",
        ]
    );
}

fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The same address with refs, photos and types that do not exist instead of those it
/// names, the shared ref apart.
fn unknown_instead(address: &str, shared: &str) -> String {
    let mut unknown = String::new();
    for part in address.split_inclusive(['/', '=', ',']) {
        let body = part.trim_end_matches(['/', '=', ',']);
        let replaced = if uuid::Uuid::parse_str(body).is_ok() && body != shared {
            UNKNOWN
        } else if body == "XMARKtype" || body == "Country" {
            "Nothing"
        } else {
            body
        };
        unknown.push_str(replaced);
        unknown.push_str(&part[body.len()..]);
    }
    unknown
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, read from top to bottom.
async fn a_guest_sees_the_share_as_a_small_library() {
    let Shared {
        library,
        trip,
        tokyo,
        alice,
        parent,
        private,
    } = shared_library().await;
    let guest = library.share(&trip, &Options::DEFAULT).await;

    let share = library.seen(&guest, "").await;
    assert_eq!(share["itemCount"], 3);
    assert_eq!(share["refNode"]["name"], "Trip");
    assert_eq!(share["refNode"]["mediaCount"], 3);
    assert_eq!(share["refNode"]["childCount"], 1);
    assert_eq!(share["refNode"]["ancestors"], json!([]));
    // The cover is outside the share.
    assert_eq!(share["cover"], Value::Null);
    assert_eq!(share["sortOrder"], "ascending");
    assert_eq!(share["grouping"], "month");
    assert_eq!(
        share["options"],
        json!({
            "captions": true, "refTexts": false, "captureDate": true, "cameraMetadata": false,
            "location": false, "originals": false,
        })
    );
    // Zoe is in a shared caption, so she is a link; the tags of the text go beside it.
    assert_eq!(names(&share["text"]["tags"]), ["Alice", "Zoe"]);

    let types = library.seen(&guest, "/ref-types").await;
    let keys: Vec<(&str, u64)> = types["refTypes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["key"].as_str().unwrap(),
                one["refCount"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        [("Album", 2), ("Person", 2), ("City", 1), ("Keyword", 2)]
    );

    let detail = library.seen(&guest, &format!("/refs/{alice}")).await;
    assert_eq!(detail["mediaCount"], 1);
    assert_eq!(detail["ancestors"], json!([]));
    // What is said of her in general is not sent, nor a cover outside the shared tree.
    assert_eq!(detail["text"], Value::Null);
    assert_eq!(detail["cover"], Value::Null);
    let detail = library.seen(&guest, &format!("/refs/{tokyo}")).await;
    assert_eq!(
        detail["text"]["content"][0]["children"][0]["text"],
        "SUBWORD"
    );
    assert_eq!(detail["cover"]["identifier"], library.id(SUB_ALBUM_PHOTO));
    assert_eq!(names(&detail["ancestors"]), ["Trip"]);
    let children = library
        .seen(&guest, &format!("/refs/{trip}/children"))
        .await;
    assert_eq!(names(&children["refs"]), ["Tokyo"]);
    // What the photos of a view carry, without the view itself and what every photo carries.
    let within = library
        .seen(&guest, &format!("/view-refs?refs={trip}"))
        .await;
    let within = names(&within["refs"]);
    assert!(within.contains(&"Alice".to_owned()), "{within:?}");
    assert!(!within.contains(&"Trip".to_owned()), "{within:?}");

    let item = library
        .seen(&guest, &format!("/media/{}", library.id(ALBUM_PHOTO)))
        .await;
    assert_eq!(
        names(&item["refs"]),
        ["Trip", "Alice", "Zoe", "Kyoto", "CAPTIONTAG", "sea"]
    );
    assert_eq!(item["camera"], Value::Null);
    assert_eq!(item["latitude"], Value::Null);
    assert_eq!(item["originalAvailable"], false);
    assert!(item.get("files").is_none() && item.get("neverShared").is_none());

    // Unknown and forbidden get the same answer, headers included, on every route.
    let outside = [
        format!("/media/{}", library.id(OUTSIDE_PHOTO)),
        format!("/media/{}", library.id(NEVER_SHARED_PHOTO)),
        format!("/media/{}/images/thumbnail", library.id(OUTSIDE_PHOTO)),
        format!("/media/{}/images/preview", library.id(NEVER_SHARED_PHOTO)),
        format!("/media/{}/original", library.id(ALBUM_PHOTO)),
        format!("/media/{}/video", library.id(OUTSIDE_PHOTO)),
        format!("/media/{}/video/status", library.id(OUTSIDE_PHOTO)),
        // Shared, but not a video.
        format!("/media/{}/video/status", library.id(ALBUM_PHOTO)),
        format!("/refs/{parent}"),
        format!("/refs/{private}"),
        format!("/refs/{private}/children"),
        format!("/view-refs?refs={private}"),
        format!("/timeline?refs={private}"),
        format!("/timeline/1987-07?refs={trip},{parent}"),
        "/refs?type=XMARKtype".to_owned(),
        "/refs?type=Country".to_owned(),
    ];
    for address in &outside {
        let unknown = unknown_instead(address, &trip);
        let forbidden = library.visit(&guest, address).await;
        forbidden.assert_problem(404, "not_found");
        assert_eq!(
            everything(&forbidden),
            everything(&library.visit(&guest, &unknown).await),
            "{address} and {unknown}"
        );
    }

    // With the camera left out, neither it nor what it is filed under says anything.
    let gear = library.create("Keyword", "Gear", None).await;
    let camera = library.named("Camera", "Cameraword body").await;
    library.change(&camera, json!({ "parent": gear })).await;
    for address in [
        format!("/refs/{gear}"),
        format!("/refs/{camera}"),
        format!("/timeline?refs={gear}"),
    ] {
        library
            .visit(&guest, &address)
            .await
            .assert_problem(404, "not_found");
    }
    library.set_options(&guest.link, &Options::EVERYTHING).await;
    assert_eq!(count_of(&library, &guest, &gear).await, Some(1));

    // Without dates, everything is undated, and dates select nothing.
    library.set_options(&guest.link, &Options::NOTHING).await;
    let timeline = library.seen(&guest, "/timeline?days=true").await;
    assert_eq!(
        timeline,
        json!({ "totalCount": 3, "months": [{ "month": "undated", "count": 3, "days": null }] })
    );
    let listed: Vec<String> = library.seen(&guest, "/timeline/undated").await["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["identifier"].as_str().unwrap().to_owned())
        .collect();
    let mut sorted = listed.clone();
    sorted.sort_unstable();
    assert_eq!(listed, sorted);
    assert_eq!(
        library.seen(&guest, "/dates").await,
        json!({ "totalCount": 3, "undatedCount": 3, "years": [] })
    );
    assert_eq!(
        library.seen(&guest, "/timeline?date=1987").await["totalCount"],
        0
    );
    assert_eq!(
        library.seen(&guest, "/timeline/1987-07").await["items"],
        json!([])
    );
    assert_eq!(
        library.seen(&guest, "/timeline/undated?date=1987").await["items"],
        json!([])
    );
    // What only a caption attached is gone with the captions.
    let item = library
        .seen(&guest, &format!("/media/{}", library.id(ALBUM_PHOTO)))
        .await;
    assert_eq!(names(&item["refs"]), ["Trip", "Alice", "sea"]);
    assert_eq!(item["caption"], Value::Null);
    assert_eq!(library.seen(&guest, "").await["text"], Value::Null);

    // A hidden ref in a shared text is its bare name, without link or tag.
    library.set_options(&guest.link, &Options::DEFAULT).await;
    library
        .change(
            &trip,
            json!({ "description": "See [[Album/XMARKprivate]] #Album/XMARKprivate" }),
        )
        .await;
    assert_eq!(
        library.seen(&guest, "").await["text"],
        json!({
            "content": [{ "kind": "paragraph", "children": [
                { "kind": "text", "text": "See XMARKprivate" },
            ] }],
            "tags": [],
        })
    );
}

/// The combinations of options compared, with and without the texts of other refs.
fn compared_options() -> [Options; 6] {
    [
        Options::DEFAULT,
        Options::EVERYTHING,
        Options::NOTHING,
        Options {
            ref_texts: true,
            ..Options::DEFAULT
        },
        Options {
            ref_texts: true,
            ..Options::NOTHING
        },
        Options {
            ref_texts: false,
            ..Options::EVERYTHING
        },
    ]
}

/// Every guest response of a share, with a few combinations of options.
async fn responses(
    library: &Library,
    guest: &Guest,
    addresses: &[String],
) -> Vec<(String, (u16, Vec<(String, String)>, Vec<u8>))> {
    let mut found = Vec::new();
    for options in compared_options() {
        library.set_options(&guest.link, &options).await;
        for address in addresses {
            let reply = library.visit(guest, address).await;
            found.push((
                format!("{address} with {}", options.json()),
                everything(&reply),
            ));
        }
    }
    found
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // Everything outside the share that can change.
async fn what_changes_outside_the_share_changes_no_response() {
    // The same identifiers before and after: the library is changed, outside only.
    let Shared {
        mut library,
        trip,
        tokyo,
        alice,
        parent,
        private,
    } = shared_library().await;
    let guest = library.share(&trip, &Options::DEFAULT).await;
    let addresses = library.every_guest_address().await;
    let before = responses(&library, &guest, &addresses).await;

    library
        .add(&[
            photo(
                "new-1.jpg",
                &[
                    "-DateTimeOriginal=1987:07:14 09:31:00",
                    "-Model=CAMERAWORD body",
                    "-Make=CAMERAWORD",
                    "-XMP-dc:Subject=sea",
                ],
            ),
            photo("new-2.jpg", &[]),
            photo("new-3.jpg", &["-DateTimeOriginal=1987:08:02 10:00:01"]),
        ])
        .await;
    let other = library.create("Album", "Other", None).await;
    let dave = library.create("Person", "Dave", None).await;
    library.create("City", "Kyoto", Some(&other)).await;
    library.create("Person", "Alice", Some(&other)).await;
    // More on the shared refs, but not on shared photos.
    library
        .attach(&["new-1.jpg", "new-2.jpg"], &[&alice, &dave])
        .await;
    // Another album on the shared photos.
    library
        .attach(&[ALBUM_PHOTO, UNDATED_PHOTO], &[&other])
        .await;
    library.attach(&["new-3.jpg"], &[&private]).await;
    // Never-shared photos inside the album and its sub-album.
    library.never_share(&["new-2.jpg", "new-3.jpg"], true).await;
    library.attach(&["new-2.jpg"], &[&trip]).await;
    library.attach(&["new-3.jpg"], &[&tokyo]).await;
    library
        .caption(
            "new-1.jpg",
            "[[Album/Tokyo]] [[City/Tokyo town]] with [[Person/Dave]]",
        )
        .await;
    // Parents of the shared album.
    let above = library.create("Album", "Above", None).await;
    library
        .change(&parent, json!({ "parent": above, "name": "Renamed" }))
        .await;
    library.change(&trip, json!({ "parent": other })).await;
    library
        .change(&trip, json!({ "aliases": ["XMARKalias", "Journey"] }))
        .await;
    library
        .change(&alice, json!({ "aliases": [], "parent": above }))
        .await;
    for identifier in [&dave, &above] {
        library
            .change(identifier, json!({ "description": "Out of sight" }))
            .await;
    }
    library
        .change(&private, json!({ "description": "About [[Album/Trip]]" }))
        .await;
    library
        .success(Method::DELETE, &format!("/refs/{above}"), None)
        .await;
    library
        .link(&other, "Another link", &Options::EVERYTHING)
        .await;
    // What a shared text already names, of a type that did not exist: now it does.
    library
        .post(
            "/ref-types",
            &json!({
                "key": "Boat", "names": { "en": "Boat", "fr": "Bateau" },
                "icon": "star", "color": "red", "sortOrder": "descending", "grouping": "month",
            }),
        )
        .await;
    let titanic = library.create("Boat", "Titanic", None).await;
    library.attach(&["new-1.jpg"], &[&titanic]).await;

    let after = responses(&library, &guest, &addresses).await;
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(
            (&before.0, before.1.0, String::from_utf8_lossy(&before.1.2)),
            (&after.0, after.1.0, String::from_utf8_lossy(&after.1.2)),
        );
        assert!(before == after, "{}", before.0);
    }

    // What is said of a visible ref outside the share: only the links that send such texts
    // answer differently, and only about that ref.
    library
        .change(&alice, json!({ "description": "Much more" }))
        .await;
    let later = responses(&library, &guest, &addresses).await;
    let mut changed = BTreeSet::new();
    for (before, later) in after.iter().zip(&later) {
        if before != later {
            changed.insert(before.0.clone());
        }
    }
    let expected: BTreeSet<String> = compared_options()
        .iter()
        .filter(|options| options.ref_texts)
        .map(|options| format!("/refs/{alice} with {}", options.json()))
        .collect();
    assert_eq!(changed, expected);
}

/// Stars are for admins: rating photos changes nothing for a guest, and asking for stars
/// filters nothing.
#[tokio::test]
async fn guests_learn_nothing_of_stars() {
    let Shared { library, trip, .. } = shared_library().await;
    let guest = library.share(&trip, &Options::DEFAULT).await;
    let addresses = library.every_guest_address().await;
    let before = responses(&library, &guest, &addresses).await;

    for (names, rating) in [
        (&[ALBUM_PHOTO, OUTSIDE_PHOTO][..], 5),
        (&[UNDATED_PHOTO, NEVER_SHARED_PHOTO][..], 1),
    ] {
        let body = json!({
            "selection": library.list(names),
            "action": { "kind": "setRating", "rating": rating },
        });
        assert_eq!(
            library.post("/media-operations", &body).await["changedCount"],
            2
        );
    }

    let after = responses(&library, &guest, &addresses).await;
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert!(before == after, "{}", before.0);
        assert!(!contains(&after.1.2, "\"rating\""), "{}", after.0);
    }
    let asked: Vec<String> = addresses
        .iter()
        .filter(|address| address.starts_with("/timeline") || address.starts_with("/view-refs"))
        .cloned()
        .collect();
    for address in asked {
        let separator = if address.contains('?') { '&' } else { '?' };
        let plain = library.visit(&guest, &address).await;
        for rating in ["1", "5", "many"] {
            let filtered = library
                .visit(&guest, &format!("{address}{separator}rating={rating}"))
                .await;
            assert_eq!(filtered.status, plain.status, "{address} {rating}");
            assert_eq!(filtered.bytes, plain.bytes, "{address} {rating}");
        }
    }
}

/// Which of these photos a guest can reach, checked on every way to a photo.
async fn reachable(library: &Library, guest: &Guest, photos: &[&str]) -> Vec<String> {
    let share = library.seen(guest, "").await;
    let timeline = library.seen(guest, "/timeline").await;
    let dates = library.seen(guest, "/dates").await;
    let mut listed = BTreeSet::new();
    for month in timeline["months"].as_array().unwrap() {
        let month = month["month"].as_str().unwrap();
        for item in library.seen(guest, &format!("/timeline/{month}")).await["items"]
            .as_array()
            .unwrap()
        {
            listed.insert(item["identifier"].as_str().unwrap().to_owned());
        }
    }
    assert_eq!(share["itemCount"], listed.len());
    assert_eq!(share["refNode"]["mediaCount"], listed.len());
    assert_eq!(timeline["totalCount"], listed.len());
    assert_eq!(dates["totalCount"], listed.len());
    let originals = share["options"]["originals"].as_bool().unwrap();
    let mut found = Vec::new();
    for &name in photos {
        let identifier = library.id(name).to_owned();
        let there = listed.contains(&identifier);
        for (address, expected) in [
            (format!("/media/{identifier}"), there),
            (format!("/media/{identifier}/images/thumbnail"), there),
            (format!("/media/{identifier}/images/preview"), there),
            (format!("/media/{identifier}/images/full"), there),
            (format!("/media/{identifier}/original"), there && originals),
        ] {
            let status = library.visit(guest, &address).await.status.as_u16();
            assert_eq!(
                status,
                if expected { 200 } else { 404 },
                "{name}: {address}"
            );
        }
        if there {
            found.push(name.to_owned());
        }
    }
    assert_eq!(found.len(), listed.len(), "a photo was not looked at");
    found
}

const PHOTOS: [&str; 5] = [
    ALBUM_PHOTO,
    SUB_ALBUM_PHOTO,
    UNDATED_PHOTO,
    OUTSIDE_PHOTO,
    NEVER_SHARED_PHOTO,
];
const SHARED: [&str; 3] = [ALBUM_PHOTO, SUB_ALBUM_PHOTO, UNDATED_PHOTO];

async fn count_of(library: &Library, guest: &Guest, identifier: &str) -> Option<u64> {
    let reply = library.visit(guest, &format!("/refs/{identifier}")).await;
    (reply.status == StatusCode::OK).then(|| reply.json()["mediaCount"].as_u64().unwrap())
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One change after another, each with its effect.
async fn every_change_takes_effect_at_the_next_request() {
    let Shared {
        library,
        trip,
        tokyo,
        alice,
        private,
        ..
    } = shared_library().await;
    let guest = library.share(&trip, &Options::EVERYTHING).await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);
    assert_eq!(count_of(&library, &guest, &alice).await, Some(1));

    // A mention publishes nothing.
    library
        .caption(OUTSIDE_PHOTO, "[[Album/Trip]] and [[Album/Tokyo]]")
        .await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);
    assert_eq!(count_of(&library, &guest, &alice).await, Some(1));

    // Never shared, and shared again.
    library.never_share(&[ALBUM_PHOTO], true).await;
    assert_eq!(
        reachable(&library, &guest, &PHOTOS).await,
        [SUB_ALBUM_PHOTO, UNDATED_PHOTO]
    );
    assert_eq!(count_of(&library, &guest, &alice).await, None);
    library.never_share(&[ALBUM_PHOTO], false).await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);
    assert_eq!(count_of(&library, &guest, &alice).await, Some(1));

    // Another ref on a shared photo, attached and detached.
    library.attach(&[UNDATED_PHOTO], &[&alice]).await;
    assert_eq!(count_of(&library, &guest, &alice).await, Some(2));
    library.detach(&[UNDATED_PHOTO], &[&alice]).await;
    assert_eq!(count_of(&library, &guest, &alice).await, Some(1));

    // Detached from the album.
    library.detach(&[UNDATED_PHOTO], &[&trip]).await;
    assert_eq!(
        reachable(&library, &guest, &PHOTOS).await,
        [ALBUM_PHOTO, SUB_ALBUM_PHOTO]
    );
    library.attach(&[UNDATED_PHOTO], &[&trip]).await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);

    // A type that guests no longer see.
    let person = json!({
        "names": { "en": "Person", "fr": "Personne" }, "icon": "person", "color": "purple",
        "visibleToGuests": false, "sortOrder": "descending", "grouping": "month",
    });
    library
        .success(Method::PUT, "/ref-types/Person", Some(&person))
        .await;
    assert_eq!(count_of(&library, &guest, &alice).await, None);

    // Every option, from the next request on.
    let album = format!("/media/{}", library.id(ALBUM_PHOTO));
    assert_eq!(library.seen(&guest, &album).await["latitude"], 48.1234);
    library.set_options(&guest.link, &Options::DEFAULT).await;
    let item = library.seen(&guest, &album).await;
    assert_eq!(item["latitude"], Value::Null);
    assert_eq!(item["camera"], Value::Null);
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);
    library.set_options(&guest.link, &Options::EVERYTHING).await;

    // Moved out of the album.
    library.change(&tokyo, json!({ "parent": private })).await;
    assert_eq!(
        reachable(&library, &guest, &PHOTOS).await,
        [ALBUM_PHOTO, UNDATED_PHOTO]
    );
    assert_eq!(count_of(&library, &guest, &tokyo).await, None);
    library.change(&tokyo, json!({ "parent": trip })).await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);

    // Merged into a ref outside: its photos leave with it.
    library
        .post(&format!("/refs/{tokyo}/merge"), &json!({ "into": private }))
        .await;
    assert_eq!(
        reachable(&library, &guest, &PHOTOS).await,
        [ALBUM_PHOTO, UNDATED_PHOTO]
    );

    // A sub-album that is deleted takes its attachments with it.
    let kyoto = library.create("Album", "Kyoto", Some(&trip)).await;
    library.attach(&[SUB_ALBUM_PHOTO], &[&kyoto]).await;
    assert_eq!(reachable(&library, &guest, &PHOTOS).await, SHARED);
    library
        .success(Method::DELETE, &format!("/refs/{kyoto}"), None)
        .await;
    assert_eq!(
        reachable(&library, &guest, &PHOTOS).await,
        [ALBUM_PHOTO, UNDATED_PHOTO]
    );
}

async fn assert_ended(library: &Library, guest: &Guest) {
    for address in library.every_guest_address().await {
        library
            .visit(guest, &address)
            .await
            .assert_problem(401, "share_session_required");
    }
}

#[tokio::test]
async fn merging_or_deleting_a_shared_ref_ends_its_links() {
    let Shared {
        library,
        trip,
        private,
        ..
    } = shared_library().await;
    let merged = library.share(&trip, &Options::EVERYTHING).await;
    library.seen(&merged, "").await;
    let other = library.create("Album", "Kept", None).await;
    library
        .post(&format!("/refs/{trip}/merge"), &json!({ "into": other }))
        .await;
    assert_ended(&library, &merged).await;
    library
        .open(&merged.link, &merged.secret)
        .await
        .assert_problem(404, "share_not_available");
    // No link moved to the ref that received the photos.
    let links = library.get(&format!("/share-links?ref={other}")).await;
    assert_eq!(links["shareLinks"], json!([]));

    let deleted = library.share(&private, &Options::EVERYTHING).await;
    library.seen(&deleted, "").await;
    library
        .success(Method::DELETE, &format!("/refs/{private}"), None)
        .await;
    assert_ended(&library, &deleted).await;
    assert_eq!(library.get("/share-links").await["shareLinks"], json!([]));
}

#[tokio::test]
async fn expiry_revocation_and_a_new_address_end_the_access() {
    let Shared { library, trip, .. } = shared_library().await;

    // Expiry: the test clock starts on 2026-12-23T10:00:00Z.
    let created = library
        .post(
            "/share-links",
            &json!({
                "refNode": trip, "name": "", "options": Options::EVERYTHING.json(),
                "expiresAt": "2026-12-24T10:00:00Z",
            }),
        )
        .await;
    let expiring = library.guest(parse_address(&created)).await;
    library.application.advance(SignedDuration::from_hours(23));
    assert_eq!(reachable(&library, &expiring, &PHOTOS).await, SHARED);
    library.application.advance(SignedDuration::from_hours(1));
    assert_ended(&library, &expiring).await;
    library
        .open(&expiring.link, &expiring.secret)
        .await
        .assert_problem(404, "share_not_available");
    library
        .call(
            Method::POST,
            &format!("/share-links/{}/preview", expiring.link),
            None,
        )
        .await
        .assert_problem(404, "not_found");

    // Revocation.
    let revoked = library.share(&trip, &Options::EVERYTHING).await;
    library.seen(&revoked, "").await;
    library
        .success(
            Method::DELETE,
            &format!("/share-links/{}", revoked.link),
            None,
        )
        .await;
    assert_ended(&library, &revoked).await;
    library
        .open(&revoked.link, &revoked.secret)
        .await
        .assert_problem(404, "share_not_available");

    // A new address ends the previous one and its sessions.
    let replaced = library.share(&trip, &Options::EVERYTHING).await;
    library.seen(&replaced, "").await;
    let renewed = library
        .post(
            &format!("/share-links/{}/address", replaced.link),
            &json!({}),
        )
        .await;
    assert_ended(&library, &replaced).await;
    library
        .open(&replaced.link, &replaced.secret)
        .await
        .assert_problem(404, "share_not_available");
    let again = library.guest(parse_address(&renewed)).await;
    assert_eq!(again.link, replaced.link);
    assert_eq!(reachable(&library, &again, &PHOTOS).await, SHARED);
}

#[tokio::test]
async fn metadata_publishes_nothing_and_never_shared_survives_a_changed_file() {
    let mut library = Library::new(
        "photos",
        &[
            photo("a.jpg", &["-XMP-dc:Subject=sea"]),
            photo("b.jpg", &["-XMP-dc:Subject=sea"]),
            photo("c.jpg", &[]),
        ],
    )
    .await;
    // Only what was attached by hand is shared, though the files name the ref.
    let sea = library.named("Keyword", "sea").await;
    let guest = library.share(&sea, &Options::DEFAULT).await;
    assert_eq!(library.seen(&guest, "").await["itemCount"], 0);
    assert_eq!(
        reachable(&library, &guest, &["a.jpg", "b.jpg", "c.jpg"]).await,
        [] as [String; 0]
    );
    library.attach(&["a.jpg", "c.jpg"], &[&sea]).await;
    assert_eq!(
        reachable(&library, &guest, &["a.jpg", "b.jpg", "c.jpg"]).await,
        ["a.jpg", "c.jpg"]
    );

    // A never-shared photo whose file becomes a copy of a shared one: the two become one,
    // which is never shared.
    library.never_share(&["b.jpg"], true).await;
    std::fs::copy(library.path("a.jpg"), library.path("b.jpg")).unwrap();
    common::media::age(&library.path("b.jpg"), 1800);
    library.rescan().await;
    let identifier = library.id("a.jpg").to_owned();
    assert_eq!(library.id("b.jpg"), identifier);
    library
        .visit(&guest, &format!("/media/{identifier}"))
        .await
        .assert_problem(404, "not_found");
    assert_eq!(library.seen(&guest, "").await["itemCount"], 1);
}

#[tokio::test]
async fn a_session_belongs_to_one_link_and_admins_and_guests_do_not_mix() {
    let Shared {
        library,
        trip,
        private,
        ..
    } = shared_library().await;
    let first = library.share(&trip, &Options::DEFAULT).await;
    let second = library.share(&private, &Options::DEFAULT).await;
    let elsewhere = |link: &str, cookie: &str| {
        Call::new(Method::GET, &format!("/api/guest/{link}"))
            .origin(None)
            .cookie(cookie)
    };
    let (_, value) = first.cookie.split_once('=').unwrap();
    // The session of one link, under its own cookie name or the name of the other.
    let renamed = format!("__Secure-photodyssey_share_{}={value}", second.link);
    let mut refused = Vec::new();
    for call in [
        elsewhere(&second.link, &first.cookie),
        elsewhere(&second.link, &renamed),
        // The admin session means nothing here.
        elsewhere(&first.link, &library.cookie),
        elsewhere(&first.link, &format!("{COOKIE_NAME}={value}")),
        Call::new(Method::GET, &format!("/api/guest/{}", first.link)),
        elsewhere(UNKNOWN, &first.cookie),
        elsewhere("nonsense", &first.cookie),
    ] {
        let reply = library.application.send(call).await;
        reply.assert_problem(401, "share_session_required");
        refused.push(everything(&reply));
    }
    assert!(refused.windows(2).all(|pair| pair[0] == pair[1]));

    // A guest cookie opens nothing of the admin side, even renamed.
    for cookie in [first.cookie.clone(), format!("{COOKIE_NAME}={value}")] {
        for path in [
            "/api/admin/session",
            "/api/admin/timeline",
            "/api/admin/share-links",
        ] {
            library
                .application
                .send(Call::new(Method::GET, path).cookie(&cookie))
                .await
                .assert_problem(401, "authentication_required");
        }
    }

    // Wrong, unknown and malformed get one answer.
    let mut unavailable = Vec::new();
    for (link, secret) in [
        (first.link.as_str(), second.secret.as_str()),
        (first.link.as_str(), ""),
        (UNKNOWN, first.secret.as_str()),
        ("nonsense", first.secret.as_str()),
    ] {
        let reply = library.open(link, secret).await;
        reply.assert_problem(404, "share_not_available");
        assert!(!reply.headers.contains_key(header::SET_COOKIE));
        unavailable.push(everything(&reply));
    }
    assert!(unavailable.windows(2).all(|pair| pair[0] == pair[1]));

    let opened = library.open(&first.link, &first.secret).await;
    let cookie = opened.header(header::SET_COOKIE).unwrap();
    assert!(cookie.starts_with(&format!("__Secure-photodyssey_share_{}=", first.link)));
    let mut attributes: Vec<&str> = cookie.split("; ").skip(1).collect();
    attributes.sort_unstable();
    assert_eq!(
        attributes,
        [
            "HttpOnly",
            "Max-Age=2592000",
            &format!("Path=/api/guest/{}", first.link),
            "SameSite=Strict",
            "Secure",
        ]
    );
    for reply in [opened, library.visit(&first, "").await] {
        assert_eq!(
            reply.headers.get("x-robots-tag").unwrap(),
            "noindex, nofollow"
        );
        assert_eq!(reply.header(header::CACHE_CONTROL), Some("no-store"));
    }
    let image = library
        .visit(
            &first,
            &format!("/media/{}/images/preview", library.id(ALBUM_PHOTO)),
        )
        .await;
    assert!(
        image
            .header(header::CACHE_CONTROL)
            .unwrap()
            .starts_with("private")
    );

    // A session lasts thirty days, renewed while used.
    library.application.advance(SignedDuration::from_hours(48));
    let renewed = library.visit(&first, "").await;
    assert_eq!(renewed.cookie(), first.cookie);
    library
        .application
        .advance(SignedDuration::from_hours(31 * 24));
    library
        .visit(&first, "")
        .await
        .assert_problem(401, "share_session_required");
}

#[tokio::test]
async fn originals_say_nothing_of_their_file() {
    let Shared { library, trip, .. } = shared_library().await;
    let guest = library.share(&trip, &Options::EVERYTHING).await;
    let identifier = library.id(ALBUM_PHOTO).to_owned();
    let address = format!("{}/media/{identifier}/original", guest.base());
    let reply = library
        .visit(&guest, &format!("/media/{identifier}/original"))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.header(header::CONTENT_DISPOSITION).unwrap(),
        format!(
            "attachment; filename=\"photo-{identifier}.jpg\"; \
             filename*=UTF-8''photo-{identifier}.jpg"
        )
    );
    assert!(!reply.headers.contains_key(header::LAST_MODIFIED));
    assert!(!reply.headers.contains_key(header::ETAG));
    // The date of the file cannot be probed with a condition either.
    let probed = library
        .application
        .send(
            Call::new(Method::GET, &address)
                .cookie(&guest.cookie)
                .header("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT"),
        )
        .await;
    assert_eq!(probed.status, StatusCode::OK);
    assert_eq!(probed.bytes, reply.bytes);
}

const SHARE_HOST: &str = "share.example.net";
const ADMIN_HOST: &str = "photos.example.org";

#[tokio::test]
#[allow(clippy::too_many_lines)] // Every kind of path, on every kind of host.
async fn a_separate_share_host_answers_guests_only() {
    let frontend = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(frontend.path().join("assets")).unwrap();
    std::fs::write(frontend.path().join("index.html"), "<p>admin</p>").unwrap();
    std::fs::write(frontend.path().join("share.html"), "<p>guest</p>").unwrap();
    std::fs::write(frontend.path().join("assets/a.js"), "run()").unwrap();
    let mut settings = common::settings();
    settings.share_origin = format!("https://{SHARE_HOST}");
    settings.frontend_directory = Some(frontend.path().to_owned());
    // An admin reaches the application on its own host, as every call here says.
    let application = TestApplication::with_settings(settings).await;
    application
        .accounts
        .create("marie", "Marie", PASSWORD.to_owned())
        .await
        .unwrap();
    let cookie = application
        .send(sign_in_call("marie", PASSWORD).header("host", ADMIN_HOST))
        .await
        .cookie();
    let admin = |method: Method, path: &str| {
        Call::new(method, path)
            .header("host", ADMIN_HOST)
            .cookie(&cookie)
    };
    let reply = application
        .send(
            admin(Method::POST, "/api/admin/refs")
                .json(&json!({ "refType": "Album", "name": "Trip", "parent": null })),
        )
        .await;
    let trip = reply.json()["identifier"].as_str().unwrap().to_owned();
    let created = application
        .send(admin(Method::POST, "/api/admin/share-links").json(&json!({
            "refNode": trip, "name": "", "options": Options::DEFAULT.json(), "expiresAt": null,
        })))
        .await
        .json();
    let (link, secret) = parse_address(&created);
    assert_eq!(
        created["address"],
        format!("https://{SHARE_HOST}/share/{link}#{secret}")
    );

    for host in [ADMIN_HOST, "PHOTOS.example.org:443"] {
        for path in [
            "/",
            "/settings",
            "/api/admin/refs?type=Album",
            "/index.html",
        ] {
            let reply = application
                .send(
                    Call::new(Method::GET, path)
                        .header("host", host)
                        .cookie(&cookie),
                )
                .await;
            assert_eq!(reply.status, StatusCode::OK, "{host}{path}");
        }
    }

    // Any other host: the guest side alone, whatever other headers claim.
    for host in [
        Some(SHARE_HOST),
        Some("photos.example.org.evil.example"),
        Some("photos.example.org:8443"),
        Some("photos.example.org."),
        None,
    ] {
        let on = |method: Method, path: &str| {
            let call = Call::new(method, path)
                .header("x-forwarded-host", ADMIN_HOST)
                .header("forwarded", &format!("host={ADMIN_HOST}"))
                .cookie(&cookie);
            match host {
                Some(host) => call.header("host", host),
                None => call,
            }
        };
        for (method, path) in [
            (Method::GET, "/"),
            (Method::GET, "/index.html"),
            (Method::GET, "/share.html"),
            (Method::GET, "/settings"),
            (Method::GET, "//api/admin/session"),
            (Method::GET, "/api/admin/session"),
            (Method::GET, "/api/admin/identity-providers"),
            (Method::GET, "/api/admin"),
            (Method::POST, "/api/admin/session/password"),
            (Method::DELETE, "/api/admin/session"),
        ] {
            application
                .send(on(method, path))
                .await
                .assert_problem(404, "not_found");
        }
        let page = application
            .send(on(Method::GET, &format!("/share/{link}")))
            .await;
        assert_eq!(page.text, "<p>guest</p>", "{host:?}");
        assert_eq!(
            page.headers.get("x-robots-tag").unwrap(),
            "noindex, nofollow"
        );
        let asset = application.send(on(Method::GET, "/assets/a.js")).await;
        assert_eq!(asset.text, "run()");
        // The frontend is not walked out of from the open paths.
        for path in ["/assets/%2e%2e/index.html", "/assets/..%2findex.html"] {
            let reply = application.send(on(Method::GET, path)).await;
            assert!(!reply.text.contains("<p>admin</p>"), "{path}");
        }
    }

    // HTTP/2 names the host in the address.
    application
        .send(
            Call::new(
                Method::GET,
                &format!("https://{SHARE_HOST}/api/admin/identity-providers"),
            )
            .header("host", ADMIN_HOST),
        )
        .await
        .assert_problem(404, "not_found");
    let reply = application
        .send(Call::new(
            Method::GET,
            &format!("https://{ADMIN_HOST}/api/admin/identity-providers"),
        ))
        .await;
    assert_eq!(reply.status, StatusCode::OK);

    // The session opens from either origin; admin writes only from the admin one.
    for (host, origin, status) in [
        (SHARE_HOST, format!("https://{SHARE_HOST}"), 204),
        (ADMIN_HOST, ORIGIN.to_owned(), 204),
        (SHARE_HOST, "https://evil.example".to_owned(), 403),
    ] {
        let reply = application
            .send(
                Call::new(Method::POST, &format!("/api/guest/{link}/session"))
                    .header("host", host)
                    .origin(Some(&origin))
                    .json(&json!({ "secret": secret })),
            )
            .await;
        assert_eq!(reply.status.as_u16(), status, "{origin}");
    }
    application
        .send(
            admin(Method::DELETE, "/api/admin/session")
                .origin(Some(&format!("https://{SHARE_HOST}"))),
        )
        .await
        .assert_problem(403, "origin_not_allowed");
}

#[tokio::test]
async fn edited_texts_reach_guests_at_once_but_only_those_the_link_sends() {
    let mut library = Library::new("photos", &[]).await;
    library.add(&[photo("tower.jpg", &[])]).await;
    let city = library.create("City", "Paris", None).await;
    let place = library.create("Place", "Tower", Some(&city)).await;
    let person = library.create("Person", "Alice", None).await;
    library.create("Person", "Bob", None).await;
    library.attach(&["tower.jpg"], &[&place, &person]).await;
    for ref_texts in [false, true] {
        let guest = library
            .share(
                &city,
                &Options {
                    captions: true,
                    ref_texts,
                    ..Options::NOTHING
                },
            )
            .await;
        for text in ["First", "Second"] {
            for identifier in [&city, &place, &person] {
                library
                    .change(identifier, json!({ "description": text }))
                    .await;
            }
            for (identifier, shown) in [(&city, true), (&place, true), (&person, ref_texts)] {
                let detail = library.seen(&guest, &format!("/refs/{identifier}")).await;
                let said = &detail["text"]["content"][0]["children"][0]["text"];
                assert_eq!(said.as_str(), shown.then_some(text), "{}", detail["name"]);
            }
        }
    }

    // Bob is in no photo: the text of Alice shows what is written and nothing more.
    library
        .change(
            &person,
            json!({ "description": "With [[Person/Bob|a friend]] #Person/Bob" }),
        )
        .await;
    let options = Options {
        ref_texts: true,
        ..Options::DEFAULT
    };
    let guest = library.share(&city, &options).await;
    let address = format!("/refs/{person}");
    assert_eq!(
        library.seen(&guest, &address).await["text"],
        json!({
            "content": [{ "kind": "paragraph", "children": [
                { "kind": "text", "text": "With a friend" },
            ] }],
            "tags": [],
        })
    );

    // Switched off, from the next request on: text and cover go.
    library
        .change(&person, json!({ "cover": library.id("tower.jpg") }))
        .await;
    assert_eq!(
        library.seen(&guest, &address).await["cover"]["identifier"],
        library.id("tower.jpg")
    );
    library.set_options(&guest.link, &Options::DEFAULT).await;
    let detail = library.seen(&guest, &address).await;
    assert_eq!(detail["text"], Value::Null);
    assert_eq!(detail["cover"], Value::Null);
    library.set_options(&guest.link, &options).await;
    assert_ne!(library.seen(&guest, &address).await["text"], Value::Null);
}
