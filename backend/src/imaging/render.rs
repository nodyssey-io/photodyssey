//! Viewing copies of photos and video posters (sections 7.4 and 7.5 of the architecture).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::OnceCell;

use super::gain_map;
use super::profile::OutputProfile;
use super::{ImageSize, ToolError, Tools, Workspace};

/// Longest side of the image a placeholder is computed from.
const PLACEHOLDER_PIXELS: u32 = 100;

/// H.273 transfer characteristics that carry high dynamic range.
const PERCEPTUAL_QUANTIZER: u32 = 16;
const HYBRID_LOG_GAMMA: u32 = 18;

/// How a video in a high dynamic range encodes light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Transfer {
    PerceptualQuantizer,
    HybridLogGamma,
}

impl Transfer {
    fn name(self) -> &'static str {
        match self {
            Self::PerceptualQuantizer => "pq",
            Self::HybridLogGamma => "hlg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Standard(OutputProfile),
    /// A JPEG with a gain map, whose base image gets this profile.
    GainMap(OutputProfile),
    /// Pixels in PQ or HLG, which need an explicit conversion.
    Transfer {
        primaries: &'static str,
        transfer: &'static str,
    },
}

/// An image ready to be rendered, known from its header.
#[derive(Debug, Clone)]
pub struct Picture {
    input: PathBuf,
    /// Upright.
    pub width: u32,
    pub height: u32,
    orientation: u32,
    encoding: Encoding,
}

impl Picture {
    #[must_use]
    pub fn high_dynamic_range(&self) -> bool {
        !matches!(self.encoding, Encoding::Standard(_))
    }
}

/// What `ffprobe` says about a video.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFacts {
    /// Upright, with square pixels.
    pub width: u32,
    pub height: u32,
    pub duration_seconds: Option<f64>,
    pub(super) transfer: Option<Transfer>,
    primaries: &'static str,
}

/// The `vips` name of H.273 colour primaries.
fn primaries_name(code: u32) -> &'static str {
    match code {
        4 => "bt470m",
        5 => "bt470bg",
        6 => "bt601",
        7 => "smpte240",
        8 => "generic-film",
        9 => "bt2020",
        10 => "smpte428",
        11 => "dci-p3",
        12 => "display-p3",
        22 => "ebu3213",
        _ => "bt709",
    }
}

fn transfer_name(code: u32) -> Option<&'static str> {
    match code {
        PERCEPTUAL_QUANTIZER => Some("pq"),
        HYBRID_LOG_GAMMA => Some("hlg"),
        _ => None,
    }
}

fn parse_header(input: PathBuf, header: &str, profile: OutputProfile) -> Option<Picture> {
    let field = |name: &str| {
        header.lines().find_map(|line| {
            line.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(": "))
        })
    };
    let number = |name: &str| field(name).and_then(|value| value.trim().parse::<u32>().ok());
    let (width, height) = (number("width")?, number("height")?);
    let orientation = number("orientation").unwrap_or(1);
    let (width, height) = if (5..=8).contains(&orientation) {
        (height, width)
    } else {
        (width, height)
    };
    let transfer = number("cicp-transfer-characteristics").and_then(transfer_name);
    let encoding = if field("gainmap-data").is_some() {
        Encoding::GainMap(profile)
    } else if let Some(transfer) = transfer {
        Encoding::Transfer {
            primaries: primaries_name(number("cicp-colour-primaries").unwrap_or(1)),
            transfer,
        }
    } else {
        Encoding::Standard(profile)
    };
    Some(Picture {
        input,
        width,
        height,
        orientation,
        encoding,
    })
}

fn parse_probe(probe: &Value) -> Option<VideoFacts> {
    let stream = probe["streams"].as_array()?.iter().find(|stream| {
        stream["codec_type"] == "video" && stream["disposition"]["attached_pic"] != 1
    })?;
    let side = |name: &str| u32::try_from(stream[name].as_u64()?).ok();
    let (mut width, height) = (side("width")?, side("height")?);
    if let Some((horizontal, vertical)) = stream["sample_aspect_ratio"]
        .as_str()
        .and_then(|ratio| ratio.split_once(':'))
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?)))
        .filter(|(a, b)| *a > 0 && *b > 0)
    {
        width = u32::try_from(u64::from(width) * horizontal / vertical).ok()?;
    }
    let rotation = stream["side_data_list"]
        .as_array()
        .and_then(|list| list.iter().find_map(|data| data["rotation"].as_i64()))
        .unwrap_or(0);
    let turned = rotation.rem_euclid(180) == 90;
    let (width, height) = if turned {
        (height, width)
    } else {
        (width, height)
    };
    let duration_seconds = probe["format"]["duration"]
        .as_str()
        .or_else(|| stream["duration"].as_str())
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
    let transfer = match stream["color_transfer"].as_str() {
        Some("smpte2084") => Some(Transfer::PerceptualQuantizer),
        Some("arib-std-b67") => Some(Transfer::HybridLogGamma),
        _ => None,
    };
    let primaries = match stream["color_primaries"].as_str() {
        Some("smpte432") => "display-p3",
        Some("bt709") => "bt709",
        _ => "bt2020",
    };
    Some(VideoFacts {
        width,
        height,
        duration_seconds,
        transfer,
        primaries,
    })
}

#[derive(Debug, Clone)]
pub struct Renderer {
    pub(super) tools: Tools,
    /// The video encoder of this machine, once known.
    pub(super) encoder: Arc<OnceCell<&'static str>>,
}

pub(super) fn arguments<const N: usize>(values: [&dyn AsRef<std::ffi::OsStr>; N]) -> Vec<OsString> {
    values
        .iter()
        .map(|value| value.as_ref().to_os_string())
        .collect()
}

pub(super) fn unusable(tool: &'static str, message: &str) -> ToolError {
    ToolError::Failed {
        tool,
        message: message.to_owned(),
    }
}

impl Renderer {
    #[must_use]
    pub fn new(tools: Tools) -> Self {
        Self {
            tools,
            encoder: Arc::default(),
        }
    }

    async fn vips(&self, workspace: &Workspace, arguments: &[OsString]) -> Result<(), ToolError> {
        self.tools
            .run(
                "vips",
                &self.tools.settings.vips,
                workspace.path(),
                arguments,
            )
            .await?;
        Ok(())
    }

    /// Reads the header of an image reachable at `input`, a name of our own.
    pub async fn open(&self, workspace: &Workspace, input: PathBuf) -> Result<Picture, ToolError> {
        let header = self
            .tools
            .run(
                "vipsheader",
                &self.tools.settings.vipsheader,
                workspace.path(),
                &arguments([&"-a", &input]),
            )
            .await?;
        let header = String::from_utf8_lossy(&header);
        let profile = if header.contains("\nicc-profile-data: ") {
            let encoded = self
                .tools
                .run(
                    "vipsheader",
                    &self.tools.settings.vipsheader,
                    workspace.path(),
                    &arguments([&"-f", &"icc-profile-data", &input]),
                )
                .await?;
            let profile = gain_map::decode(&encoded)
                .ok_or_else(|| unusable("vipsheader", "unreadable colour profile"))?;
            OutputProfile::for_source(&profile)
        } else {
            OutputProfile::Srgb
        };
        parse_header(input, &header, profile).ok_or_else(|| unusable("vipsheader", "no dimensions"))
    }

    pub async fn probe_video(
        &self,
        workspace: &Workspace,
        input: &Path,
    ) -> Result<VideoFacts, ToolError> {
        let mut url = OsString::from("file:");
        url.push(input);
        let output = self
            .tools
            .run(
                "ffprobe",
                &self.tools.settings.ffprobe,
                workspace.path(),
                &arguments([
                    &"-v",
                    &"error",
                    &"-protocol_whitelist",
                    &"file",
                    &"-print_format",
                    &"json",
                    &"-show_streams",
                    &"-show_format",
                    &url,
                ]),
            )
            .await?;
        serde_json::from_slice(&output)
            .ok()
            .as_ref()
            .and_then(parse_probe)
            .ok_or_else(|| unusable("ffprobe", "no video stream"))
    }

    /// The frame at one second, or the first one of a shorter video, upright.
    pub async fn poster(
        &self,
        workspace: &Workspace,
        input: &Path,
        facts: &VideoFacts,
    ) -> Result<Picture, ToolError> {
        let mut url = OsString::from("file:");
        url.push(input);
        let poster = workspace.file("poster.png");
        let mut target = OsString::from("file:");
        target.push(&poster);
        let start = if facts.duration_seconds.is_some_and(|seconds| seconds > 1.0) {
            "1"
        } else {
            "0"
        };
        let filter = if facts.transfer.is_some() {
            "scale=w=trunc(iw*sar):h=ih:in_color_matrix=bt2020:out_range=full"
        } else {
            "scale=w=trunc(iw*sar):h=ih"
        };
        let format = if facts.transfer.is_some() {
            "rgb48be"
        } else {
            "rgb24"
        };
        for start in [start, "0"] {
            self.tools
                .run(
                    "ffmpeg",
                    &self.tools.settings.ffmpeg,
                    workspace.path(),
                    &arguments([
                        &"-nostdin",
                        &"-v",
                        &"error",
                        &"-protocol_whitelist",
                        &"file",
                        &"-ss",
                        &start,
                        &"-i",
                        &url,
                        &"-frames:v",
                        &"1",
                        &"-vf",
                        &filter,
                        &"-pix_fmt",
                        &format,
                        &"-update",
                        &"1",
                        &"-y",
                        &target,
                    ]),
                )
                .await?;
            if poster.is_file() {
                break;
            }
        }
        if !poster.is_file() {
            return Err(unusable("ffmpeg", "no frame could be read"));
        }
        let mut picture = self.open(workspace, poster).await?;
        if let Some(transfer) = facts.transfer.map(Transfer::name) {
            picture.encoding = Encoding::Transfer {
                primaries: facts.primaries,
                transfer,
            };
        }
        Ok(picture)
    }

    /// Writes the preview or full size of a picture: a JPEG without metadata, never enlarged,
    /// with a gain map if the picture has a high dynamic range.
    pub async fn render(
        &self,
        workspace: &Workspace,
        picture: &Picture,
        size: ImageSize,
    ) -> Result<PathBuf, ToolError> {
        let pixels = size.pixels().to_string();
        let output = workspace.file(&format!("{pixels}.jpg"));
        let resized = workspace.file("resized.v");
        match picture.encoding {
            Encoding::Standard(profile) => {
                let mut target = output.clone().into_os_string();
                target.push("[Q=80,interlace,keep=icc,background=255]");
                self.vips(
                    workspace,
                    &arguments([
                        &"thumbnail",
                        &picture.input,
                        &target,
                        &pixels,
                        &"--height",
                        &pixels,
                        &"--size",
                        &"down",
                        &"--fail-on",
                        &"truncated",
                        &"--output-profile",
                        &profile.name(),
                    ]),
                )
                .await?;
            }
            Encoding::GainMap(profile) if picture.orientation == 1 => {
                self.vips(
                    workspace,
                    &arguments([
                        &"thumbnail",
                        &picture.input,
                        &resized,
                        &pixels,
                        &"--height",
                        &pixels,
                        &"--size",
                        &"down",
                        &"--fail-on",
                        &"truncated",
                        &"--output-profile",
                        &profile.name(),
                    ]),
                )
                .await?;
                self.reduce_gain_map(workspace, picture, &resized, size)
                    .await?;
                self.save_with_gain_map(workspace, &resized, &output, "icc:gainmap")
                    .await?;
            }
            // `vips` rotates the base image of a gain map JPEG but not its map, so a
            // turned one is rebuilt from its high dynamic range pixels.
            Encoding::GainMap(_) => {
                let linear = workspace.file("linear.v");
                self.vips(
                    workspace,
                    &arguments([&"uhdr2scRGB", &picture.input, &linear]),
                )
                .await?;
                // Saving in another format is what forgets the old map.
                let without_map = workspace.file("linear.tif");
                self.vips(
                    workspace,
                    &arguments([&"tiffsave", &linear, &without_map, &"--keep", &"none"]),
                )
                .await?;
                self.save_linear(workspace, picture, &without_map, size, &output)
                    .await?;
            }
            Encoding::Transfer {
                primaries,
                transfer,
            } => {
                let linear = workspace.file("linear.v");
                self.vips(
                    workspace,
                    &arguments([
                        &"CICP2scRGB",
                        &picture.input,
                        &linear,
                        &"--colour-primaries",
                        &primaries,
                        &"--transfer-characteristics",
                        &transfer,
                        &"--matrix-coefficients",
                        &"rgb",
                    ]),
                )
                .await?;
                self.save_linear(workspace, picture, &linear, size, &output)
                    .await?;
            }
        }
        Ok(output)
    }

    /// Reduces the gain map of a resized image by the same factor, which `vips` does not do.
    /// The map is encoded again even at full size: it is a JPEG inside the JPEG, and would
    /// otherwise carry its metadata into the generated image.
    async fn reduce_gain_map(
        &self,
        workspace: &Workspace,
        picture: &Picture,
        resized: &Path,
        size: ImageSize,
    ) -> Result<(), ToolError> {
        let failed = |error: std::io::Error| super::tools::broken("vips", error);
        let map = workspace.file("map.jpg");
        let image = tokio::fs::read(resized).await.map_err(failed)?;
        let bytes =
            gain_map::extract(&image).ok_or_else(|| unusable("vips", "no gain map to reduce"))?;
        tokio::fs::write(&map, bytes).await.map_err(failed)?;
        let longest = picture.width.max(picture.height);
        let scale = (f64::from(size.pixels()) / f64::from(longest)).min(1.0);
        let reduced = workspace.file("reduced-map.jpg");
        let mut target = reduced.clone().into_os_string();
        // A high quality, since saving the whole image reads it once more.
        target.push("[Q=90,keep=none]");
        self.vips(
            workspace,
            &arguments([&"resize", &map, &target, &scale.to_string()]),
        )
        .await?;
        let reduced = tokio::fs::read(&reduced).await.map_err(failed)?;
        let replaced = gain_map::replace(&image, &reduced)
            .ok_or_else(|| unusable("vips", "no gain map to replace"))?;
        tokio::fs::write(resized, replaced).await.map_err(failed)
    }

    /// Turns linear high dynamic range pixels upright, reduces and saves them.
    async fn save_linear(
        &self,
        workspace: &Workspace,
        picture: &Picture,
        linear: &Path,
        size: ImageSize,
        output: &Path,
    ) -> Result<(), ToolError> {
        let mut linear = linear.to_path_buf();
        if picture.orientation != 1 {
            let upright = workspace.file("upright.v");
            self.vips(workspace, &arguments([&"autorot", &linear, &upright]))
                .await?;
            linear = upright;
        }
        // Not `thumbnail_image`, which brings some inputs back to a standard range.
        let longest = picture.width.max(picture.height);
        let scale = (f64::from(size.pixels()) / f64::from(longest)).min(1.0);
        let resized = workspace.file("resized.v");
        self.vips(
            workspace,
            &arguments([&"resize", &linear, &resized, &scale.to_string()]),
        )
        .await?;
        self.save_with_gain_map(workspace, &resized, output, "gainmap")
            .await
    }

    async fn save_with_gain_map(
        &self,
        workspace: &Workspace,
        input: &Path,
        output: &Path,
        keep: &str,
    ) -> Result<(), ToolError> {
        self.vips(
            workspace,
            &arguments([
                &"uhdrsave",
                &input,
                &output,
                &"--Q",
                &"80",
                &"--interlace",
                &"--keep",
                &keep,
            ]),
        )
        .await
    }

    async fn reduce(
        &self,
        workspace: &Workspace,
        input: &Path,
        output: &Path,
        options: &str,
        pixels: u32,
    ) -> Result<(), ToolError> {
        let mut target = output.as_os_str().to_os_string();
        target.push(options);
        let pixels = pixels.to_string();
        self.vips(
            workspace,
            &arguments([
                &"thumbnail",
                &input,
                &target,
                &pixels,
                &"--height",
                &pixels,
                &"--size",
                &"down",
            ]),
        )
        .await
    }

    /// A standard JPEG, made from the preview: its base image already looks right.
    pub async fn thumbnail(
        &self,
        workspace: &Workspace,
        preview: &Path,
    ) -> Result<PathBuf, ToolError> {
        let output = workspace.file("400.jpg");
        self.reduce(
            workspace,
            preview,
            &output,
            "[Q=80,interlace,keep=icc]",
            ImageSize::Thumbnail.pixels(),
        )
        .await?;
        Ok(output)
    }

    /// The `ThumbHash` of an image.
    pub async fn placeholder(
        &self,
        workspace: &Workspace,
        thumbnail: &Path,
    ) -> Result<Vec<u8>, ToolError> {
        let output = workspace.file("placeholder.ppm");
        self.reduce(workspace, thumbnail, &output, "", PLACEHOLDER_PIXELS)
            .await?;
        let bytes = std::fs::read(&output).map_err(|error| super::tools::broken("vips", error))?;
        let (width, height, pixels) =
            parse_portable_map(&bytes).ok_or_else(|| unusable("vips", "unreadable pixels"))?;
        Ok(thumbhash::rgba_to_thumb_hash(width, height, &pixels))
    }
}

/// Width, height and RGBA pixels of a binary 8-bit PGM or PPM image.
fn parse_portable_map(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut position = 0;
    let mut token = || {
        loop {
            while bytes.get(position)?.is_ascii_whitespace() {
                position += 1;
            }
            if bytes[position] != b'#' {
                break;
            }
            while *bytes.get(position)? != b'\n' {
                position += 1;
            }
        }
        let start = position;
        while !bytes.get(position)?.is_ascii_whitespace() {
            position += 1;
        }
        std::str::from_utf8(&bytes[start..position]).ok()
    };
    let channels = match token()? {
        "P5" => 1,
        "P6" => 3,
        _ => return None,
    };
    let width: usize = token()?.parse().ok()?;
    let height: usize = token()?.parse().ok()?;
    if token()? != "255" || width == 0 || height == 0 || width > 100 || height > 100 {
        return None;
    }
    // One separator follows the last number.
    let data = bytes.get(position + 1..position + 1 + width * height * channels)?;
    let pixels = data
        .chunks_exact(channels)
        .flat_map(|pixel| {
            let grey = pixel.len() == 1;
            [
                pixel[0],
                pixel[usize::from(!grey)],
                pixel[if grey { 0 } else { 2 }],
                255,
            ]
        })
        .collect();
    Some((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn headers_give_upright_dimensions_and_the_encoding() {
        let parse = |text: &str| parse_header("/in".into(), text, OutputProfile::Srgb).unwrap();
        let turned = parse("width: 4000\nheight: 3000\norientation: 6\ninterpretation: srgb\n");
        assert_eq!((turned.width, turned.height), (3000, 4000));
        assert!(!turned.high_dynamic_range());
        let quantized = parse(
            "width: 2\nheight: 1\ncicp-colour-primaries: 9\ncicp-transfer-characteristics: 16\n",
        );
        assert_eq!(
            quantized.encoding,
            Encoding::Transfer {
                primaries: "bt2020",
                transfer: "pq"
            }
        );
        let gain = parse("width: 2\nheight: 1\ngainmap-data: 12 bytes of binary data\n");
        assert!(gain.high_dynamic_range());
        let print = parse("width: 2\nheight: 1\ninterpretation: cmyk\n");
        assert_eq!(print.encoding, Encoding::Standard(OutputProfile::Srgb));
    }

    #[test]
    fn a_rotated_video_is_measured_upright() {
        let facts = parse_probe(&json!({
            "streams": [{ "codec_type": "video", "width": 1920, "height": 1080,
                          "side_data_list": [{ "rotation": -90 }] }],
            "format": { "duration": "6.5" }
        }))
        .unwrap();
        assert_eq!((facts.width, facts.height), (1080, 1920));
        assert_eq!(facts.duration_seconds, Some(6.5));
    }

    #[test]
    fn portable_maps_are_read() {
        let (width, height, pixels) = parse_portable_map(b"P6\n2 1\n255\nabcdef").unwrap();
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, [b'a', b'b', b'c', 255, b'd', b'e', b'f', 255]);
        let (_, _, grey) = parse_portable_map(b"P5\n1 1\n255\ng").unwrap();
        assert_eq!(grey, [b'g', b'g', b'g', 255]);
    }
}
