use futures::channel::mpsc as async_mpsc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, SyncSender};
pub const VERSION: u32 = 2;
pub const HELPER: &str = "rqs-headless.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_FRAME: u64 = 8192 * 1024;

#[derive(Clone, Default)]
pub struct Payload {
    pub paths: Vec<PathBuf>,
    pub text: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    Discover,
    StopDiscovery,
    Receive {
        folder: PathBuf,
        always: bool,
    },
    StopReceiving,
    Send {
        id: String,
        peer: String,
        paths: Vec<PathBuf>,
        text: Option<String>,
    },
    Answer {
        id: String,
        accept: bool,
    },
    Cancel {
        id: String,
    },
    Shutdown,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Offer {
    pub id: String,
    pub folder: PathBuf,
    pub name: Option<String>,
    pub files: Option<Vec<String>>,
    pub description: Option<String>,
    pub pin: Option<String>,
    pub total: u64,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    Cancelled,
    Rejected,
    Failed,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Ready {
        version: u32,
    },
    Peer {
        id: String,
        name: Option<String>,
        present: bool,
        #[serde(default)]
        scanned: bool,
    },
    Qr {
        rows: Vec<String>,
    },
    Receive {
        folder: Option<PathBuf>,
        always: bool,
        #[serde(default)]
        expired: bool,
    },
    Offer(Offer),
    Staging {
        id: String,
        token: String,
    },
    Progress {
        id: String,
        done: u64,
        total: u64,
        pin: Option<String>,
    },
    End {
        id: String,
        outcome: Outcome,
        error: Option<String>,
        #[serde(default)]
        paths: Vec<PathBuf>,
        text: Option<String>,
    },
    Error {
        error: String,
        #[serde(default)]
        receiving: bool,
    },

    #[serde(skip)]
    Lost(String),
}

pub struct Client {
    pub requests: SyncSender<Request>,
    finished: futures::channel::oneshot::Receiver<()>,
    pub pending: Option<VecDeque<Request>>,
}

impl Client {
    pub fn start(path: &Path) -> anyhow::Result<(Self, async_mpsc::UnboundedReceiver<Event>)> {
        let mut child = Command::new(path)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdin.take().expect("piped stdin");
        let output = child.stdout.take().expect("piped stdout");
        let (requests, requests_rx) = mpsc::sync_channel(32);
        let (events, events_rx) = async_mpsc::unbounded();
        let writer_events = events.clone();
        let reader_events = events.clone();
        let (done, finished) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            for request in requests_rx {
                let stop = matches!(request, Request::Shutdown);
                let result = (|| -> anyhow::Result<()> {
                    let line = serde_json::to_vec(&request)?;
                    anyhow::ensure!(
                        (line.len() as u64) < MAX_FRAME,
                        "Quick Share request is too large"
                    );
                    input.write_all(&line)?;
                    input.write_all(b"\n")?;
                    input.flush()?;
                    Ok(())
                })();
                if let Err(error) = result {
                    let _ = writer_events.unbounded_send(Event::Lost(error.to_string()));
                    break;
                }
                if stop {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            let result = (|| -> anyhow::Result<()> {
                loop {
                    let mut line = Vec::new();
                    if (&mut reader)
                        .take(MAX_FRAME + 1)
                        .read_until(b'\n', &mut line)?
                        == 0
                    {
                        break;
                    }
                    anyhow::ensure!(
                        line.len() as u64 <= MAX_FRAME && line.ends_with(b"\n"),
                        "invalid Quick Share response"
                    );
                    let event = serde_json::from_slice(&line)?;
                    if reader_events.unbounded_send(event).is_err() {
                        break;
                    }
                }
                Ok(())
            })();
            if result.is_err() {
                let _ = child.kill();
            }
            let status = child.wait();
            let reason = result
                .err()
                .map(|error| error.to_string())
                .unwrap_or_else(|| format!("{status:?}"));
            let _ = done.send(());
            let _ = reader_events.unbounded_send(Event::Lost(reason));
        });
        Ok((
            Self {
                requests,
                finished,
                pending: Some(VecDeque::new()),
            },
            events_rx,
        ))
    }

    pub fn shutdown(
        self,
        staging: HashMap<String, PathBuf>,
    ) -> futures::channel::oneshot::Receiver<()> {
        // Dropping stdin after this command also lets the helper exit if the app is killed.
        let sender = self.requests;
        let (done, finished) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = sender.send(Request::Shutdown);
            if futures::executor::block_on(self.finished).is_ok() {
                for dir in staging.into_values() {
                    if let Err(error) = std::fs::remove_dir_all(&dir)
                        && error.kind() != std::io::ErrorKind::NotFound
                    {
                        eprintln!("quick share staging cleanup: {error}");
                    }
                }
            }
            let _ = done.send(());
        });
        finished
    }

    pub fn enqueue(&mut self, request: Request) -> anyhow::Result<()> {
        if let Some(pending) = &mut self.pending {
            anyhow::ensure!(pending.len() < 32, "Quick Share is still starting");
            pending.push_back(request);
        } else {
            self.requests.try_send(request)?;
        }
        Ok(())
    }
}
