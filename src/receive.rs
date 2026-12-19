//! Persist only the duration preference. Starting a new process never makes the device visible.
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const FILE: &str = "receive-mode";

pub fn load(profile: &Path) -> bool {
    std::fs::read_to_string(profile.join(FILE)).is_ok_and(|s| s.trim() == "always")
}

pub fn save(profile: &Path, always: bool) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(profile)?;
    tmp.write_all(if always { b"always" } else { b"timed" })?;
    tmp.persist(profile.join(FILE))?;
    Ok(())
}

pub enum Active {
    Until(Instant),
    Always,
}

impl Active {
    pub fn start(always: bool, now: Instant) -> Self {
        if always {
            Self::Always
        } else {
            Self::Until(now + Duration::from_secs(600))
        }
    }

    pub fn remaining(&self, now: Instant) -> Option<u64> {
        match self {
            Self::Always => None,
            Self::Until(end) => {
                let delta = end.saturating_duration_since(now);
                Some(delta.as_secs() + u64::from(delta.subsec_nanos() != 0))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_survives_restart_and_defaults_to_timed_for_unknown_input() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        assert!(!load(path));
        save(path, true).unwrap();
        assert!(load(path));
        save(path, false).unwrap();
        assert!(!load(path));
        std::fs::write(path.join(FILE), b"bad").unwrap();
        assert!(!load(path));
    }

    #[test]
    fn count_only_timed_sessions_and_show_a_full_ten_minutes_on_start() {
        let now = Instant::now();
        let timed = Active::start(false, now);
        assert_eq!(timed.remaining(now + Duration::from_millis(50)), Some(600));
        assert_eq!(timed.remaining(now + Duration::from_secs(600)), Some(0));
        assert_eq!(
            Active::start(true, now).remaining(now + Duration::from_secs(900)),
            None
        );
    }
}
