//! Standalone Quick Share endpoint controlled over JSON Lines.
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, ensure, Context, Result};
use qrcode::{Color, QrCode};
use rqs_lib::channel::{self, ChannelAction, ChannelDirection, ChannelMessage, ProgressGate};
use rqs_lib::{EndpointInfo, OutboundPayload, SendInfo, State, Visibility, RQS};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

const VERSION: u32 = 2;
const MAX_LINE: u64 = 8192 * 1024;
const RECEIVE_TIME: Duration = Duration::from_secs(600);

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Command {
    Discover,
    StopDiscovery,
    Receive {
        folder: PathBuf,
        #[serde(default)]
        always: bool,
    },
    StopReceiving,
    Send {
        id: String,
        peer: String,
        paths: Vec<String>,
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

struct Stage {
    folder: PathBuf,
    destination: PathBuf,
}

impl Stage {
    fn new(destination: PathBuf, id: &str) -> Result<Self> {
        let token = format!("{:032x}", rand::random::<u128>());
        let folder = destination.join(format!(".quick-share-{token}.partial"));
        std::fs::create_dir(&folder).context("could not create receive staging folder")?;
        let stage = Self {
            folder,
            destination,
        };
        // The parent can clean up if this process exits before the staging guard.
        emit(json!({"event":"staging","id":id,"token":token}))?;
        Ok(stage)
    }

    fn publish(&self, names: &[String]) -> Result<Vec<PathBuf>> {
        ensure!(!names.is_empty(), "missing received files");
        let mut paths = Vec::with_capacity(names.len());
        for name in names {
            // The core reports the names it actually created, including collision prefixes.
            ensure!(
                !name.contains(['/', '\\', ':']) && !name.is_empty(),
                "invalid received name"
            );
            let source = self.folder.join(name);
            ensure!(
                source.parent() == Some(&self.folder) && source.is_file(),
                "missing staged file"
            );
            let mut suffix = 1;
            loop {
                let name = if suffix == 1 {
                    name.clone()
                } else {
                    format!("{suffix}_{name}")
                };
                let target = self.destination.join(name);
                match move_without_replacing(&source, &target) {
                    Ok(()) => {
                        paths.push(target);
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => suffix += 1,
                    Err(error) => return Err(error).context("could not publish received file"),
                }
            }
        }
        Ok(paths)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.folder) {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("could not clean up receive staging: {error}");
            }
        }
    }
}

#[cfg(all(windows, feature = "experimental"))]
fn move_without_replacing(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::MoveFileW;

    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let source = wide(source);
    let target = wide(target);
    // MoveFileW preserves the streams (including Zone.Identifier) and fails if
    // the destination is already occupied. Both paths are on the same volume.
    unsafe { MoveFileW(PCWSTR(source.as_ptr()), PCWSTR(target.as_ptr())) }
        .map_err(|error| io::Error::from_raw_os_error((error.code().0 & 0xffff) as i32))
}

#[cfg(not(all(windows, feature = "experimental")))]
fn move_without_replacing(source: &Path, target: &Path) -> io::Result<()> {
    std::fs::hard_link(source, target)
}

/// A stopped session has no window. Only a timed window has a deadline.
struct ReceiveWindow {
    folder: PathBuf,
    deadline: Option<Instant>,
}

impl ReceiveWindow {
    fn new(folder: PathBuf, always: bool, now: Instant) -> Self {
        Self {
            folder,
            deadline: (!always).then(|| now + RECEIVE_TIME),
        }
    }

    fn open_at(&self, now: Instant) -> bool {
        self.deadline.is_none_or(|until| now < until)
    }
}

struct Session {
    core: RQS,
    send: mpsc::Sender<SendInfo>,
    discovered: broadcast::Sender<EndpointInfo>,
    peer_events: broadcast::Receiver<EndpointInfo>,
    peers: HashMap<String, EndpointInfo>,
    outbound: HashMap<String, (String, CancellationToken)>,
    offers: HashMap<String, PathBuf>,
    inbound: HashSet<String>,
    staged: HashMap<String, Stage>,
    last_progress: HashMap<String, Instant>,
    receive: Option<ReceiveWindow>,
    discovering: bool,
}

impl Session {
    fn command(&mut self, command: Command) -> Result<()> {
        match command {
            Command::Discover => {
                self.core.stop_discovery();
                self.discovering = false;
                self.peers.clear();
                (self.discovered, self.peer_events) = broadcast::channel(128);
                let url = self.core.discovery_with_qr(self.discovered.clone())?;
                self.discovering = true;
                let code = QrCode::new(url.as_bytes())?;
                let rows: Vec<String> = code
                    .to_colors()
                    .chunks_exact(code.width())
                    .map(|row| {
                        row.iter()
                            .map(|pixel| if *pixel == Color::Dark { '1' } else { '0' })
                            .collect()
                    })
                    .collect();
                emit(json!({"event": "qr", "rows": rows}))?;
            }
            Command::StopDiscovery => {
                self.core.stop_discovery();
                self.discovering = false;
                self.peers.clear();
            }
            Command::Receive { folder, always } => {
                ensure!(
                    folder.is_absolute() && folder.is_dir(),
                    "receive folder is unavailable"
                );
                // Changing the duration must not withdraw the advertisement or reject pending offers.
                if self.receive.is_none() {
                    self.core.change_visibility(Visibility::Visible);
                }
                self.receive = Some(ReceiveWindow::new(folder.clone(), always, Instant::now()));
                emit(json!({"event": "receive", "folder": folder, "always": always}))?;
            }
            Command::StopReceiving => self.hide(false)?,
            Command::Send {
                id,
                peer,
                paths,
                text,
            } => {
                if let Err(error) = self.send_files(&id, &peer, paths, text) {
                    emit(
                        json!({"event":"end", "id":id, "outcome":"failed", "error":error.to_string()}),
                    )?;
                }
            }
            Command::Answer { id, accept } => {
                if let Err(error) = self.answer(&id, accept) {
                    let _ = self.action(&id, ChannelAction::RejectTransfer);
                    emit(
                        json!({"event":"end", "id":id, "outcome":"failed", "error":error.to_string()}),
                    )?;
                }
            }
            Command::Cancel { id } => {
                if let Some((peer, (_, cancel))) = self
                    .outbound
                    .iter()
                    .find(|(_, (request, _))| request == &id)
                {
                    cancel.cancel();
                    self.action(peer, ChannelAction::CancelTransfer)?;
                } else if self.inbound.contains(&id) || self.offers.contains_key(&id) {
                    self.action(&id, ChannelAction::CancelTransfer)?;
                }
            }
            Command::Shutdown => unreachable!("handled in the event loop"),
        }
        Ok(())
    }

    fn hide(&mut self, expired: bool) -> Result<()> {
        self.core.change_visibility(Visibility::Invisible);
        self.receive = None;
        for id in std::mem::take(&mut self.offers).into_keys() {
            let _ = self.action(&id, ChannelAction::RejectTransfer);
        }
        emit(json!({"event":"receive", "folder":null, "always":false, "expired":expired}))
    }

    fn device(&mut self, peer: EndpointInfo) -> Result<()> {
        if !self.discovering {
            return Ok(());
        }
        let present = peer.present == Some(true);
        emit(
            json!({"event":"peer","id":peer.id,"name":peer.name,"present":present,"scanned":peer.qr_match.unwrap_or(false)}),
        )?;
        if present {
            self.peers.insert(peer.id.clone(), peer);
        } else {
            self.peers.remove(&peer.id);
            // A removal can come with only the service name populated.
            let removed: Vec<_> = self
                .peers
                .values()
                .filter(|prev| prev.fullname == peer.fullname)
                .map(|prev| prev.id.clone())
                .collect();
            for id in removed {
                self.peers.remove(&id);
                emit(json!({"event":"peer","id":id,"present":false}))?;
            }
        }
        Ok(())
    }

    fn send_files(
        &mut self,
        id: &str,
        peer: &str,
        paths: Vec<String>,
        text: Option<String>,
    ) -> Result<()> {
        let endpoint = self.peers.get(peer).context("device is no longer nearby")?;
        ensure!(
            !self.outbound.contains_key(peer),
            "a transfer to this device is already in progress"
        );
        let ip = endpoint.ip.as_deref().context("missing device address")?;
        let port = endpoint.port.as_deref().context("missing device port")?;
        let addr = match ip {
            "ble" => format!("ble:{port}"),
            ip if ip.contains(':') && !ip.starts_with('[') => format!("[{ip}]:{port}"),
            ip => format!("{ip}:{port}"),
        };
        let ob = if let Some(text) = text {
            ensure!(paths.is_empty() && !text.trim().is_empty(), "missing text");
            OutboundPayload::Text(text)
        } else {
            ensure!(
                !paths.is_empty()
                    && paths
                        .iter()
                        .all(|p| Path::new(p).is_absolute() && Path::new(p).is_file()),
                "the selection must contain existing files"
            );
            OutboundPayload::Files(paths)
        };
        let cancel = CancellationToken::new();
        self.core
            .set_outbound_cancellation(peer, Some(cancel.clone()));
        if let Err(error) = self.send.try_send(SendInfo {
            id: peer.to_owned(),
            name: endpoint.name.clone().unwrap_or_default(),
            addr,
            ob,
        }) {
            self.core.set_outbound_cancellation(peer, None);
            return Err(error.into());
        }
        self.outbound
            .insert(peer.to_owned(), (id.to_owned(), cancel));
        Ok(())
    }

    fn action(&self, id: &str, action: ChannelAction) -> Result<()> {
        self.core.message_sender.send(ChannelMessage {
            id: id.to_owned(),
            direction: ChannelDirection::FrontToLib,
            action: Some(action),
            ..Default::default()
        })?;
        Ok(())
    }

    fn answer(&mut self, id: &str, accept: bool) -> Result<()> {
        let destination = self
            .offers
            .remove(id)
            .context("offer is no longer available")?;
        if !accept {
            return self.action(id, ChannelAction::RejectTransfer);
        }
        let stage = Stage::new(destination, id)?;
        self.core
            .set_transfer_download_path(id, Some(stage.folder.clone()));
        self.staged.insert(id.to_owned(), stage);
        self.action(id, ChannelAction::AcceptTransfer)
    }

    fn transfer(&mut self, message: ChannelMessage) -> Result<()> {
        if message.direction != ChannelDirection::LibToFront {
            return Ok(());
        }
        let engine_id = message.id;
        let meta = message.meta;
        if message.state == Some(State::WaitingForUserConsent) {
            if self.inbound.contains(&engine_id) {
                return Ok(());
            }
            let (Some(window), Some(meta)) = (
                self.receive.as_ref().filter(|w| w.open_at(Instant::now())),
                &meta,
            ) else {
                return self.action(&engine_id, ChannelAction::RejectTransfer);
            };
            let folder = &window.folder;
            self.inbound.insert(engine_id.clone());
            self.offers.insert(engine_id.clone(), folder.clone());
            return emit(json!({"event":"offer","id":engine_id,"folder":folder,
                "name":meta.source.as_ref().map(|source| &source.name),"files":meta.files,
                "description":meta.text_description,"pin":meta.pin_code,"total":meta.total_bytes}));
        }
        let outbound = self.outbound.get(&engine_id);
        let id = match outbound {
            Some((id, _)) => id.clone(),
            None if self.inbound.contains(&engine_id) => engine_id.clone(),
            None => return Ok(()),
        };
        match message.state {
            Some(
                state
                @ (State::Finished | State::Rejected | State::Disconnected | State::Cancelled),
            ) => {
                self.outbound.remove(&engine_id);
                self.inbound.remove(&engine_id);
                self.offers.remove(&engine_id);
                self.last_progress.remove(&engine_id);
                self.core.set_transfer_download_path(&engine_id, None);
                let stage = self.staged.remove(&engine_id);
                let outcome = match state {
                    State::Finished => "ok",
                    State::Rejected => "rejected",
                    State::Cancelled => "cancelled",
                    _ => "failed",
                };
                if state != State::Finished {
                    return emit(json!({"event":"end","id":id,"outcome":outcome}));
                }
                let names = meta.as_ref().and_then(|meta| meta.files.as_deref());
                let paths = match (stage, names) {
                    (Some(stage), Some(names)) => match stage.publish(names) {
                        Ok(paths) => paths,
                        Err(error) => {
                            return emit(
                                json!({"event":"end","id":id,"outcome":"failed","error":error.to_string()}),
                            )
                        }
                    },
                    _ => Vec::new(),
                };
                emit(
                    json!({"event":"end","id":id,"outcome":outcome,"paths":paths,
                    "text":meta.as_ref().and_then(|meta| meta.text_payload.as_deref())}),
                )
            }
            _ => {
                if let Some(meta) = meta {
                    let now = Instant::now();
                    // Bound UI traffic on fast links while keeping the core's
                    // lossless state transitions and latest-byte watch channel.
                    if self
                        .last_progress
                        .get(&engine_id)
                        .is_none_or(|last| now - *last >= Duration::from_millis(100))
                    {
                        self.last_progress.insert(engine_id, now);
                        emit(
                            json!({"event":"progress","id":id,"done":meta.ack_bytes,"total":meta.total_bytes,"pin":meta.pin_code}),
                        )?;
                    }
                }
                Ok(())
            }
        }
    }
}

fn emit(value: Value) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn read_commands(sender: mpsc::Sender<Result<Command>>) {
    let mut input = io::stdin().lock();
    loop {
        let mut line = Vec::new();
        let result = match (&mut input).take(MAX_LINE + 1).read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) if line.len() as u64 > MAX_LINE || !line.ends_with(b"\n") => {
                if sender
                    .blocking_send(Err(anyhow!("invalid command frame")))
                    .is_err()
                {
                    return;
                }
                break;
            }
            Ok(_) => serde_json::from_slice(&line).map_err(Into::into),
            Err(error) => {
                if sender.blocking_send(Err(error.into())).is_err() {
                    return;
                }
                break;
            }
        };
        if sender.blocking_send(result).is_err() {
            break;
        }
    }
}

async fn session() -> Result<()> {
    let mut core = RQS::new(Visibility::Invisible, None, None);
    core.set_nearby_alerts(false);
    let mut states = core.message_sender.subscribe();
    let mut progress = channel::subscribe_progress();
    let mut gate = ProgressGate::default();
    let (send, _) = core.run().await?;
    let (discovered, peer_events) = broadcast::channel(128);
    let (commands_tx, mut commands) = mpsc::channel(32);
    std::thread::spawn(move || read_commands(commands_tx));
    let mut session = Session {
        core,
        send,
        discovered,
        peer_events,
        peers: HashMap::new(),
        outbound: HashMap::new(),
        offers: HashMap::new(),
        inbound: HashSet::new(),
        staged: HashMap::new(),
        last_progress: HashMap::new(),
        receive: None,
        discovering: false,
    };
    let result = async {
        emit(json!({"event":"ready","version":VERSION}))?;
        loop {
            let deadline = session.receive.as_ref().and_then(|window| window.deadline);
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Ok(Command::Shutdown)) | None => break,
                    Some(Ok(command)) => {
                        let receiving = matches!(command, Command::Receive { .. } | Command::StopReceiving);
                        if let Err(error) = session.command(command) {
                            emit(json!({"event":"error","error":error.to_string(),"receiving":receiving}))?;
                        }
                    },
                    Some(Err(error)) => bail!(error),
                },
                event = states.recv() => {
                    let event = event.context("lost transfer state events")?;
                    gate.saw_state(&event);
                    session.transfer(event)?;
                },
                Ok(()) = progress.changed() => {
                    for event in gate.fresh(&progress.borrow_and_update()) {
                        session.transfer(event)?;
                    }
                },
                event = session.peer_events.recv() => match event {
                    Ok(peer) => session.device(peer)?,
                    Err(broadcast::error::RecvError::Lagged(count)) => log::warn!("missed {count} discovery updates"),
                    Err(error) => return Err(error.into()),
                },
                () = async {
                    match deadline {
                        Some(deadline) => tokio::time::sleep_until(deadline).await,
                        None => std::future::pending().await,
                    }
                } => session.hide(true)?,
            }
        }
        Ok(())
    }.await;
    session.core.stop().await;
    result
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--protocol-version") {
        println!("{VERSION}");
        return Ok(());
    }
    tracing_subscriber::fmt().with_writer(io::stderr).init();
    session().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_duration_cancels_the_old_deadline_and_timed_mode_starts_over() {
        let start = Instant::now();
        let folder = PathBuf::from("sample");
        let timed = ReceiveWindow::new(folder.clone(), false, start);
        assert!(timed.open_at(start + Duration::from_secs(599)));
        assert!(!timed.open_at(start + Duration::from_secs(600)));
        let always = ReceiveWindow::new(folder.clone(), true, start + Duration::from_secs(599));
        assert_eq!(always.deadline, None);
        let later = start + Duration::from_secs(86400);
        assert!(always.open_at(later));
        let timed = ReceiveWindow::new(folder, false, later);
        assert_eq!(timed.deadline, Some(later + Duration::from_secs(600)));
    }

    #[test]
    fn omitting_duration_never_enables_permanent_visibility() {
        let command =
            serde_json::from_str::<Command>(r#"{"command":"receive","folder":"sample"}"#).unwrap();
        assert!(matches!(command, Command::Receive { always: false, .. }));
    }

    // The TCP path is real. Only inject our own loopback peer, never select a discovered device.
    #[tokio::test]
    #[ignore = "opens a local listener for a transfer to the same PC"]
    async fn local_transfer_with_consent() -> Result<()> {
        for decision in [Decision::Decline, Decision::Cancel, Decision::Accept] {
            local_transfer(decision).await?;
        }
        Ok(())
    }

    #[derive(Clone, Copy)]
    enum Decision {
        Accept,
        Decline,
        Cancel,
    }

    async fn local_transfer(decision: Decision) -> Result<()> {
        let temp = stage();
        let folder = temp.folder.clone();
        let sample = temp.destination.join("пример.txt");
        std::fs::write(&sample, b"local sample")?;
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let mut core = RQS::new(Visibility::Invisible, Some(u32::from(port)), None);
        core.set_nearby_alerts(false);
        let mut states = core.message_sender.subscribe();
        let (send, _) = core.run().await?;
        let (discovered, peer_events) = broadcast::channel(128);
        let mut s = Session {
            core,
            send,
            discovered,
            peer_events,
            peers: HashMap::new(),
            outbound: HashMap::new(),
            offers: HashMap::new(),
            inbound: HashSet::new(),
            staged: HashMap::new(),
            last_progress: HashMap::new(),
            receive: Some(ReceiveWindow::new(folder.clone(), true, Instant::now())),
            discovering: true,
        };
        s.device(EndpointInfo {
            id: "local".into(),
            name: Some("Loopback".into()),
            present: Some(true),
            ip: Some("127.0.0.1".into()),
            port: Some(port.to_string()),
            ..Default::default()
        })?;
        s.send_files(
            "test",
            "local",
            vec![sample.to_string_lossy().to_string()],
            None,
        )?;
        tokio::time::timeout(Duration::from_secs(30), async {
            let mut consent = false;
            while !s.outbound.is_empty() || !s.inbound.is_empty() {
                let event = states.recv().await?;
                let id = event.id.clone();
                let incoming = event.state == Some(State::WaitingForUserConsent);
                if incoming {
                    ensure!(!consent && !folder.join("пример.txt").exists());
                    ensure!(
                        event
                            .meta
                            .as_ref()
                            .and_then(|m| m.pin_code.as_ref())
                            .is_some(),
                        "no PIN"
                    );
                }
                s.transfer(event)?;
                if incoming {
                    ensure!(s.offers.contains_key(&id));
                    s.command(Command::Receive {
                        folder: folder.clone(),
                        always: false,
                    })?;
                    ensure!(s.offers.contains_key(&id));
                    match decision {
                        Decision::Accept => {
                            s.answer(&id, true)?;
                            s.command(Command::Receive {
                                folder: folder.clone(),
                                always: true,
                            })?;
                            ensure!(s.staged.contains_key(&id));
                        }
                        Decision::Decline => s.answer(&id, false)?,
                        Decision::Cancel => s.command(Command::Cancel { id: "test".into() })?,
                    }
                    consent = true;
                }
            }
            ensure!(consent, "not offered");
            Ok::<(), anyhow::Error>(())
        })
        .await??;
        s.core.stop().await;
        assert!(s.offers.is_empty() && s.staged.is_empty());
        if matches!(decision, Decision::Accept) {
            assert_eq!(std::fs::read(folder.join("пример.txt"))?, b"local sample");
            assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
        } else {
            assert_eq!(std::fs::read_dir(&folder)?.count(), 0);
        }
        drop(temp);
        std::fs::remove_file(sample)?;
        std::fs::remove_dir(folder.parent().unwrap())?;
        Ok(())
    }

    fn stage() -> Stage {
        let destination =
            std::env::temp_dir().join(format!("rqs-headless-{:032x}", rand::random::<u128>()));
        let folder = destination.join("partial");
        std::fs::create_dir_all(&folder).unwrap();
        Stage {
            folder,
            destination,
        }
    }

    #[test]
    fn publishes_unicode_name_without_replacing_an_existing_file() {
        let stage = stage();
        let destination = stage.destination.clone();
        let name = "Фото с телефона.jpg";
        std::fs::write(destination.join(name), b"existing").unwrap();
        std::fs::write(stage.folder.join(name), b"received").unwrap();
        let published = stage.publish(&[name.to_owned()]).unwrap();
        assert_eq!(published, [destination.join(format!("2_{name}"))]);
        assert_eq!(std::fs::read(destination.join(name)).unwrap(), b"existing");
        assert_eq!(std::fs::read(&published[0]).unwrap(), b"received");
        drop(stage);
        std::fs::remove_dir_all(destination).unwrap();
    }

    #[test]
    fn dropping_the_stage_cleans_only_unfinished_files() {
        let stage = stage();
        let destination = stage.destination.clone();
        let staging = stage.folder.clone();
        std::fs::write(staging.join("unfinished"), b"prefix").unwrap();
        std::fs::write(destination.join("keep"), b"already here").unwrap();
        drop(stage);
        assert!(!staging.exists());
        assert!(destination.join("keep").is_file());
        std::fs::remove_dir_all(destination).unwrap();
    }
}
