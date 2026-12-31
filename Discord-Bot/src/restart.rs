// Only a verified automatic upgrade may continue this session. The handoff
// travels through an anonymous pipe, never a file, argument or environment value.
use crate::{
    access::{Access, Mode},
    bot::BotStatus,
    vault,
};
use anyhow::{ensure, Context, Result};
use std::{
    io::{self, Read, Write},
    path::Path,
    process::Command,
};
use zeroize::Zeroizing;

const MAGIC: &[u8; 4] = b"MSR1";
const WITH_REMINDER: &[u8; 4] = b"MSR2";
const MAX_BITMAP: usize = 384;

pub struct Session {
    pub access: Access,
    pub seed: Zeroizing<[u8; 32]>,
    pub(crate) stopped: Vec<u8>,
}

impl Session {
    pub fn initial(access: Access) -> Self {
        Self {
            access,
            seed: Zeroizing::new(crate::session::random()),
            stopped: Vec::new(),
        }
    }

    pub fn remember(&mut self, bots: &[BotStatus]) -> Result<()> {
        self.stopped.clear();
        for (i, bot) in bots.iter().enumerate() {
            if !*bot.health.control.borrow() {
                ensure!(i / 8 < MAX_BITMAP, "Too many paused bot slots to resume");
                self.stopped.resize(i / 8 + 1, 0);
                self.stopped[i / 8] |= 1 << (i % 8);
            }
        }
        Ok(())
    }
    pub fn bots(&self, count: usize) -> Vec<BotStatus> {
        (0..count)
            .map(|i| {
                let mut bot = BotStatus::new(i + 1);
                if self
                    .stopped
                    .get(i / 8)
                    .is_some_and(|b| b & (1 << (i % 8)) != 0)
                {
                    bot.health.control.send_replace(false);
                    bot.transition("Stopped");
                }
                bot
            })
            .collect()
    }

    fn send(&self, mut out: impl Write) -> Result<()> {
        let mode = match self.access.mode {
            Mode::Terminal => 1,
            Mode::Website => 2,
            Mode::Both => 3,
            Mode::Viewer => anyhow::bail!("Offline viewer cannot resume"),
        };
        out.write_all(if self.access.reminder.is_some() {
            WITH_REMINDER
        } else {
            MAGIC
        })?;
        out.write_all(&[mode])?;
        out.write_all(&self.access.lock_at().to_le_bytes())?;
        out.write_all(self.seed.as_ref())?;
        if self.access.mode.files() {
            let key = self
                .access
                .key
                .as_ref()
                .context("Missing protected log key")?;
            out.write_all(&key[..])?;
        }
        out.write_all(&(self.stopped.len() as u16).to_le_bytes())?;
        out.write_all(&self.stopped)?;
        if let Some(sealed) = &self.access.reminder {
            ensure!(
                self.access.mode.files() && (72..=168).contains(&sealed.len()),
                "Invalid reminder"
            );
            out.write_all(&[sealed.len() as u8])?;
            out.write_all(sealed)?;
        }
        Ok(())
    }
    fn receive(mut input: impl Read, verifier: &str) -> Result<Self> {
        let mut header = [0u8; 5];
        input.read_exact(&mut header)?;
        let with_reminder = &header[..4] == WITH_REMINDER;
        ensure!(
            with_reminder || &header[..4] == MAGIC,
            "Invalid restart data"
        );
        let mode = match header[4] {
            1 => Mode::Terminal,
            2 => Mode::Website,
            3 => Mode::Both,
            _ => anyhow::bail!("Invalid restart mode"),
        };
        let mut access = Access::new(mode);
        let mut deadline = [0; 8];
        input.read_exact(&mut deadline)?;
        access.resume_lock(u64::from_le_bytes(deadline));
        let mut seed = Zeroizing::new([0; 32]);
        input.read_exact(seed.as_mut())?;
        if mode.files() {
            let mut key = Zeroizing::new([0; 32]);
            input.read_exact(key.as_mut())?;
            access.key = Some(vault::resume(verifier, key)?);
        }
        let mut len = [0; 2];
        input.read_exact(&mut len)?;
        let len = u16::from_le_bytes(len) as usize;
        ensure!(len <= MAX_BITMAP, "Invalid slot list");
        let mut stopped = vec![0; len];
        input.read_exact(&mut stopped)?;
        if with_reminder {
            let mut size = [0];
            input.read_exact(&mut size)?;
            ensure!(
                mode.files() && (72..=168).contains(&size[0]),
                "Invalid reminder"
            );
            let mut sealed = vec![0; size[0] as usize];
            input.read_exact(&mut sealed)?;
            access.reminder = Some(sealed);
        }
        Ok(Self {
            access,
            seed,
            stopped,
        })
    }

    pub fn read(verifier: &str) -> Result<Self> {
        use std::io::IsTerminal;
        ensure!(
            !io::stdin().is_terminal(),
            "A restart requires a running updater"
        );
        let session = Self::receive(io::stdin().lock(), verifier)?;
        if session.access.mode.files() {
            restore_console_input();
        }
        Ok(session)
    }

    pub(crate) fn command(&self, exe: &Path) -> Result<Command> {
        // Bounded to 632 bytes on supported platforms. Closing the
        // writer before launch makes a truncated handoff fail rather than hang.
        let (reader, writer) = io::pipe()?;
        self.send(writer)?;
        let mut cmd = Command::new(exe);
        cmd.stdin(reader);
        #[cfg(windows)]
        if self.access.mode == Mode::Website {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
        }
        Ok(cmd)
    }
}

#[cfg(unix)]
fn restore_console_input() {
    use std::os::fd::AsRawFd;
    if let Ok(tty) = std::fs::File::open("/dev/tty") {
        // SAFETY: duplicate an open tty onto the now-consumed stdin pipe.
        unsafe {
            libc::dup2(tty.as_raw_fd(), libc::STDIN_FILENO);
        }
    }
}
#[cfg(windows)]
fn restore_console_input() {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    if let Ok(console) = std::fs::File::options()
        .read(true)
        .write(true)
        .open("CONIN$")
    {
        // SAFETY: transfer the console handle to the process for its lifetime.
        unsafe {
            SetStdHandle(-10i32 as u32, console.into_raw_handle());
        }
    }
}

// rpassword saves and restores the mode it sees on entry. If we inherited
// its hidden-input mode, normal line editing and Ctrl+C would remain disabled.
#[cfg(unix)]
pub fn finish_interrupted_prompt() {
    let mut attrs = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: only read attributes after tcgetattr initialized them.
    unsafe {
        if libc::tcgetattr(libc::STDIN_FILENO, attrs.as_mut_ptr()) == 0 {
            let mut attrs = attrs.assume_init();
            let normal = libc::ECHO | libc::ICANON | libc::ISIG;
            if attrs.c_lflag & normal == 0 {
                attrs.c_lflag |= normal;
                libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &attrs);
            }
        }
    }
}

#[cfg(windows)]
pub fn finish_interrupted_prompt() {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(handle: *mut std::ffi::c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut std::ffi::c_void, mode: u32) -> i32;
    }
    let stdin = io::stdin();
    let handle = stdin.as_raw_handle();
    let mut mode = 0;
    // SAFETY: the handle belongs to stdin and the mode pointer is writable.
    unsafe {
        if GetConsoleMode(handle, &mut mode) != 0 && mode == 1 {
            SetConsoleMode(handle, mode | 2 | 4); // ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_pipe_reconnect() -> Result<()> {
        const CHILD: &str = "MESSAGE_SAVER_TEST_PIPE";
        if let Ok(expected) = std::env::var(CHILD) {
            let session = Session::read(&std::fs::read_to_string("verifier")?)?;
            assert_eq!(format!("{:?}", session.access.mode), expected);
            assert_eq!(session.access.key.is_some(), session.access.mode.files());
            assert!(!*session.bots(2)[1].health.control.borrow());
            println!("received restart");
            return Ok(());
        }
        let folder = tempfile::tempdir()?;
        let (verifier, key) = vault::register("synthetic-test-key")?;
        std::fs::write(folder.path().join("verifier"), verifier)?;
        for mode in [Mode::Terminal, Mode::Website, Mode::Both] {
            let mut access = Access::new(mode);
            if mode.files() {
                access.key = Some(key.clone());
            }
            let mut session = Session::initial(access);
            session.stopped = vec![2];
            let output = session
                .command(&std::env::current_exe()?)?
                .current_dir(folder.path())
                .env(CHILD, format!("{mode:?}"))
                .args([
                    "--exact",
                    "restart::tests::child_pipe_reconnect",
                    "--nocapture",
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .output()?;
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("received restart"));
        }
        Ok(())
    }

    #[test]
    fn modes_key_lock_and_stopped_slots_survive() -> Result<()> {
        let (verifier, key) = vault::register("synthetic-test-key")?;
        let message = vault::seal(&key, "123", b"before")?;
        for mode in [Mode::Terminal, Mode::Website, Mode::Both] {
            let mut access = Access::new(mode);
            if mode.files() {
                access.key = Some(key.clone());
                access.resume_lock(1);
            }
            let mut session = Session::initial(access);
            let mut bots = session.bots(10);
            bots[1].command("stop");
            bots[9].command("stop");
            session.remember(&bots)?;
            let mut packet = Zeroizing::new(Vec::new());
            session.send(&mut *packet)?;
            assert!(Session::receive(&packet[..packet.len() - 1], &verifier).is_err());
            let after = Session::receive(&packet[..], &verifier)?;
            assert_eq!(after.access.mode, mode);
            assert_eq!(after.seed, session.seed);
            let bots = after.bots(10);
            assert!(*bots[0].health.control.borrow());
            assert!(!*bots[1].health.control.borrow());
            assert!(!*bots[9].health.control.borrow());
            if mode.files() {
                assert!(!after.access.unlocked());
                assert_eq!(
                    vault::open(after.access.key.as_ref().unwrap(), "123", &message)?,
                    b"before"
                );
                packet[45] ^= 1;
                assert!(Session::receive(&packet[..], &verifier).is_err());
            } else {
                assert!(after.access.key.is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn reminder_is_sealed_and_old_pipes_still_load() -> Result<()> {
        let input = "test-private-reminder-32-chars-0123456789";
        let (v, key) = vault::register(input)?;
        let mut access = Access::new(Mode::Both);
        access.key = Some(key.clone());
        let mut s = Session::initial(access);
        let mut old = vec![];
        s.send(&mut old)?;
        assert!(Session::receive(&old[..], &v)?.access.reminder.is_none());
        s.access.reminder = Some(vault::seal(&key, vault::REMINDER, input.as_bytes())?);
        let mut pipe = vec![];
        s.send(&mut pipe)?;
        assert!(!pipe.windows(input.len()).any(|v| v == input.as_bytes()));
        let current = Session::receive(&pipe[..], &v)?;
        assert_eq!(
            vault::open(&key, vault::REMINDER, &current.access.reminder.unwrap())?,
            input.as_bytes()
        );
        assert!(Session::receive(&pipe[..pipe.len() - 1], &v).is_err());
        Ok(())
    }
}
