//! Single owner per profile. No listening TCP port, no registry or startup entry.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX,
        },
        System::Pipes::*,
        UI::WindowsAndMessaging::AllowSetForegroundWindow,
    },
    core::HSTRING,
};
const LIMIT: u64 = 8 * 1024 * 1024;
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Launch {
    pub lang: Option<String>,
    pub theme: Option<String>,
    pub anchor: Option<[i32; 4]>,
    #[serde(default)]
    pub style: crate::dock::Style,
    pub settings: bool,
    pub paths: Vec<PathBuf>,
}

pub fn parse(mut args: impl Iterator<Item = String>, input: impl Read) -> Result<Launch> {
    let mut launch = Launch::default();
    let mut send = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--send-stdin" => send = true,
            "--settings" => launch.settings = true,
            "--panel" => {}
            "--theme" => launch.theme = Some(args.next().context("missing theme")?),
            "--lang" => launch.lang = Some(args.next().context("missing language")?),
            "--anchor" => {
                let mut rect = [0; 4];
                for v in &mut rect {
                    *v = args.next().context("missing bounds")?.parse()?
                }
                launch.anchor = Some(rect);
            }
            _ => bail!("Unknown parameter: {arg}"),
        }
    }
    if send {
        let mut b = vec![];
        input.take(LIMIT + 1).read_to_end(&mut b)?;
        ensure!(b.len() as u64 <= LIMIT, "Selection too large");
        launch.paths = serde_json::from_slice(&b)?;
        ensure!(
            !launch.paths.is_empty() && launch.paths.iter().all(|p| p.is_absolute()),
            "Invalid selection"
        );
    }
    launch.style = crate::dock::Style::load(launch.anchor.is_some());
    Ok(launch)
}

pub fn profile() -> Result<PathBuf> {
    let base = std::env::var_os("RUSTYFILES_CONFIG_DIR")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .context("No app data directory")?;
    let dir = base.join("rfquickshare");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn forward(path: &str, launch: &Launch) -> Result<()> {
    for _ in 0..50 {
        if let Ok(mut client) = OpenOptions::new().read(true).write(true).open(path) {
            let mut pid = 0;
            unsafe {
                GetNamedPipeServerProcessId(HANDLE(client.as_raw_handle()), &mut pid)?;
                let _ = AllowSetForegroundWindow(pid);
            }
            let json = serde_json::to_vec(launch)?;
            ensure!(json.len() <= LIMIT as usize, "Selection too large");
            client.write_all(&(json.len() as u32).to_le_bytes())?;
            client.write_all(&json)?;
            let mut ack = [0];
            client.read_exact(&mut ack)?;
            ensure!(ack == [1], "Rejected launch");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(40));
    }
    bail!("The other Quick Share window did not respond")
}

fn pipe(path: &str) -> Result<File> {
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // Restrict access to the owner, including when a second user is logged on.
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )?;
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let h = CreateNamedPipeW(
            &HSTRING::from(path),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            16,
            65536,
            0,
            Some(&sa),
        );
        let error = io::Error::last_os_error();
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        if h.is_invalid() {
            return Err(error.into());
        }
        Ok(File::from_raw_handle(h.0))
    }
}

pub fn own(dir: &Path, initial: &Launch, post: impl Fn(Launch) + Send + 'static) -> Result<bool> {
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("session"))?;
    if let Err(e) = lock.try_lock() {
        ensure!(
            matches!(e, fs::TryLockError::WouldBlock),
            "Cannot lock session"
        );
        let mut path = String::new();
        // The lock is also the primary instance's lifetime. Read the endpoint from a separate file.
        for _ in 0..25 {
            if let Ok(value) = fs::read_to_string(dir.join("endpoint")) {
                if value.starts_with(r"\\.\pipe\rfquickshare-") {
                    path = value;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(40));
        }
        ensure!(!path.is_empty(), "No endpoint");
        forward(&path, initial)?;
        return Ok(false);
    }
    let id = unsafe { windows::Win32::System::Com::CoCreateGuid()? };
    let path = format!(r"\\.\pipe\rfquickshare-{id:?}");
    let mut server = pipe(&path)?;
    fs::write(dir.join("endpoint"), &path)?;
    thread::spawn(move || {
        let _owner = lock;
        let h = HANDLE(server.as_raw_handle());
        loop {
            unsafe {
                if let Err(e) = ConnectNamedPipe(h, None) {
                    if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                        let _ = DisconnectNamedPipe(h);
                        continue;
                    }
                }
            }
            let _ = (|| -> Result<()> {
                let mut size = [0; 4];
                server.read_exact(&mut size)?;
                let size = u32::from_le_bytes(size) as usize;
                ensure!(size <= LIMIT as usize, "Too large");
                let mut buf = vec![0; size];
                server.read_exact(&mut buf)?;
                let msg: Launch = serde_json::from_slice(&buf)?;
                ensure!(msg.paths.iter().all(|p| p.is_absolute()), "Invalid paths");
                post(msg);
                server.write_all(&[1])?;
                unsafe {
                    FlushFileBuffers(h)?;
                }
                Ok(())
            })();
            unsafe {
                let _ = DisconnectNamedPipe(h);
            }
        }
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_multi() {
        let raw = r#"["C:\\a b\\ёж.txt","C:\\фото"]"#;
        let msg = parse(
            ["--send-stdin", "--anchor", "-1800", "0", "-100", "1040"]
                .into_iter()
                .map(String::from),
            raw.as_bytes(),
        )
        .unwrap();
        assert_eq!(msg.paths.len(), 2);
        assert_eq!(msg.anchor.unwrap()[0], -1800);
        assert!(
            parse(
                ["--send-stdin".into()].into_iter(),
                br#"["..\\temp"]"#.as_slice()
            )
            .is_err()
        );
    }
    #[test]
    fn forwarding_between_instances() {
        let tmp = tempfile::tempdir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(
            own(tmp.path(), &Launch::default(), move |l| {
                let _ = tx.send(l.settings);
            })
            .unwrap()
        );
        assert!(
            !own(
                tmp.path(),
                &Launch {
                    settings: true,
                    ..Default::default()
                },
                |_| {}
            )
            .unwrap()
        );
        assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap());
    }
}
