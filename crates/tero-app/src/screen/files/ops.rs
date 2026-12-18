//! File-system changes and transfers, run off the UI thread.
use super::{Location, PROGRESS_MS, TransferEvent};
use iced::futures::{SinkExt, Stream};
use std::time::Instant;
use tero_core::sftp::{self, Sftp};

/// A file-system change made from a dialog.
pub(super) enum Op {
    Mkdir(String),
    Rename(String, String),
    Delete(String),
}

impl Op {
    pub(super) async fn run(self, dir: Location, sftp: Option<Sftp>) -> anyhow::Result<()> {
        use tokio::fs;
        match dir {
            Location::Local(dir) => match self {
                Op::Mkdir(n) => Ok(fs::create_dir(dir.join(n)).await?),
                Op::Rename(a, b) => Ok(fs::rename(dir.join(a), dir.join(b)).await?),
                Op::Delete(n) => {
                    let p = dir.join(n);
                    if fs::symlink_metadata(&p).await?.is_dir() {
                        Ok(fs::remove_dir_all(p).await?)
                    } else {
                        Ok(fs::remove_file(p).await?)
                    }
                }
            },
            Location::Remote(dir) => {
                let s = sftp.ok_or_else(|| anyhow::anyhow!("SFTP is not connected"))?;
                match self {
                    Op::Mkdir(n) => s.mkdir(&sftp::join(&dir, &n)).await,
                    Op::Rename(a, b) => {
                        s.rename(&sftp::join(&dir, &a), &sftp::join(&dir, &b)).await
                    }
                    Op::Delete(n) => s.remove(&sftp::join(&dir, &n)).await,
                }
            }
        }
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

/// One transfer as a stream of events. Dropping the stream (on cancel)
/// drops the copy future, which stops the transfer.
pub(super) fn run_transfer(
    s: Sftp,
    src: Location,
    dst: Location,
) -> impl Stream<Item = TransferEvent> {
    iced::stream::channel(16, async move |mut out| {
        let size = match &src {
            Location::Local(p) => sftp::local_size(p).await,
            Location::Remote(p) => s.remote_size(p).await,
        };
        let total = match size {
            Ok(t) => t,
            Err(e) => {
                let _ = out
                    .send(TransferEvent::Finished(Err(format!("{e:#}"))))
                    .await;
                return;
            }
        };
        let _ = out.send(TransferEvent::Sized(total)).await;

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<u64>();
        let count = move |n: u64| {
            let _ = tx.send(n);
        };
        let copy = async {
            match (&src, &dst) {
                (Location::Local(l), Location::Remote(r)) => s.upload(l, r, &count).await,
                (Location::Remote(r), Location::Local(l)) => s.download(r, l, &count).await,
                _ => Err(anyhow::anyhow!(
                    "source and destination are on the same side"
                )),
            }
        };
        tokio::pin!(copy);
        let mut done = 0u64;
        let mut last = Instant::now();
        let result = loop {
            tokio::select! {
                r = &mut copy => break r,
                Some(n) = rx.recv() => {
                    done += n;
                    if last.elapsed().as_millis() >= PROGRESS_MS {
                        last = Instant::now();
                        let _ = out.send(TransferEvent::Progress(done)).await;
                    }
                }
            }
        };
        let _ = out
            .send(TransferEvent::Finished(
                result.map_err(|e| format!("{e:#}")),
            ))
            .await;
    })
}
