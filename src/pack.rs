//! Build a selection off the UI thread. The transfer owns any temporary files.
use anyhow::{Context, Result, bail, ensure};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

#[derive(Debug)]
pub struct Prepared {
    pub paths: Vec<PathBuf>,
    pub bytes: u64,
    pub _staging: Option<TempDir>,
}

fn check(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "cancelled");
    Ok(())
}

fn inspect(p: &Path) -> Result<fs::Metadata> {
    let m = p
        .symlink_metadata()
        .with_context(|| format!("{}: unavailable", p.display()))?;
    // Refuse to traverse junctions and links, even when they point inside the tree.
    ensure!(
        m.file_attributes() & 0x400 == 0,
        "{}: reparse point",
        p.display()
    );
    ensure!(m.is_dir() || m.is_file(), "{}", p.display());
    Ok(m)
}

fn name(p: &Path) -> Result<&str> {
    p.file_name()
        .and_then(|n| n.to_str())
        .context("Unsupported name")
}

fn archive(
    dir: &Path,
    destination: &Path,
    stop: &AtomicBool,
    progress: &mut impl FnMut(u64),
) -> Result<u64> {
    let root = dir.parent().context("Cannot archive a drive")?;
    let mut stack = vec![dir.to_owned()];
    let mut writer = ZipWriter::new(File::create_new(destination)?);
    let mut buf = vec![0u8; 256 * 1024];
    let mut read = 0u64;
    let mut reported = 0;
    while let Some(p) = stack.pop() {
        check(stop)?;
        let m = inspect(&p)?;
        let path = p
            .strip_prefix(root)?
            .to_str()
            .context("Unsupported path")?
            .replace('\\', "/");
        if m.is_dir() {
            writer.add_directory(format!("{path}/"), SimpleFileOptions::default())?;
            for item in fs::read_dir(&p)? {
                check(stop)?;
                stack.push(item?.path());
            }
        } else {
            let mut file = File::open(&p).with_context(|| p.display().to_string())?;
            let options = SimpleFileOptions::default()
                .large_file(m.len() >= 0xf000_0000)
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(1));
            writer.start_file(path, options)?;
            loop {
                check(stop)?;
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n])?;
                read += n as u64;
                if read - reported >= 1024 * 1024 {
                    progress(read);
                    reported = read
                }
            }
        }
    }
    let file = writer.finish()?;
    file.sync_all()?;
    Ok(file.metadata()?.len())
}

pub fn prepare(
    input: Vec<PathBuf>,
    scratch: &Path,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<Prepared> {
    ensure!(!input.is_empty(), "Empty selection");
    let mut out = Prepared {
        paths: vec![],
        bytes: 0,
        _staging: None,
    };
    let mut dirs = Vec::new();
    let mut names = HashSet::new();
    for path in input {
        check(stop)?;
        ensure!(path.is_absolute(), "Expected absolute path");
        let meta = inspect(&path)?;
        if meta.is_dir() {
            dirs.push(path);
            continue;
        }
        ensure!(
            names.insert(name(&path)?.to_lowercase()),
            "Duplicate name: {}",
            name(&path)?
        );
        out.bytes += meta.len();
        out.paths.push(path);
    }
    if !dirs.is_empty() {
        fs::create_dir_all(scratch)?;
        let stage = tempfile::Builder::new()
            .prefix("out-")
            .tempdir_in(scratch)?;
        for dir in dirs {
            let base = name(&dir)?;
            if stage
                .path()
                .canonicalize()?
                .starts_with(dir.canonicalize()?)
            {
                bail!("Cannot pack a folder containing the scratch directory")
            }
            let mut target = format!("{base}.zip");
            for i in 2.. {
                if names.insert(target.to_lowercase()) {
                    break;
                }
                target = format!("{base} ({i}).zip");
            }
            let target = stage.path().join(target);
            out.bytes += archive(&dir, &target, stop, &mut progress)?;
            out.paths.push(target);
        }
        out._staging = Some(stage);
    }
    check(stop)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_selection_roundtrips_and_cleans_up() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Мои фото");
        fs::create_dir_all(d.join("вложено/пусто")).unwrap();
        fs::write(d.join("вложено/тест.txt"), "Hello").unwrap();
        let file = d.with_extension("zip");
        fs::write(&file, b"original").unwrap();
        let built = prepare(
            vec![d.clone(), file.clone()],
            &t.path().join("scratch"),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(built.paths[0], file);
        let path = built.paths[1].clone();
        assert_eq!(name(&path).unwrap(), "Мои фото (2).zip");
        {
            let mut zip = zip::ZipArchive::new(File::open(&path).unwrap()).unwrap();
            assert!(zip.by_name("Мои фото/вложено/пусто/").unwrap().is_dir());
            let mut text = String::new();
            zip.by_name("Мои фото/вложено/тест.txt")
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            assert_eq!(text, "Hello");
        }
        drop(built);
        assert!(!path.exists());
        assert_eq!(fs::read(file).unwrap(), b"original");
        assert!(d.exists());
    }
    #[test]
    fn single_file_and_empty_top_level_folder() {
        let t = tempfile::tempdir().unwrap();
        let scratch = t.path().join("scratch");
        let path = t.path().join("два слова.txt");
        fs::write(&path, "1234").unwrap();
        let stop = AtomicBool::new(false);
        let one = prepare(vec![path.clone()], &scratch, &stop, |_| {}).unwrap();
        assert_eq!(one.paths, [path]);
        assert_eq!(one.bytes, 4);
        assert!(!scratch.exists());
        let empty = t.path().join("пусто");
        fs::create_dir(&empty).unwrap();
        let out = prepare(vec![empty], &scratch, &stop, |_| {}).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&out.paths[0]).unwrap()).unwrap();
        assert_eq!(zip.len(), 1);
        assert!(zip.by_name("пусто/").unwrap().is_dir());
    }
    #[test]
    fn cancellation_and_missing_paths_do_not_leave_an_archive() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("large");
        let scratch = t.path().join("scratch");
        fs::create_dir(&d).unwrap();
        fs::write(d.join("data"), vec![2; 2097152]).unwrap();
        let stop = AtomicBool::new(false);
        assert!(
            prepare(vec![d], &scratch, &stop, |_| stop
                .store(true, Ordering::Relaxed))
            .is_err()
        );
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
        assert!(
            prepare(
                vec![t.path().join("missing")],
                &scratch,
                &AtomicBool::new(false),
                |_| {}
            )
            .is_err()
        );
    }
}
