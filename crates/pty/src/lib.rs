//! Small PTY ownership spike. The terminal engine and UI are not connected yet.

use anyhow::{Context, Result};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};

pub mod activity;
pub mod tree;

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

    pub fn process_id(&self) -> Option<u32> {
        self.child.process_id()
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        // End what the shell left running (background jobs, programs that ignore the
        // hang-up) before the shell itself, then reap the direct child even when the
        // session is abandoned. The shell may already be gone: its session is not.
        if let Some(pid) = self.child.process_id() {
            tree::terminate_session(pid);
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// A PTY session whose blocking reads, writes and child cleanup run off the caller's thread.
///
/// The output queue applies backpressure to the reader; callers must consume it while
/// the session is active. A full input queue is reported instead of dropping input.
pub mod threaded {
    use super::PtySession;
    use anyhow::{Context, Result};
    use portable_pty::{CommandBuilder, PtySize};
    use std::{
        io::{ErrorKind, Read, Write},
        sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError},
        thread,
        time::Duration,
    };

    const OUTPUT_QUEUE: usize = 16;
    const INPUT_QUEUE: usize = 64;
    const READ_SIZE: usize = 4096;

    /// `Closed` means the reader stopped; `Terminated` means the controller
    /// stopped and the direct child has been reaped. Their order is not guaranteed.
    #[derive(Debug)]
    pub enum Output {
        Bytes(Vec<u8>),
        Error(std::io::Error),
        Exited(portable_pty::ExitStatus),
        Closed,
        Terminated,
    }

    enum Command {
        Write(Vec<u8>),
        Resize(PtySize),
    }

    pub struct Session {
        commands: SyncSender<Command>,
        output: Option<Receiver<Output>>,
        completion: Option<Receiver<()>>,
        process_id: Option<u32>,
    }

    impl Session {
        pub fn spawn(command: CommandBuilder, size: PtySize) -> Result<Self> {
            let pty = PtySession::spawn(command, size)?;
            let process_id = pty.process_id();
            let mut reader = pty.reader()?;
            let mut writer = pty.take_writer()?;
            let (output_tx, output) = mpsc::sync_channel(OUTPUT_QUEUE);
            let (commands, command_rx) = mpsc::sync_channel(INPUT_QUEUE);
            let (finished, completion) = mpsc::sync_channel(1);
            let errors = output_tx.clone();
            thread::Builder::new()
                .name("pty-reader".into())
                .spawn(move || {
                    let mut buffer = [0; READ_SIZE];
                    loop {
                        match reader.read(&mut buffer) {
                            Ok(0) => break,
                            Ok(count) => {
                                if output_tx
                                    .send(Output::Bytes(buffer[..count].to_vec()))
                                    .is_err()
                                {
                                    return;
                                }
                            }
                            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                            // On Unix some PTYs report EIO instead of EOF after slave closure.
                            Err(error) if error.raw_os_error() == Some(5) => break,
                            Err(error) => {
                                let _ = output_tx.send(Output::Error(error));
                                break;
                            }
                        }
                    }
                    let _ = output_tx.send(Output::Closed);
                })
                .context("starting PTY reader")?;
            thread::Builder::new()
                .name("pty-controller".into())
                .spawn(move || {
                    // Dropping pty here reaps the direct child away from the UI thread.
                    let mut pty = pty;
                    loop {
                        match pty.try_wait() {
                            Ok(Some(status)) => {
                                let _ = errors.try_send(Output::Exited(status));
                                break;
                            }
                            Ok(None) => {}
                            Err(error) => {
                                let _ = errors.send(Output::Error(std::io::Error::other(error)));
                                break;
                            }
                        }
                        let command = match command_rx.recv_timeout(Duration::from_millis(250)) {
                            Ok(command) => command,
                            Err(RecvTimeoutError::Timeout) => continue,
                            Err(RecvTimeoutError::Disconnected) => break,
                        };
                        let result = match command {
                            Command::Write(bytes) => {
                                writer.write_all(&bytes).map_err(anyhow::Error::from)
                            }
                            Command::Resize(size) => pty.resize(size),
                        };
                        if let Err(error) = result {
                            let _ = errors.send(Output::Error(std::io::Error::other(error)));
                            break;
                        }
                    }
                    drop(writer);
                    drop(pty);
                    let _ = finished.send(());
                    // Never lose this lifecycle event when the output queue is full.
                    // The completion signal is sent first so reaping is not blocked
                    // by a consumer that temporarily stops reading output.
                    let _ = errors.send(Output::Terminated);
                })
                .context("starting PTY controller")?;
            Ok(Self {
                commands,
                output: Some(output),
                completion: Some(completion),
                process_id,
            })
        }

        /// Queue input without blocking. Retry the returned bytes on `Full`.
        pub fn write(&self, bytes: Vec<u8>) -> Result<(), TrySendError<Vec<u8>>> {
            self.commands
                .try_send(Command::Write(bytes))
                .map_err(|error| match error {
                    TrySendError::Full(Command::Write(bytes)) => TrySendError::Full(bytes),
                    TrySendError::Disconnected(Command::Write(bytes)) => {
                        TrySendError::Disconnected(bytes)
                    }
                    _ => unreachable!("only Write was sent"),
                })
        }

        pub fn resize(&self, size: PtySize) -> Result<(), &'static str> {
            self.commands
                .try_send(Command::Resize(size))
                .map_err(|error| match error {
                    TrySendError::Full(_) => "PTY command queue full",
                    TrySendError::Disconnected(_) => "PTY controller stopped",
                })
        }

        /// Resolves after the controller has stopped and reaped its direct child.
        pub fn take_completion(&mut self) -> Option<Receiver<()>> {
            self.completion.take()
        }

        pub fn take_output(&mut self) -> Option<Receiver<Output>> {
            self.output.take()
        }

        pub fn process_id(&self) -> Option<u32> {
            self.process_id
        }
    }
}
