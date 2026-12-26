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
    #[serde(default)]
    pub open_home: bool,
    pub paths: Vec<PathBuf>,
}

pub fn parse(mut args: impl Iterator<Item = String>, input: impl Read) -> Result<Launch> {
    let mut launch = Launch::default();
    let mut send = false;
    let mut unknown = false;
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
            // Explorer can drop a selection on the executable or a user-created shortcut.
            _ if Path::new(&arg).is_absolute() => launch.paths.push(arg.into()),
            // Future host switches may carry values. Never turn one into a file to send.
            _ if arg.starts_with("--") || unknown => unknown = true,
            _ => bail!("Unknown parameter: {arg}"),
        }
    }
    ensure!(launch.paths.is_empty() || (!send && !launch.settings && !unknown), "Conflicting launch options");
    if send {
        ensure!(!launch.settings, "Conflicting launch options");
        let mut b = vec![];
        input.take(LIMIT + 1).read_to_end(&mut b)?;
        ensure!(b.len() as u64 <= LIMIT, "Selection too large");
        launch.paths = serde_json::from_slice(&b)?;
        ensure!(
            !launch.paths.is_empty() && launch.paths.iter().all(|p| p.is_absolute()),
            "Invalid selection"
        );
    }
    launch.open_home = !launch.settings
        && launch.paths.is_empty()
        && std::env::var_os("RFQUICKSHARE_OPEN_HOME").is_some_and(|s| s == "1");
    launch.style = crate::dock::Style::load();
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
    fn file_arguments_match_the_host_protocol() {
        let paths = [r"C:\Мои файлы\фото 1.png", r"C:\Мои файлы\🧳", r"\\server\share\a & b.txt"];
        let args = parse(paths.into_iter().map(String::from), io::empty()).unwrap();
        let data = serde_json::to_vec(&paths).unwrap();
        let stdin = parse(["--send-stdin".into()].into_iter(), data.as_slice()).unwrap();
        assert_eq!(args.paths, stdin.paths);
        for bad in ["--send-stdin", "--settings", "relative.txt", "--unknown"] {
            assert!(parse([paths[0], bad].into_iter().map(String::from), data.as_slice()).is_err());
        }
    }

    #[test]
    fn unknown_host_switches_are_safe_on_menu_launch() {
        let l = parse(["--future", "v2", "--lang", "fr"].into_iter().map(String::from), io::empty()).unwrap();
        assert_eq!(l.lang.as_deref(), Some("fr"));
        assert!(l.paths.is_empty());
    }

    #[test]
    fn older_launches_resume_drafts_and_hotkeys_can_request_home() {
        let old = r#"{"lang":"ru","theme":null,"anchor":null,"settings":false,"paths":[]}"#;
        let mut launch: Launch = serde_json::from_str(old).unwrap();
        assert!(!launch.open_home);
        launch.open_home = true;
        let wire = serde_json::to_vec(&launch).unwrap();
        assert!(serde_json::from_slice::<Launch>(&wire).unwrap().open_home);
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
