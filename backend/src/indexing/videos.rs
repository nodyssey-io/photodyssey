//! Videos converted on demand. Whoever waits asks again regularly for the progress.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{Format, Indexer, locked, process};
use crate::imaging::ToolError;

const CONVERSIONS_AT_ONCE: usize = 2;
/// A conversion that has not started and that nobody asked about for this long is given up.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long a failure is remembered before another attempt.
const FAILURE_MEMORY: Duration = Duration::from_mins(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoState {
    /// Waiting or being converted.
    Preparing {
        percentage: u8,
    },
    Ready,
    Failed,
}

#[derive(Debug)]
enum Conversion {
    Underway { percentage: u8, asked_at: Instant },
    Failed(Instant),
}

#[derive(Debug)]
pub(super) struct Videos {
    conversions: Mutex<HashMap<Vec<u8>, Conversion>>,
    permits: tokio::sync::Semaphore,
}

impl Default for Videos {
    fn default() -> Self {
        Self {
            conversions: Mutex::default(),
            permits: tokio::sync::Semaphore::new(CONVERSIONS_AT_ONCE),
        }
    }
}

impl Indexer {
    /// Says where the conversion of a video is, and starts it if needed.
    #[must_use]
    pub fn prepare_video(
        &self,
        content_hash: &[u8],
        original: PathBuf,
        format: Format,
    ) -> VideoState {
        let mut conversions = locked(&self.inner.videos.conversions);
        conversions.retain(|_, conversion| {
            !matches!(conversion, Conversion::Failed(at) if at.elapsed() > FAILURE_MEMORY)
        });
        match conversions.get_mut(content_hash) {
            Some(Conversion::Underway {
                percentage,
                asked_at,
            }) => {
                *asked_at = Instant::now();
                return VideoState::Preparing {
                    percentage: *percentage,
                };
            }
            Some(Conversion::Failed(_)) => return VideoState::Failed,
            None => {}
        }
        conversions.insert(
            content_hash.to_vec(),
            Conversion::Underway {
                percentage: 0,
                asked_at: Instant::now(),
            },
        );
        drop(conversions);
        let indexer = self.clone();
        let hash = content_hash.to_vec();
        let mut tasks = locked(&self.inner.tasks);
        while tasks.try_join_next().is_some() {}
        tasks.spawn(async move {
            let _permit = indexer.inner.videos.permits.acquire().await;
            if indexer.give_up_video(&hash) {
                return;
            }
            let result = indexer.convert_video(&hash, &original, format).await;
            let mut conversions = locked(&indexer.inner.videos.conversions);
            match result {
                Ok(()) => {
                    conversions.remove(&hash);
                }
                Err(error) => {
                    tracing::warn!(%error, "a video could not be converted");
                    conversions.insert(hash, Conversion::Failed(Instant::now()));
                }
            }
        });
        VideoState::Preparing { percentage: 0 }
    }

    /// Forgets a conversion whose turn has come but that nobody waits for any more.
    fn give_up_video(&self, content_hash: &[u8]) -> bool {
        let mut conversions = locked(&self.inner.videos.conversions);
        let abandoned = matches!(
            conversions.get(content_hash),
            Some(Conversion::Underway { asked_at, .. }) if asked_at.elapsed() > PATIENCE
        );
        if abandoned {
            conversions.remove(content_hash);
        }
        abandoned
    }

    async fn convert_video(
        &self,
        content_hash: &[u8],
        original: &Path,
        format: Format,
    ) -> Result<(), ToolError> {
        let store = &self.inner.store;
        // It may have been finished between the question and this conversion.
        if store.video_path(content_hash).is_file() {
            return Ok(());
        }
        process::require_unchanged(original, content_hash).await?;
        let broken = |error: std::io::Error| ToolError::Broken {
            tool: "storage",
            message: error.to_string(),
        };
        let workspace = store.workspace().map_err(broken)?;
        let link = workspace
            .link(original, &format!("input.{}", format.extension()))
            .map_err(broken)?;
        let renderer = &self.inner.renderer;
        let facts = renderer.probe_video(&workspace, &link).await?;
        let progress = |reached: u8| {
            if let Some(Conversion::Underway { percentage, .. }) =
                locked(&self.inner.videos.conversions).get_mut(content_hash)
            {
                *percentage = reached;
            }
        };
        let video = renderer
            .convert_video(&workspace, &link, &facts, &progress)
            .await?;
        store.publish_video(&video, content_hash).map_err(broken)
    }
}
