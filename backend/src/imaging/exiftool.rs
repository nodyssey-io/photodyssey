//! `ExifTool` kept running: starting it costs more than reading a file.

use std::path::Path;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Mutex;

use super::tools::{broken, command};
use super::{ToolError, Tools};

const TOOL: &str = "exiftool";

struct Running {
    /// Killed when dropped.
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    sequence: u64,
}

#[derive(Clone)]
pub struct ExifTool {
    tools: Tools,
    running: Arc<Mutex<Option<Running>>>,
}

impl ExifTool {
    #[must_use]
    pub fn new(tools: Tools) -> Self {
        Self {
            tools,
            running: Arc::new(Mutex::new(None)),
        }
    }

    fn start(&self) -> Result<Running, ToolError> {
        let mut command = command(&self.tools.settings.exiftool);
        command
            .args(["-stay_open", "True", "-@", "-"])
            .stdin(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        let mut child = command.spawn().map_err(|error| broken(TOOL, error))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(broken(TOOL, "has no pipes"));
        };
        Ok(Running {
            child,
            input,
            output: BufReader::new(output),
            sequence: 0,
        })
    }

    /// The metadata of a file as a JSON object, with group names in the keys. `path` must be a
    /// name of our own, since arguments are separated by line breaks.
    pub async fn read(&self, path: &Path) -> Result<serde_json::Value, ToolError> {
        let path = path
            .to_str()
            .filter(|path| path.starts_with('/') && !path.contains('\n'))
            .ok_or_else(|| broken(TOOL, "the path of the data directory cannot be passed on"))?;
        let mut slot = self.running.lock().await;
        // Taken out of the slot while it works: interrupted, it is dropped and so killed.
        let alive = slot.take().and_then(|mut running| {
            matches!(running.child.try_wait(), Ok(None)).then_some(running)
        });
        let mut running = match alive {
            Some(running) => running,
            None => self.start()?,
        };
        let output =
            tokio::time::timeout(self.tools.settings.timeout, exchange(&mut running, path))
                .await
                .map_err(|_| ToolError::Timeout(TOOL))?
                .map_err(|error| broken(TOOL, error))?;
        *slot = Some(running);
        serde_json::from_slice::<Vec<serde_json::Value>>(&output)
            .ok()
            .and_then(|mut entries| entries.pop())
            .ok_or_else(|| ToolError::Failed {
                tool: TOOL,
                message: "no metadata".to_owned(),
            })
    }

    #[cfg(test)]
    async fn kill(&self) {
        if let Some(running) = self.running.lock().await.as_mut() {
            running.child.kill().await.unwrap();
        }
    }
}

async fn exchange(running: &mut Running, path: &str) -> std::io::Result<Vec<u8>> {
    running.sequence += 1;
    let sequence = running.sequence;
    let request = format!(
        "-json\n-G1\n-struct\n-api\nlargefilesupport=1\n-api\nCoordFormat=%+.8f\n\
         -charset\nfilename=utf8\n-x\nSystem:all\n{path}\n-execute{sequence}\n"
    );
    running.input.write_all(request.as_bytes()).await?;
    running.input.flush().await?;
    let ready = format!("{{ready{sequence}}}");
    let mut output = Vec::new();
    loop {
        let start = output.len();
        if running.output.read_until(b'\n', &mut output).await? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        if output[start..].trim_ascii_end() == ready.as_bytes() {
            output.truncate(start);
            return Ok(output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ToolSettings;
    use super::*;

    #[tokio::test]
    async fn it_is_restarted_when_it_died() {
        let directory = tempfile::TempDir::new().unwrap();
        let file = directory.path().join("notes.txt");
        std::fs::write(&file, "text").unwrap();
        let exiftool = ExifTool::new(Tools::new(ToolSettings::default()));
        let first = exiftool.read(&file).await.unwrap();
        assert_eq!(first["File:FileType"], "TXT");
        exiftool.kill().await;
        let second = exiftool.read(&file).await.unwrap();
        assert_eq!(second["File:FileType"], "TXT");
    }
}
