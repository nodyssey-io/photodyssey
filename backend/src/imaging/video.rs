//! The version of a video that browsers play: 1080p H.264 with AAC sound, without metadata.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::render::{Transfer, arguments, unusable};
use super::{Renderer, ToolError, VideoFacts, Workspace};

const LONGEST_SIDE: u32 = 1920;
const SHORTEST_SIDE: u32 = 1080;
/// More frames in a second only make the file heavier.
const FRAME_RATE: &str = "60";
const SOFTWARE_ENCODER: &str = "libx264";
const HARDWARE_ENCODER: &str = "h264_videotoolbox";

/// Steps of the conversion table on each axis.
const TABLE_SIDE: u16 = 33;
/// The luminance of standard white in a high dynamic range video (ITU-R BT.2408).
const STANDARD_WHITE: f64 = 203.0;
const PEAK: f64 = 1000.0;
/// Where highlights start to be compressed, standard white being 1.
const KNEE: f64 = 0.7;

/// Fits upright dimensions in 1080p, held either way, never enlarged. H.264 wants even sides.
fn fitted(width: u32, height: u32) -> (u32, u32) {
    let (longest, shortest) = (width.max(height).max(1), width.min(height).max(1));
    let scale = (f64::from(LONGEST_SIDE) / f64::from(longest))
        .min(f64::from(SHORTEST_SIDE) / f64::from(shortest))
        .min(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // At most 1920.
    let even = |side: u32| ((f64::from(side) * scale / 2.0).round() as u32 * 2).max(2);
    (even(width), even(height))
}

/// Linear light of a pixel, 1 being standard white.
fn linear(transfer: Transfer, pixel: [f64; 3]) -> [f64; 3] {
    match transfer {
        Transfer::PerceptualQuantizer => pixel.map(|value| {
            let power = value.powf(1.0 / 78.84375);
            let ratio = (power - 0.835_937_5).max(0.0) / (18.851_562_5 - 18.6875 * power);
            10_000.0 * ratio.powf(1.0 / 0.159_301_757_812_5) / STANDARD_WHITE
        }),
        Transfer::HybridLogGamma => {
            let scene = pixel.map(|value| {
                if value <= 0.5 {
                    value * value / 3.0
                } else {
                    (((value - 0.559_910_73) / 0.178_832_77).exp() + 0.284_668_92) / 12.0
                }
            });
            let luminance = 0.2627 * scene[0] + 0.678 * scene[1] + 0.0593 * scene[2];
            scene.map(|value| value * luminance.powf(0.2) * PEAK / STANDARD_WHITE)
        }
    }
}

/// Keeps what is below the knee and brings the peak down to 1.
fn compressed(value: f64) -> f64 {
    if value <= KNEE {
        return value;
    }
    let above = |value: f64| (value - KNEE) / (1.0 - KNEE);
    let (excess, most) = (above(value), above(PEAK / STANDARD_WHITE));
    (KNEE + (1.0 - KNEE) * excess / (excess + 1.0) * (most + 1.0) / most).min(1.0)
}

/// From BT.2020 pixels in a high dynamic range to ordinary BT.709 ones.
fn standard(transfer: Transfer, pixel: [f64; 3]) -> [f64; 3] {
    let light = linear(transfer, pixel);
    let highest = light[0].max(light[1]).max(light[2]);
    let scale = if highest > 0.0 {
        compressed(highest) / highest
    } else {
        0.0
    };
    let [red, green, blue] = light.map(|value| value * scale);
    [
        1.6605 * red - 0.5876 * green - 0.0728 * blue,
        -0.1246 * red + 1.1329 * green - 0.0083 * blue,
        -0.0182 * red - 0.1006 * green + 1.1187 * blue,
    ]
    .map(|value| value.clamp(0.0, 1.0).powf(1.0 / 2.2))
}

/// The conversion as a `.cube` file. Not every build of `ffmpeg` can do it by itself, and
/// ignoring it gives washed-out colours.
fn conversion_table(transfer: Transfer) -> String {
    let mut table = format!("LUT_3D_SIZE {TABLE_SIDE}\n");
    let step = |index: u16| f64::from(index) / f64::from(TABLE_SIDE - 1);
    for blue in 0..TABLE_SIDE {
        for green in 0..TABLE_SIDE {
            for red in 0..TABLE_SIDE {
                let [red, green, blue] = standard(transfer, [step(red), step(green), step(blue)]);
                let _ = writeln!(table, "{red:.6} {green:.6} {blue:.6}");
            }
        }
    }
    table
}

/// The time reached, in a line `ffmpeg` writes about its progress.
fn percentage(line: &str, duration_seconds: Option<f64>) -> Option<u8> {
    let microseconds: f64 = line.strip_prefix("out_time_us=")?.trim().parse().ok()?;
    let duration = duration_seconds.filter(|seconds| *seconds > 0.0)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Between 0 and 99.
    Some((microseconds / duration / 10_000.0).clamp(0.0, 99.0) as u8)
}

impl Renderer {
    /// The hardware encoder if it works on this machine, tried once.
    async fn encoder(&self, workspace: &Workspace) -> &'static str {
        *self
            .encoder
            .get_or_init(|| async {
                let trial = self
                    .tools
                    .run(
                        "ffmpeg",
                        &self.tools.settings.ffmpeg,
                        workspace.path(),
                        &arguments([
                            &"-nostdin",
                            &"-v",
                            &"error",
                            &"-f",
                            &"lavfi",
                            &"-i",
                            &"color=size=640x480:duration=0.2",
                            &"-c:v",
                            &HARDWARE_ENCODER,
                            &"-f",
                            &"null",
                            &"-",
                        ]),
                    )
                    .await;
                let encoder = if trial.is_ok() {
                    HARDWARE_ENCODER
                } else {
                    SOFTWARE_ENCODER
                };
                tracing::info!(encoder, "video encoder chosen");
                encoder
            })
            .await
    }

    /// Converts the video reachable at `input`, a name of our own.
    pub async fn convert_video(
        &self,
        workspace: &Workspace,
        input: &Path,
        facts: &VideoFacts,
        progress: &(dyn Fn(u8) + Send + Sync),
    ) -> Result<PathBuf, ToolError> {
        let encoder = self.encoder(workspace).await;
        let result = self
            .encode(workspace, input, facts, encoder, progress)
            .await;
        match result {
            // Hardware has limits of its own, in dimensions or in sessions at once.
            Err(error) if encoder != SOFTWARE_ENCODER => {
                tracing::warn!(%error, "hardware conversion failed, trying without");
                self.encode(workspace, input, facts, SOFTWARE_ENCODER, progress)
                    .await
            }
            result => result,
        }
    }

    async fn encode(
        &self,
        workspace: &Workspace,
        input: &Path,
        facts: &VideoFacts,
        encoder: &'static str,
        progress: &(dyn Fn(u8) + Send + Sync),
    ) -> Result<PathBuf, ToolError> {
        let (width, height) = fitted(facts.width, facts.height);
        let filter = if let Some(transfer) = facts.transfer {
            tokio::fs::write(workspace.file("standard.cube"), conversion_table(transfer))
                .await
                .map_err(|error| super::tools::broken("storage", error))?;
            format!(
                "scale=w={width}:h={height}:in_color_matrix=bt2020,format=gbrp10le,\
                 lut3d=file=standard.cube,scale=out_color_matrix=bt709:out_range=tv,\
                 format=yuv420p,setsar=1,setparams=range=tv:color_primaries=bt709:\
                 color_trc=bt709:colorspace=bt709"
            )
        } else {
            format!("scale=w={width}:h={height}:out_range=tv,format=yuv420p,setsar=1")
        };
        // About 6 Mbit/s in 1080p.
        let rate = (u64::from(width) * u64::from(height) * 3).max(400_000);
        let quality = if encoder == SOFTWARE_ENCODER {
            ["-crf", "23", "-preset", "veryfast"].map(str::to_owned)
        } else {
            ["-b:v", &rate.to_string(), "-allow_sw", "0"].map(str::to_owned)
        };
        let output = workspace.file("video.mp4");
        let url = |path: &Path| {
            let mut url = std::ffi::OsString::from("file:");
            url.push(path);
            url
        };
        let mut all = arguments([
            &"-nostdin",
            &"-v",
            &"error",
            &"-nostats",
            &"-progress",
            &"pipe:1",
            &"-protocol_whitelist",
            &"file",
            &"-i",
            &url(input),
            // The first real video stream, not a cover, and the first sound if there is one.
            &"-map",
            &"0:V:0",
            &"-map",
            &"0:a:0?",
            &"-map_metadata",
            &"-1",
            &"-map_chapters",
            &"-1",
            &"-vf",
            &filter,
            &"-fpsmax",
            &FRAME_RATE,
            &"-c:v",
            &encoder,
        ]);
        all.extend(quality.map(Into::into));
        all.extend(arguments([
            &"-maxrate",
            &(rate * 3 / 2).to_string(),
            &"-bufsize",
            &(rate * 3).to_string(),
            &"-c:a",
            &"aac",
            &"-b:a",
            &"160k",
            &"-ac",
            &"2",
            &"-fflags",
            &"+bitexact",
            &"-flags:v",
            &"+bitexact",
            &"-flags:a",
            &"+bitexact",
            &"-write_tmcd",
            &"0",
            // Playing starts before the end of the file has arrived.
            &"-movflags",
            &"+faststart",
            &"-f",
            &"mp4",
            &"-y",
            &url(&output),
        ]));
        self.tools
            .run_watched(
                "ffmpeg",
                &self.tools.settings.ffmpeg,
                workspace.path(),
                &all,
                &|line| {
                    if let Some(percentage) = percentage(line, facts.duration_seconds) {
                        progress(percentage);
                    }
                },
            )
            .await?;
        if output.is_file() {
            Ok(output)
        } else {
            Err(unusable("ffmpeg", "no video was written"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_fit_in_1080p_either_way() {
        assert_eq!(fitted(3840, 2160), (1920, 1080));
        assert_eq!(fitted(2160, 3840), (1080, 1920));
        assert_eq!(fitted(4000, 3000), (1440, 1080));
        assert_eq!(fitted(641, 359), (642, 360));
        assert_eq!(fitted(1, 1), (2, 2));
    }

    #[test]
    fn high_dynamic_range_becomes_ordinary() {
        for transfer in [Transfer::PerceptualQuantizer, Transfer::HybridLogGamma] {
            let grey = |value: f64| standard(transfer, [value; 3])[1];
            assert!(grey(0.0) < 0.01, "{transfer:?}");
            // Standard white stays bright, and leaves room for the highlights.
            let white = if transfer == Transfer::HybridLogGamma {
                0.75
            } else {
                0.58
            };
            assert!((0.88..0.98).contains(&grey(white)), "{}", grey(white));
            assert!(grey(1.0) > 0.99, "{transfer:?}");
        }
        assert_eq!(
            conversion_table(Transfer::HybridLogGamma).lines().count(),
            1 + 33 * 33 * 33
        );
    }

    #[test]
    fn progress_is_read() {
        assert_eq!(percentage("out_time_us=2500000", Some(10.0)), Some(25));
        assert_eq!(percentage("out_time_us=N/A", Some(10.0)), None);
        assert_eq!(percentage("frame=12", Some(10.0)), None);
        assert_eq!(percentage("out_time_us=99000000", Some(10.0)), Some(99));
    }
}
