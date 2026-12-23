//! What is learnt from each kind of file, and what the generated images look like.

mod common;

use std::io::Write as _;

use common::media::{
    TestLibrary, age, dimensions, gain_map_image, header, image, perceptual_quantizer_image, run,
    sized_gain_map_image, tag, tags, video,
};
use photodyssey::domain::MediaKind;
use photodyssey::imaging::ImageSize;

/// Nothing of the metadata of an original may remain in an image.
fn assert_clean(path: &std::path::Path) {
    let tags = tags(path);
    for forbidden in [
        "[IFD0]",
        "[ExifIFD]",
        "[GPS]",
        "[IPTC]",
        "GPS",
        "[Keys]",
        "Keywords",
    ] {
        assert!(!tags.contains(forbidden), "{forbidden} in {tags}");
    }
}

fn boost(header: &str) -> f64 {
    header
        .lines()
        .find_map(|line| line.strip_prefix("gainmap-max-content-boost: "))
        .and_then(|values| values.split_whitespace().next())
        .and_then(|value| value.replace(',', ".").parse().ok())
        .expect("a gain map")
}

#[tokio::test]
async fn a_turned_photo_is_upright_without_metadata_and_described() {
    let test = TestLibrary::new().await;
    let path = test.photos().join("a.jpg");
    image(&path, 4200, 2800, 10);
    tag(
        &path,
        &[
            "-DateTimeOriginal=2026:07:14 09:30:00",
            "-OffsetTimeOriginal=+09:00",
            "-Orientation#=6",
            "-Make=SONY",
            "-Model=ILCE-7M4",
            "-LensModel=FE 20-70mm F4 G",
            "-ExposureTime=1/125",
            "-FNumber=13",
            "-ISO=1250",
            "-FocalLength=21",
            "-GPSLatitude=48.5",
            "-GPSLatitudeRef=N",
            "-GPSLongitude=0.25",
            "-GPSLongitudeRef=W",
            "-Keywords=voyage",
        ],
    );
    test.index().await;
    let item = test.items().await.remove(0);
    assert_eq!((item.width, item.height), (2800, 4200));
    assert!(!item.high_dynamic_range && !item.has_motion);
    assert!(
        item.placeholder
            .as_ref()
            .is_some_and(|bytes| bytes.len() > 5)
    );

    let (detail, _) = test.library.media_item(item.identifier).await.unwrap();
    assert_eq!(
        detail.summary.captured_at_local.as_deref(),
        Some("2026-07-14T09:30:00")
    );
    assert_eq!(detail.capture_offset_minutes, Some(540));
    assert_eq!(detail.capture_precision.as_deref(), Some("instant"));
    let exposure = detail.exposure;
    assert_eq!(exposure.camera.as_deref(), Some("Sony ILCE-7M4"));
    assert_eq!(exposure.lens.as_deref(), Some("FE 20-70mm F4 G"));
    assert_eq!(exposure.exposure_time_seconds, Some(0.008));
    assert_eq!(exposure.aperture, Some(13.0));
    assert_eq!(exposure.sensitivity, Some(1250));
    assert_eq!(exposure.focal_length_millimetres, Some(21.0));
    assert_eq!(exposure.latitude, Some(48.5));
    assert_eq!(exposure.longitude, Some(-0.25));

    for (size, expected) in [
        (ImageSize::Thumbnail, (267, 400)),
        (ImageSize::Preview, (1280, 1920)),
        (ImageSize::Full, (2560, 3840)),
    ] {
        let path = test.image(item.identifier, size).await;
        assert_eq!(dimensions(&path), expected);
        assert!(header(&path).contains("interlaced: 1"));
        assert_clean(&path);
    }
}

#[tokio::test]
async fn a_small_photo_is_never_enlarged() {
    let test = TestLibrary::new().await;
    image(&test.photos().join("a.png"), 300, 200, 10);
    test.index().await;
    let item = test.items().await.remove(0);
    assert_eq!(item.captured_at_local, None);
    for size in [ImageSize::Thumbnail, ImageSize::Preview, ImageSize::Full] {
        assert_eq!(
            dimensions(&test.image(item.identifier, size).await),
            (300, 200)
        );
    }
}

#[tokio::test]
async fn gain_maps_are_kept_in_all_but_the_thumbnail() {
    let test = TestLibrary::new().await;
    gain_map_image(&test.photos().join("upright.jpg"));
    let turned = test.photos().join("turned.jpg");
    gain_map_image(&turned);
    tag(&turned, &["-Orientation#=6"]);
    test.index().await;

    let items = test.items().await;
    assert_eq!(items.len(), 2);
    for item in items {
        assert!(item.high_dynamic_range);
        let preview = test.image(item.identifier, ImageSize::Preview).await;
        let description = header(&preview);
        assert!(boost(&description) > 1.5, "{description}");
        assert_clean(&preview);
        let thumbnail = test.image(item.identifier, ImageSize::Thumbnail).await;
        assert!(header(&thumbnail).contains("vips-loader: jpegload"));

        // The map must be turned like the picture.
        let map = test.data().join("map.jpg");
        let bytes = std::process::Command::new("exiftool")
            .args(["-b", "-MPImage2"])
            .arg(&preview)
            .output()
            .unwrap()
            .stdout;
        std::fs::write(&map, bytes).unwrap();
        let (width, height) = dimensions(&preview);
        assert_eq!((width, height), (item.width, item.height));
        let (map_width, map_height) = dimensions(&map);
        assert_eq!(width > height, map_width > map_height);
    }
}

#[tokio::test]
async fn perceptual_quantizer_pixels_keep_their_highlights() {
    let test = TestLibrary::new().await;
    perceptual_quantizer_image(&test.photos().join("a.jxl"));
    test.index().await;
    let item = test.items().await.remove(0);
    assert!(item.high_dynamic_range);
    let preview = test.image(item.identifier, ImageSize::Preview).await;
    assert!(boost(&header(&preview)) > 3.0, "{}", header(&preview));
    assert_clean(&preview);
}

#[tokio::test]
async fn videos_have_an_upright_poster_and_a_date() {
    let test = TestLibrary::new().await;
    let flat = test.root().join("flat.mp4");
    video(
        &flat,
        "320x240",
        "3",
        &["-metadata", "creation_time=2026-11-16T11:21:42Z"],
    );
    // A phone held upright: the frames are sideways, with a rotation to apply.
    let turned = test.photos().join("VID_20261116_122126.mp4");
    common::media::run(
        "ffmpeg",
        [
            "-v".as_ref(),
            "error".as_ref(),
            "-display_rotation".as_ref(),
            "90".as_ref(),
            "-i".as_ref(),
            flat.as_os_str(),
            "-c".as_ref(),
            "copy".as_ref(),
            "-map_metadata".as_ref(),
            "0".as_ref(),
            turned.as_os_str(),
        ] as [&std::ffi::OsStr; 11],
    );
    age(&turned, 60);
    video(&test.photos().join("short.mp4"), "64x48", "0.4", &[]);
    video(
        &test.photos().join("hybrid.mp4"),
        "64x48",
        "1.5",
        &[
            "-vf",
            "setparams=color_primaries=bt2020:color_trc=arib-std-b67:colorspace=bt2020nc",
        ],
    );
    test.index().await;
    assert_eq!(test.failures().await, []);

    let items = test.items().await;
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(|item| item.media_kind == MediaKind::Video));
    let phone = &items[0];
    assert_eq!(
        phone.captured_at_local.as_deref(),
        Some("2026-11-16T12:21:26")
    );
    assert_eq!((phone.width, phone.height), (240, 320));
    assert!((phone.duration_seconds.unwrap() - 3.0).abs() < 0.2);
    let poster = test.image(phone.identifier, ImageSize::Preview).await;
    assert_eq!(dimensions(&poster), (240, 320));
    let (detail, _) = test.library.media_item(phone.identifier).await.unwrap();
    assert_eq!(detail.capture_offset_minutes, Some(60));
    assert_eq!(
        items.iter().filter(|item| item.high_dynamic_range).count(),
        1
    );
}

#[tokio::test]
async fn a_motion_photo_is_recognised() {
    let test = TestLibrary::new().await;
    let clip = test.root().join("clip.mp4");
    video(&clip, "64x48", "1", &[]);
    let clip = std::fs::read(&clip).unwrap();
    let path = test.photos().join("motion.jpg");
    image(&path, 64, 48, 10);
    let container = format!(
        "-XMP-GContainer:ContainerDirectory=[{{Item={{Mime=image/jpeg,Semantic=Primary}}}},\
         {{Item={{Mime=video/mp4,Semantic=MotionPhoto,Length={}}}}}]",
        clip.len()
    );
    tag(&path, &[&container]);
    let still = std::fs::metadata(&path).unwrap().len();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(&clip)
        .unwrap();
    age(&path, 60);
    // Announced but not there.
    let lying = test.photos().join("lying.jpg");
    image(&lying, 64, 48, 200);
    tag(&lying, &[&container]);

    test.index().await;
    let items = test.items().await;
    assert_eq!(items.iter().filter(|item| item.has_motion).count(), 1);
    let motion = items.iter().find(|item| item.has_motion).unwrap();
    assert_eq!(test.files(motion.identifier).await[0].0, "motion.jpg");
    // Where the clip is, for when it will be played.
    let (offset, length): (i64, i64) = sqlx::query_as(
        "SELECT motion_offset, motion_length FROM media_items WHERE motion_offset IS NOT NULL",
    )
    .fetch_one(
        &sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(test.data().join("photodyssey.sqlite3")),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        (offset.unsigned_abs(), length.unsigned_abs()),
        (still, clip.len() as u64)
    );
    assert_clean(&test.image(motion.identifier, ImageSize::Preview).await);
}

/// The gain map inside a JPEG, written beside it.
fn extract_gain_map(image: &std::path::Path, into: &std::path::Path) {
    let bytes = std::process::Command::new("exiftool")
        .args(["-b", "-MPImage2"])
        .arg(image)
        .output()
        .unwrap()
        .stdout;
    std::fs::write(into, bytes).unwrap();
}

#[tokio::test]
async fn the_gain_map_shrinks_with_the_picture() {
    let test = TestLibrary::new().await;
    sized_gain_map_image(&test.photos().join("full.jpg"), 2400, 1200, 1);
    sized_gain_map_image(&test.photos().join("quarter.jpg"), 2560, 1280, 4);
    test.index().await;

    let items = test.items().await;
    assert_eq!(items.len(), 2);
    for item in items {
        let preview = test.image(item.identifier, ImageSize::Preview).await;
        assert_eq!(dimensions(&preview), (1920, 960));
        assert!(boost(&header(&preview)) > 1.5);
        assert_clean(&preview);
        let map = test.data().join("map.jpg");
        extract_gain_map(&preview, &map);
        // A full size map stays full size, a quarter size one stays a quarter.
        let expected = if item.width == 2400 { 1920 } else { 480 };
        assert_eq!(dimensions(&map), (expected, expected / 2));
    }
}

/// How far apart two images look, on average, whatever their colour profiles.
fn colour_difference(first: &std::path::Path, second: &std::path::Path) -> f64 {
    let scratch = tempfile::TempDir::new().unwrap();
    let file = |name: &str| scratch.path().join(name).to_string_lossy().into_owned();
    for (image, imported) in [(first, "first.v"), (second, "second.v")] {
        run(
            "vips",
            [
                "icc_import",
                image.to_str().unwrap(),
                &file(imported),
                "--embedded",
            ],
        );
    }
    run(
        "vips",
        ["dE00", &file("first.v"), &file("second.v"), &file("d.v")],
    );
    // `vips` prints numbers as the locale writes them.
    let average = run("vips", ["avg", &file("d.v")]).trim().replace(',', ".");
    average.parse().unwrap()
}

#[tokio::test]
async fn profiles_of_originals_are_replaced_without_shifting_colours() {
    let test = TestLibrary::new().await;
    let scratch = tempfile::TempDir::new().unwrap();
    let plain = scratch.path().join("plain.png");
    image(&plain, 64, 48, 200);
    for profile in ["srgb", "p3"] {
        // A profile that says whose it is.
        let original = test.photos().join(format!("{profile}.jpg"));
        std::fs::create_dir_all(test.photos()).unwrap();
        run(
            "vips",
            [
                "icc_transform",
                plain.to_str().unwrap(),
                original.to_str().unwrap(),
                profile,
                "--input-profile",
                "srgb",
            ],
        );
        let icc = scratch.path().join("maker.icc");
        let mut bytes = std::process::Command::new("exiftool")
            .args(["-b", "-icc_profile"])
            .arg(&original)
            .output()
            .unwrap()
            .stdout;
        let name: Vec<u8> = "CC0".bytes().flat_map(|letter| [0, letter]).collect();
        let at = bytes
            .windows(name.len())
            .position(|window| window == name)
            .expect("a copyright to sign");
        bytes[at..at + name.len()].copy_from_slice(b"\0A\0C\0M");
        std::fs::write(&icc, bytes).unwrap();
        tag(&original, &[&format!("-icc_profile<={}", icc.display())]);
        assert!(tags(&original).contains("ACM"));
    }
    test.index().await;

    let items = test.items().await;
    assert_eq!(items.len(), 2);
    for item in items {
        let (_, places) = test.library.media_item(item.identifier).await.unwrap();
        let original = std::path::PathBuf::from(&places[0].path);
        let wide = original.ends_with("p3.jpg");
        for size in [ImageSize::Thumbnail, ImageSize::Preview, ImageSize::Full] {
            let generated = test.image(item.identifier, size).await;
            let described = tags(&generated);
            assert!(!described.contains("ACM"), "{described}");
            let expected = if wide { "sP3C" } else { "sRGB" };
            assert!(
                described
                    .lines()
                    .any(|line| line.contains("ProfileDescription") && line.ends_with(expected)),
                "{described}"
            );
            if size == ImageSize::Preview {
                let difference = colour_difference(&original, &generated);
                assert!(difference < 1.5, "{difference}");
            }
        }
    }
}
