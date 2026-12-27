//! Records the running Overlay Session, so a Replacement Launch can end it.

use std::fs::{self, File, TryLockError};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Time the window server gets to take the ended session's Overlay off the screen before Display
/// Capture.
const HANDOVER: Duration = Duration::from_millis(120);
/// Time the running session gets to end.
const PATIENCE: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Ends the Overlay Session recorded under `home`, if one still runs, and records this one.
///
/// A session runs for as long as it holds the returned lock. The kernel releases it however the
/// process ends, so a leftover pidfile is harmless on its own.
pub fn replace_running_session(home: &Path) -> io::Result<File> {
    let dir = home.join(".coomer");
    fs::create_dir_all(&dir)?;
    let path = dir.join("pid");
    let pidfile = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;

    let start = Instant::now();
    let mut replaced = false;
    while let Err(e) = pidfile.try_lock() {
        if let TryLockError::Error(e) = e {
            return Err(e);
        }
        if start.elapsed() > PATIENCE {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "it did not end"));
        }
        // Read again every time: another launch may have taken over since.
        if let Some(pid) = parse_pid(&fs::read_to_string(&path)?) {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        replaced = true;
        thread::sleep(POLL_INTERVAL);
    }

    // Before the handover, so a launch during it ends this session and not the one before.
    pidfile.set_len(0)?;
    pidfile.write_all_at(format!("{}\n", std::process::id()).as_bytes(), 0)?;
    if replaced {
        thread::sleep(HANDOVER);
    }
    Ok(pidfile)
}

/// Zero and negative PIDs would address whole process groups.
fn parse_pid(recorded: &str) -> Option<libc::pid_t> {
    recorded.trim().parse().ok().filter(|pid| *pid > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::path::PathBuf;
    use std::process::{Child, Command};

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("coomer-test-{name}-{}", std::process::id()));
            fs::create_dir_all(dir.join(".coomer")).unwrap();
            Self(dir)
        }

        fn pidfile(&self) -> PathBuf {
            self.0.join(".coomer/pid")
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sleeper() -> Command {
        let mut command = Command::new("/bin/sleep");
        command.arg("60");
        command
    }

    /// Another process that holds the lock until it dies, like a running session.
    fn running_session(home: &Home) -> Child {
        let lock = File::create(home.pidfile()).unwrap();
        lock.lock().unwrap();
        let session = sleeper().stdin(lock).spawn().unwrap();
        fs::write(home.pidfile(), format!("{}\n", session.id())).unwrap();
        session
    }

    fn own_pid() -> String {
        format!("{}\n", std::process::id())
    }

    #[test]
    fn first_launch_records_itself() {
        let home = Home::new("first");
        fs::remove_dir_all(home.0.join(".coomer")).unwrap();

        let _running = replace_running_session(&home.0).unwrap();

        assert_eq!(fs::read_to_string(home.pidfile()).unwrap(), own_pid());
    }

    #[test]
    fn replacement_launch_ends_the_running_session_and_takes_over() {
        let home = Home::new("replacement");
        let mut previous = running_session(&home);

        let _running = replace_running_session(&home.0).unwrap();

        assert_eq!(previous.wait().unwrap().signal(), Some(libc::SIGTERM));
        assert_eq!(fs::read_to_string(home.pidfile()).unwrap(), own_pid());
    }

    #[test]
    fn leftover_pidfile_kills_nobody() {
        let home = Home::new("leftover");
        let mut unrelated = sleeper().spawn().unwrap();
        fs::write(home.pidfile(), format!("{}\n", unrelated.id())).unwrap();

        let _running = replace_running_session(&home.0).unwrap();

        assert_eq!(unrelated.try_wait().unwrap(), None);
        unrelated.kill().unwrap();
        unrelated.wait().unwrap();
        assert_eq!(fs::read_to_string(home.pidfile()).unwrap(), own_pid());
    }

    #[test]
    fn launch_during_another_takeover_ends_the_new_holder() {
        let home = Home::new("takeover");
        let mut holder = running_session(&home);
        // The holder hasn't recorded itself yet: the file still names the session it replaced.
        let recorded = fs::read(home.pidfile()).unwrap();
        let mut replaced = sleeper().spawn().unwrap();
        replaced.kill().unwrap();
        replaced.wait().unwrap();
        fs::write(home.pidfile(), replaced.id().to_string()).unwrap();
        let pidfile = home.pidfile();
        let recording = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            fs::write(pidfile, recorded).unwrap();
        });

        let _running = replace_running_session(&home.0).unwrap();

        recording.join().unwrap();
        assert_eq!(holder.wait().unwrap().signal(), Some(libc::SIGTERM));
    }

    #[test]
    fn unusable_pids_are_never_signalled() {
        for recorded in ["", "not a pid", "0", "-1", "99999999999999999999"] {
            assert_eq!(parse_pid(recorded), None, "{recorded:?}");
        }
    }
}
