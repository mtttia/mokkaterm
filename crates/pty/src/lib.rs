//! Small PTY ownership spike. The terminal engine and UI are not connected yet.

use anyhow::{Context, Result};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};

/// Owns the PTY master and its directly spawned child.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
}

impl PtySession {
    /// Spawn a process on a real PTY. The caller chooses the executable and arguments.
    pub fn spawn(command: CommandBuilder, size: PtySize) -> Result<Self> {
        let pair = native_pty_system().openpty(size).context("opening PTY")?;
        let child = pair
            .slave
            .spawn_command(command)
            .context("spawning PTY child")?;
        drop(pair.slave);
        Ok(Self {
            master: pair.master,
            child,
        })
    }

    pub fn reader(&self) -> Result<Box<dyn Read + Send>> {
        self.master.try_clone_reader().context("cloning PTY reader")
    }

    pub fn take_writer(&self) -> Result<Box<dyn Write + Send>> {
        self.master.take_writer().context("taking PTY writer")
    }

    pub fn resize(&self, size: PtySize) -> Result<()> {
        self.master.resize(size).context("resizing PTY")
    }

    pub fn size(&self) -> Result<PtySize> {
        self.master.get_size().context("reading PTY size")
    }

    pub fn try_wait(&mut self) -> Result<Option<portable_pty::ExitStatus>> {
        self.child.try_wait().context("waiting for PTY child")
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        // Reap the direct child even when the session is abandoned. Descendant and
        // foreground process-group shutdown still needs a platform-specific policy.
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
