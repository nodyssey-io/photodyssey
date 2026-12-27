//! External programs, run as child processes: never through a shell, with a time limit, and
//! killed when the future that runs them is dropped.
//!
//! No original path is ever given to them: callers pass links with names of our own, so that
//! nothing in a file name can be read as an option, a suffix or a protocol.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, BufReader};
use tokio::process::{Child, Command};

/// How much of an error output is kept.
const ERROR_OUTPUT_BYTES: usize = 2000;

#[derive(Debug, Clone)]
pub struct ToolSettings {
    pub vips: PathBuf,
    pub vipsheader: PathBuf,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub exiftool: PathBuf,
    pub timeout: Duration,
    /// Resident memory a child may use. Only enforced on Linux.
    pub memory_limit_bytes: u64,
}

impl Default for ToolSettings {
    fn default() -> Self {
        Self {
            vips: "vips".into(),
            vipsheader: "vipsheader".into(),
            ffmpeg: "ffmpeg".into(),
            ffprobe: "ffprobe".into(),
            exiftool: "exiftool".into(),
            timeout: Duration::from_mins(5),
            memory_limit_bytes: 2 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The tool refused the file.
    #[error("{tool} failed: {message}")]
    Failed { tool: &'static str, message: String },
    #[error("{0} took too long")]
    Timeout(&'static str),
    /// The tool could not run or was killed: nothing is known about the file.
    #[error("{tool}: {message}")]
    Broken { tool: &'static str, message: String },
}

#[derive(Debug, thiserror::Error)]
pub enum ToolCheckError {
    #[error("{tool} cannot be run ({path}): {reason}")]
    Unavailable {
        tool: &'static str,
        path: String,
        reason: String,
    },
    #[error("{tool} {found} is too old: version {minimum} or later is needed")]
    TooOld {
        tool: &'static str,
        found: String,
        minimum: String,
    },
    #[error("vips cannot do `{0}`: it needs a build with JPEG XL, HEIF and Ultra HDR support")]
    MissingOperation(&'static str),
}

pub(super) fn broken(tool: &'static str, error: impl std::fmt::Display) -> ToolError {
    ToolError::Broken {
        tool,
        message: error.to_string(),
    }
}

/// Resolves when the child uses more resident memory than allowed. Never, where the system
/// does not tell.
async fn exceeds_memory(identifier: Option<u32>, limit: u64) {
    let Some(identifier) = identifier.filter(|_| cfg!(target_os = "linux")) else {
        return std::future::pending().await;
    };
    let status = format!("/proc/{identifier}/status");
    loop {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let resident = tokio::fs::read_to_string(&status)
            .await
            .ok()
            .and_then(|text| {
                let line = text.lines().find(|line| line.starts_with("VmRSS:"))?;
                line.split_whitespace().nth(1)?.parse::<u64>().ok()
            });
        if resident.is_some_and(|kibibytes| kibibytes.saturating_mul(1024) > limit) {
            return;
        }
    }
}

pub(super) fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // A Control + C in the terminal must not reach the tools: they would look like they had
    // failed on their file. The server kills them itself.
    #[cfg(unix)]
    command.process_group(0);
    command
}

async fn wait(mut child: Child) -> std::io::Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>)> {
    let mut output = child.stdout.take();
    let mut errors = child.stderr.take();
    let mut output_bytes = Vec::new();
    let mut error_bytes = Vec::new();
    let read_output = async {
        match output.as_mut() {
            Some(pipe) => pipe.read_to_end(&mut output_bytes).await.map(drop),
            None => Ok(()),
        }
    };
    let read_errors = async {
        match errors.as_mut() {
            Some(pipe) => pipe.read_to_end(&mut error_bytes).await.map(drop),
            None => Ok(()),
        }
    };
    let (read, errors_read, status) = tokio::join!(read_output, read_errors, child.wait());
    read?;
    errors_read?;
    Ok((status?, output_bytes, error_bytes))
}

/// What the end of a tool means.
fn outcome(
    tool: &'static str,
    status: std::process::ExitStatus,
    errors: &[u8],
) -> Result<(), ToolError> {
    if status.success() {
        return Ok(());
    }
    let start = errors.len().saturating_sub(ERROR_OUTPUT_BYTES);
    let message = String::from_utf8_lossy(&errors[start..]).trim().to_owned();
    // Without an exit code, a signal ended it.
    if status.code().is_none() {
        Err(broken(tool, format!("was killed: {message}")))
    } else {
        Err(ToolError::Failed { tool, message })
    }
}

#[derive(Debug, Clone)]
pub struct Tools {
    pub(super) settings: ToolSettings,
}

impl Tools {
    #[must_use]
    pub fn new(settings: ToolSettings) -> Self {
        Self { settings }
    }

    /// Runs a tool in `directory` and returns its standard output.
    pub(super) async fn run(
        &self,
        tool: &'static str,
        program: &Path,
        directory: &Path,
        arguments: &[OsString],
    ) -> Result<Vec<u8>, ToolError> {
        let mut command = command(program);
        command.args(arguments).current_dir(directory);
        let child = command.spawn().map_err(|error| broken(tool, error))?;
        let identifier = child.id();
        let (status, output, errors) = tokio::select! {
            result = tokio::time::timeout(self.settings.timeout, wait(child)) => result
                .map_err(|_| ToolError::Timeout(tool))?
                .map_err(|error| broken(tool, error))?,
            () = exceeds_memory(identifier, self.settings.memory_limit_bytes) => {
                return Err(broken(tool, "used too much memory"));
            }
        };
        outcome(tool, status, &errors)?;
        Ok(output)
    }

    /// Runs a tool that may work for long, as long as it keeps writing lines: the time limit
    /// is on its silence.
    pub(super) async fn run_watched(
        &self,
        tool: &'static str,
        program: &Path,
        directory: &Path,
        arguments: &[OsString],
        on_line: &(dyn Fn(&str) + Send + Sync),
    ) -> Result<(), ToolError> {
        let mut command = command(program);
        command.args(arguments).current_dir(directory);
        let mut child = command.spawn().map_err(|error| broken(tool, error))?;
        let identifier = child.id();
        let output = child.stdout.take();
        let watch = async {
            let Some(output) = output else {
                return Ok(());
            };
            let mut lines = BufReader::new(output).lines();
            loop {
                match tokio::time::timeout(self.settings.timeout, lines.next_line()).await {
                    Err(_) => return Err(ToolError::Timeout(tool)),
                    Ok(Err(error)) => return Err(broken(tool, error)),
                    Ok(Ok(None)) => return Ok(()),
                    Ok(Ok(Some(line))) => on_line(&line),
                }
            }
        };
        // Errors are read meanwhile: a tool that has many to tell would otherwise be stuck.
        let finish = async { wait(child).await.map_err(|error| broken(tool, error)) };
        let (status, _, errors) = tokio::select! {
            result = async { tokio::try_join!(watch, finish) } => result?.1,
            () = exceeds_memory(identifier, self.settings.memory_limit_bytes) => {
                return Err(broken(tool, "used too much memory"));
            }
        };
        outcome(tool, status, &errors)
    }

    /// Checks that every tool exists, is recent enough and can read and write what is needed.
    pub async fn check(&self) -> Result<(), ToolCheckError> {
        let settings = &self.settings;
        for (tool, program, argument, prefix, minimum) in [
            ("vips", &settings.vips, "--version", "vips-", [8, 19]),
            (
                "vipsheader",
                &settings.vipsheader,
                "--version",
                "vips-",
                [8, 19],
            ),
            (
                "ffmpeg",
                &settings.ffmpeg,
                "-version",
                "ffmpeg version ",
                [6, 0],
            ),
            (
                "ffprobe",
                &settings.ffprobe,
                "-version",
                "ffprobe version ",
                [6, 0],
            ),
            ("exiftool", &settings.exiftool, "-ver", "", [12, 40]),
        ] {
            let unavailable = |reason: String| ToolCheckError::Unavailable {
                tool,
                path: program.display().to_string(),
                reason,
            };
            let output = self
                .run(tool, program, Path::new("/"), &[argument.into()])
                .await
                .map_err(|error| unavailable(error.to_string()))?;
            let text = String::from_utf8_lossy(&output);
            let found = text
                .trim()
                .strip_prefix(prefix)
                .and_then(|rest| rest.split_whitespace().next())
                .ok_or_else(|| unavailable("its version cannot be read".to_owned()))?;
            if version(found) < (minimum[0], minimum[1]) {
                return Err(ToolCheckError::TooOld {
                    tool,
                    found: found.to_owned(),
                    minimum: format!("{}.{}", minimum[0], minimum[1]),
                });
            }
        }
        let list = self
            .run("vips", &settings.vips, Path::new("/"), &["-l".into()])
            .await
            .map_err(|_| ToolCheckError::MissingOperation("-l"))?;
        let list = String::from_utf8_lossy(&list);
        for operation in ["jxlload", "heifload", "uhdrload", "uhdrsave", "CICP2scRGB"] {
            if !list.contains(operation) {
                return Err(ToolCheckError::MissingOperation(operation));
            }
        }
        Ok(())
    }
}

/// Major and minor numbers of `8.19.0`, `n7.1` or `13.68`.
fn version(text: &str) -> (u32, u32) {
    let mut numbers = text
        .trim_start_matches(|character: char| !character.is_ascii_digit())
        .split(|character: char| !character.is_ascii_digit())
        .map(|part| part.parse().unwrap_or(0));
    (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_numbers() {
        assert_eq!(version("8.19.0"), (8, 19));
        assert_eq!(version("n7.1-3"), (7, 1));
        assert!(version("8.9") < version("8.19"));
    }

    #[tokio::test]
    async fn a_missing_or_old_tool_stops_with_its_name() {
        let tools = Tools::new(ToolSettings {
            vips: "/does/not/exist".into(),
            ..ToolSettings::default()
        });
        let error = tools.check().await.unwrap_err().to_string();
        assert!(
            error.contains("vips") && error.contains("/does/not/exist"),
            "{error}"
        );

        let directory = tempfile::TempDir::new().unwrap();
        let old = directory.path().join("vips");
        std::fs::write(&old, "#!/bin/sh\necho vips-8.15.1\n").unwrap();
        let mut permissions = std::fs::metadata(&old).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&old, permissions).unwrap();
        let tools = Tools::new(ToolSettings {
            vips: old,
            ..ToolSettings::default()
        });
        let error = tools.check().await.unwrap_err().to_string();
        assert!(error.contains("too old"), "{error}");
    }

    #[tokio::test]
    async fn a_slow_tool_is_stopped() {
        let tools = Tools::new(ToolSettings {
            timeout: Duration::from_millis(100),
            ..ToolSettings::default()
        });
        let error = tools
            .run("sleep", Path::new("sleep"), Path::new("/"), &["5".into()])
            .await
            .unwrap_err();
        assert!(matches!(error, ToolError::Timeout(_)), "{error}");
    }

    #[tokio::test]
    async fn a_watched_tool_may_say_much_but_not_be_silent() {
        let tools = Tools::new(ToolSettings {
            timeout: Duration::from_secs(2),
            ..ToolSettings::default()
        });
        let run = async |script: &str| {
            let lines = std::sync::Mutex::new(Vec::new());
            let result = tools
                .run_watched(
                    "sh",
                    Path::new("sh"),
                    Path::new("/"),
                    &["-c".into(), script.into()],
                    &|line| lines.lock().unwrap().push(line.to_owned()),
                )
                .await;
            (result, lines.into_inner().unwrap())
        };
        let (result, lines) =
            run("echo one; head -c 300000 /dev/zero | tr '\\0' x >&2; echo two").await;
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(lines, ["one", "two"]);
        let (result, _) = run("sleep 20").await;
        assert!(matches!(result, Err(ToolError::Timeout(_))), "{result:?}");
    }
}
