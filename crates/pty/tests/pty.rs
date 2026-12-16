#![cfg(unix)]

use mokkaterm_pty::PtySession;
use portable_pty::{CommandBuilder, PtySize};
use std::{
    io::{Read, Write},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[test]
fn real_pty_transfers_input_and_output_and_resizes() -> anyhow::Result<()> {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "read line; printf 'received:%s\\n' \"$line\"; stty size",
    ]);
    let mut session = PtySession::spawn(command, PtySize::default())?;
    let size = PtySize {
        rows: 31,
        cols: 97,
        ..PtySize::default()
    };
    session.resize(size)?;
    assert_eq!(session.size()?.rows, 31);
    assert_eq!(session.size()?.cols, 97);
    let mut reader = session.reader()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut output = Vec::new();
        let mut buf = [0; 1024];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            output.extend_from_slice(&buf[..n]);
            if output.windows(b"31 97".len()).any(|w| w == b"31 97") {
                break;
            }
        }
        let _ = tx.send(output);
    });
    let mut writer = session.take_writer()?;
    writer.write_all(b"hello\n")?;
    writer.flush()?;
    let output = rx.recv_timeout(Duration::from_secs(5))?;
    let output = String::from_utf8_lossy(&output);
    assert!(output.contains("received:hello"), "{output:?}");
    assert!(output.contains("31 97"), "{output:?}");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = session.try_wait()? {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(Instant::now() < deadline, "child did not exit");
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[test]
fn terminal_response_returns_to_pty_process() -> anyhow::Result<()> {
    use alacritty_terminal::event::Event;
    use mokkaterm_terminal::{Size, Terminal};

    let mut command = CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "stty -echo; printf '\\033[6n'; IFS= read -r response; [ \"$response\" = \"$(printf '\\033[1;1R')\" ] && printf 'response-ok'",
    ]);
    let mut session = PtySession::spawn(command, PtySize::default())?;
    let mut reader = session.reader()?;
    let mut writer = session.take_writer()?;
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(4);
    thread::spawn(move || {
        let mut buf = [0; 1024];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .ok_or_else(|| anyhow::anyhow!("invalid terminal size"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut observed = Vec::new();
    loop {
        let bytes = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
        observed.extend_from_slice(&bytes);
        for event in terminal.advance(&bytes) {
            if let Event::PtyWrite(response) = event {
                writer.write_all(response.as_bytes())?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        if observed
            .windows(b"response-ok".len())
            .any(|w| w == b"response-ok")
        {
            break;
        }
    }
    loop {
        if let Some(status) = session.try_wait()? {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(Instant::now() < deadline, "child did not exit");
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[test]
fn ctrl_c_reaches_foreground_process_on_real_pty() -> anyhow::Result<()> {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "trap 'printf interrupted; exit 0' INT; printf ready; while :; do :; done",
    ]);
    let mut session = PtySession::spawn(command, PtySize::default())?;
    let mut reader = session.reader()?;
    let mut writer = session.take_writer()?;
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
    thread::spawn(move || {
        let mut buffer = [0; 512];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 || tx.send(buffer[..count].to_vec()).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut output = Vec::new();
    while !output.windows(5).any(|bytes| bytes == b"ready") {
        output.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
    }
    writer.write_all(b"\x03")?;
    writer.flush()?;
    while !output.windows(11).any(|bytes| bytes == b"interrupted") {
        output.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
    }
    loop {
        if let Some(status) = session.try_wait()? {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(Instant::now() < deadline, "child did not exit after Ctrl-C");
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[test]
fn interactive_shell_executes_input_and_exits() -> anyhow::Result<()> {
    let mut command = CommandBuilder::new("/bin/sh");
    command.arg("-i");
    command.env("PS1", "mokka-test> ");
    let mut session = PtySession::spawn(command, PtySize::default())?;
    let mut reader = session.reader()?;
    let mut writer = session.take_writer()?;
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
    thread::spawn(move || {
        let mut buffer = [0; 512];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 || tx.send(buffer[..count].to_vec()).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut output = Vec::new();
    while !output.windows(12).any(|bytes| bytes == b"mokka-test> ") {
        output.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
    }
    // Split the marker in the command so terminal echo cannot satisfy the assertion.
    writer.write_all(b"printf 'mokka-%s\\n' 'shell-ok'\nexit\n")?;
    writer.flush()?;
    while !output.windows(14).any(|bytes| bytes == b"mokka-shell-ok") {
        output.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
    }
    loop {
        if let Some(status) = session.try_wait()? {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(Instant::now() < deadline, "shell did not exit");
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[test]
fn threaded_session_transfers_data_and_resize() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    let mut command = CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "read line; printf 'received:%s\\n' \"$line\"; stty size",
    ]);
    let mut session = Session::spawn(command, PtySize::default())?;
    let output_rx = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("output already taken"))?;
    session
        .resize(PtySize {
            rows: 32,
            cols: 98,
            ..PtySize::default()
        })
        .map_err(anyhow::Error::msg)?;
    session
        .write(b"hello\n".to_vec())
        .map_err(|error| anyhow::anyhow!("queue input: {error}"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut output = Vec::new();
    loop {
        match output_rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => output.extend(bytes),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => {}
            Output::Closed => break,
            Output::Exited(status) => assert!(status.success(), "{status}"),
        }
    }
    let output = String::from_utf8_lossy(&output);
    assert!(output.contains("received:hello"), "{output:?}");
    assert!(output.contains("32 98"), "{output:?}");
    Ok(())
}

#[test]
fn threaded_session_reaps_direct_child_after_drop() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "printf ready; while :; do :; done"]);
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("output unavailable"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("completion unavailable"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut bytes = Vec::new();
    while !bytes.windows(5).any(|window| window == b"ready") {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(chunk) => bytes.extend(chunk),
            Output::Error(error) => return Err(error.into()),
            Output::Exited(status) => anyhow::bail!("unexpected exit: {status}"),
            Output::Terminated => {}
            Output::Closed => anyhow::bail!("PTY closed before child was ready"),
        }
    }
    drop(session);
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
fn threaded_session_and_engine_exchange_terminal_response() -> anyhow::Result<()> {
    use alacritty_terminal::event::Event;
    use mokkaterm_pty::threaded::{Output, Session};
    use mokkaterm_terminal::{Size, Terminal};
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "stty -echo; printf '\\033[6n'; IFS= read -r response; [ \"$response\" = \"$(printf '\\033[1;1R')\" ] && printf 'threaded-ok'"]);
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("output unavailable"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("completion unavailable"))?;
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .ok_or_else(|| anyhow::anyhow!("invalid terminal size"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut bytes = Vec::new();
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(chunk) => {
                bytes.extend_from_slice(&chunk);
                for event in terminal.advance(&chunk) {
                    if let Event::PtyWrite(response) = event {
                        let mut response = response.into_bytes();
                        response.push(b'\n');
                        session
                            .write(response)
                            .map_err(|e| anyhow::anyhow!("response queue: {e}"))?;
                    }
                }
            }
            Output::Error(error) => return Err(error.into()),
            Output::Exited(status) => assert!(status.success(), "{status}"),
            Output::Terminated => {}
            Output::Closed => break,
        }
    }
    assert!(bytes.windows(11).any(|w| w == b"threaded-ok"));
    drop(session);
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
fn vim_runs_and_exits_through_pty_without_a_window() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    use mokkaterm_terminal::{Size, Terminal};
    if !std::path::Path::new("/usr/bin/vim").exists() {
        return Ok(());
    }
    let mut command = CommandBuilder::new("/usr/bin/vim");
    command.args(["-Nu", "NONE", "-i", "NONE", "-n"]);
    command.env("TERM", "vt100");
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing output"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing completion"))?;
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .ok_or_else(|| anyhow::anyhow!("bad size"))?;
    let first = output.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    match first {
        Output::Bytes(bytes) => {
            terminal.advance(&bytes);
        }
        other => anyhow::bail!("vim did not start: {other:?}"),
    }
    session
        .write(b"\x1b:q!\r".to_vec())
        .map_err(|e| anyhow::anyhow!("queue input: {e}"))?;
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
            }
            Output::Exited(status) => assert!(status.success(), "{status}"),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => {}
            Output::Closed => break,
        }
    }
    drop(session);
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
fn less_reads_fixture_and_exits_through_pty() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    use mokkaterm_terminal::{Size, Terminal};
    if !std::path::Path::new("/usr/bin/less").exists() {
        return Ok(());
    }
    let mut fixture = tempfile::NamedTempFile::new()?;
    for line in 0..100 {
        writeln!(fixture, "fixture line {line}")?;
    }
    fixture.flush()?;
    let mut command = CommandBuilder::new("/usr/bin/less");
    command.arg(fixture.path());
    command.env("TERM", "vt100");
    command.env_remove("LESS");
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing output"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing completion"))?;
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .ok_or_else(|| anyhow::anyhow!("bad size"))?;
    let mut received = Vec::new();
    while !received.windows(14).any(|chunk| chunk == b"fixture line 0") {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
                received.extend(bytes);
            }
            other => anyhow::bail!("less did not display fixture: {other:?}"),
        }
    }
    session
        .write(b"q".to_vec())
        .map_err(|e| anyhow::anyhow!("queue input: {e}"))?;
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
            }
            Output::Exited(status) => assert!(status.success(), "{status}"),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => {}
            Output::Closed => break,
        }
    }
    drop(session);
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
fn independent_sessions_receive_output_without_cross_talk() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    let mut first_cmd = CommandBuilder::new("/bin/sh");
    first_cmd.args(["-c", "read line; printf 'first:%s' \"$line\""]);
    let mut second_cmd = CommandBuilder::new("/bin/sh");
    second_cmd.args(["-c", "read line; printf 'second:%s' \"$line\""]);
    let mut first = Session::spawn(first_cmd, PtySize::default())?;
    let mut second = Session::spawn(second_cmd, PtySize::default())?;
    let first_output = first
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing first output"))?;
    let second_output = second
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing second output"))?;
    let first_done = first
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing first completion"))?;
    let second_done = second
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing second completion"))?;
    first
        .write(b"alpha\n".to_vec())
        .map_err(|e| anyhow::anyhow!("first input: {e}"))?;
    second
        .write(b"beta\n".to_vec())
        .map_err(|e| anyhow::anyhow!("second input: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut outputs = [Vec::new(), Vec::new()];
    for (index, receiver) in [first_output, second_output].iter().enumerate() {
        loop {
            match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
                Output::Bytes(bytes) => outputs[index].extend(bytes),
                Output::Error(error) => return Err(error.into()),
                Output::Exited(status) => assert!(status.success(), "{status}"),
                Output::Terminated => {}
                Output::Closed => break,
            }
        }
    }
    assert!(outputs[0].windows(11).any(|w| w == b"first:alpha"));
    assert!(!outputs[0].windows(6).any(|w| w == b"second"));
    assert!(outputs[1].windows(11).any(|w| w == b"second:beta"));
    assert!(!outputs[1].windows(5).any(|w| w == b"first"));
    drop(first);
    drop(second);
    first_done.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    second_done.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
#[ignore = "uses locally installed Oh My Zsh and Oh My Posh theme; run explicitly"]
fn zsh_with_oh_my_zsh_and_oh_my_posh_initializes_on_pty() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    use mokkaterm_terminal::{Size, Terminal};
    let home = match std::env::var_os("HOME") {
        Some(home) => std::path::PathBuf::from(home),
        None => return Ok(()),
    };
    let omz = home.join(".oh-my-zsh/oh-my-zsh.sh");
    let theme = home.join(".posh-themes/equinox/equinox.omp.json");
    let omp = std::path::Path::new("/opt/homebrew/bin/oh-my-posh");
    if !std::path::Path::new("/bin/zsh").exists()
        || !omz.exists()
        || !theme.exists()
        || !omp.exists()
    {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    std::fs::write(
        dir.path().join(".zshrc"),
        r#"
zstyle ':omz:update' mode disabled
ZSH="$HOME/.oh-my-zsh"
ZSH_THEME="robbyrussell"
plugins=()
ZSH_DISABLE_COMPFIX=true
source "$ZSH/oh-my-zsh.sh"
eval "$(/opt/homebrew/bin/oh-my-posh init zsh --config "$HOME/.posh-themes/equinox/equinox.omp.json")"
print -r -- 'MOKKA_CONFIG_READY'
"#,
    )?;
    let mut command = CommandBuilder::new("/bin/zsh");
    command.arg("-i");
    command.env("ZDOTDIR", dir.path());
    command.env("ZSH_CACHE_DIR", dir.path());
    command.env("XDG_CACHE_HOME", dir.path());
    command.env_remove("ZSH_CUSTOM");
    command.env_remove("ZSH_COMPDUMP");
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "MokkaTerm");
    command.env("HISTFILE", dir.path().join("history"));
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing PTY output"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing completion"))?;
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .ok_or_else(|| anyhow::anyhow!("invalid terminal size"))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut text = Vec::new();
    while !text
        .windows(b"MOKKA_CONFIG_READY".len())
        .any(|s| s == b"MOKKA_CONFIG_READY")
    {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
                text.extend(bytes);
            }
            other => anyhow::bail!("zsh initialization stopped: {other:?}"),
        }
    }
    session
        .write(b"print -r -- MOKKA_''COMMAND_OK\nexit\n".to_vec())
        .map_err(|_| anyhow::anyhow!("cannot send shell input"))?;
    while !text
        .windows(b"MOKKA_COMMAND_OK".len())
        .any(|s| s == b"MOKKA_COMMAND_OK")
    {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
                text.extend(bytes);
            }
            Output::Exited(status) => anyhow::bail!("zsh exited before command: {status}"),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => {}
            Output::Closed => anyhow::bail!("zsh closed before command"),
        }
    }
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => {
                terminal.advance(&bytes);
            }
            Output::Exited(status) => assert!(status.success(), "{status}"),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => {}
            Output::Closed => break,
        }
    }
    drop(session);
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    Ok(())
}

#[test]
fn termination_notification_survives_output_backpressure() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    let mut command = CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "i=0; while [ $i -lt 8000 ]; do printf '123456789abcdef\\n'; i=$((i+1)); done",
    ]);
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing output"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("missing completion"))?;
    // Allow the bounded output queue to fill before consuming it.
    thread::sleep(Duration::from_millis(100));
    let deadline = Instant::now() + Duration::from_secs(10);
    let (mut closed, mut terminated, mut bytes) = (false, false, 0usize);
    while !closed || !terminated {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(chunk) => bytes += chunk.len(),
            Output::Error(error) => return Err(error.into()),
            Output::Exited(status) => assert!(status.success(), "{status}"),
            Output::Closed => closed = true,
            Output::Terminated => terminated = true,
        }
    }
    completion.recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
    assert!(bytes >= 128_000, "lost output: {bytes} bytes");
    Ok(())
}

#[test]
fn termination_notification_is_not_sent_while_shell_is_waiting() -> anyhow::Result<()> {
    use mokkaterm_pty::threaded::{Output, Session};
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "read line"]);
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing output"))?;
    let deadline = Instant::now() + Duration::from_millis(150);
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
            Ok(Output::Terminated) => anyhow::bail!("session reported terminated while waiting"),
            Ok(Output::Error(error)) => return Err(error.into()),
            Ok(_) => {}
            Err(error) => return Err(error.into()),
        }
    }
    session
        .write(b"exit\n".to_vec())
        .map_err(|error| anyhow::anyhow!("write: {error}"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Terminated => break,
            Output::Error(error) => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn tab_activity_distinguishes_idle_foreground_and_background_jobs() -> anyhow::Result<()> {
    use mokkaterm_pty::{
        activity::{Activity, tab_activity, tabs_activity},
        threaded::{Output, Session},
    };
    if !std::path::Path::new("/bin/zsh").exists() {
        return Ok(());
    }
    let mut command = CommandBuilder::new("/bin/zsh");
    command.args(["-f", "-i"]);
    command.env("TERM", "xterm-256color");
    command.env("PROMPT", "MOKKA_READY> ");
    let mut session = Session::spawn(command, PtySize::default())?;
    let pid = session.process_id();
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("missing output"))?;
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut data = Vec::new();
    while !data
        .windows(b"MOKKA_READY> ".len())
        .any(|w| w == b"MOKKA_READY> ")
    {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => data.extend(bytes),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => anyhow::bail!("shell exited before prompt"),
            _ => {}
        }
    }
    fn wait_for(pid: Option<u32>, expected: Activity, deadline: Instant) -> anyhow::Result<()> {
        loop {
            let observed = tab_activity(&[pid]);
            if observed == expected {
                return Ok(());
            }
            anyhow::ensure!(
                Instant::now() < deadline,
                "expected {expected:?}, observed {observed:?}"
            );
            thread::sleep(Duration::from_millis(30));
        }
    }
    wait_for(pid, Activity::Idle, deadline).map_err(|e| anyhow::anyhow!("initial: {e}"))?;
    let mut direct_command = CommandBuilder::new("/bin/sleep");
    direct_command.arg("2");
    let direct = Session::spawn(direct_command, PtySize::default())?;
    loop {
        if tab_activity(&[pid, direct.process_id()]) == Activity::Busy {
            // One snapshot, one result per tab: only the tab holding `sleep` is busy.
            let per_tab = tabs_activity(&[vec![pid], vec![direct.process_id()], vec![None]]);
            assert_eq!(
                per_tab,
                [Activity::Idle, Activity::Busy, Activity::Unknown],
                "per-tab activity"
            );
            break;
        }
        anyhow::ensure!(
            Instant::now() < deadline,
            "active pane in tab was not detected"
        );
        thread::sleep(Duration::from_millis(30));
    }
    drop(direct);
    session
        .write(b"sleep 2\n".to_vec())
        .map_err(|e| anyhow::anyhow!("write: {e}"))?;
    wait_for(pid, Activity::Busy, deadline).map_err(|e| anyhow::anyhow!("foreground: {e}"))?;
    session
        .write(vec![3])
        .map_err(|e| anyhow::anyhow!("interrupt: {e}"))?;
    wait_for(pid, Activity::Idle, deadline)
        .map_err(|e| anyhow::anyhow!("after foreground: {e}"))?;
    let mut after_interrupt = Vec::new();
    while !after_interrupt
        .windows(b"MOKKA_READY> ".len())
        .any(|w| w == b"MOKKA_READY> ")
    {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => after_interrupt.extend(bytes),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => anyhow::bail!("shell exited after interrupt"),
            _ => {}
        }
    }
    session
        .write(b"sleep 2 &\n".to_vec())
        .map_err(|e| anyhow::anyhow!("write: {e}"))?;
    let mut background_prompt = Vec::new();
    while !background_prompt
        .windows(b"MOKKA_READY> ".len())
        .any(|w| w == b"MOKKA_READY> ")
    {
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
            Output::Bytes(bytes) => background_prompt.extend(bytes),
            Output::Error(error) => return Err(error.into()),
            Output::Terminated => anyhow::bail!("shell exited during background job"),
            _ => {}
        }
    }
    wait_for(pid, Activity::Busy, deadline).map_err(|e| anyhow::anyhow!("background: {e}"))?;
    session
        .write(b"kill %1\n".to_vec())
        .map_err(|e| anyhow::anyhow!("cleanup: {e}"))?;
    wait_for(pid, Activity::Idle, deadline).map_err(|e| anyhow::anyhow!("after cleanup: {e}"))?;
    Ok(())
}

#[test]
fn tab_activity_is_unknown_when_process_information_is_missing() {
    use mokkaterm_pty::activity::{Activity, tab_activity};
    assert_eq!(tab_activity(&[]), Activity::Unknown);
    assert_eq!(tab_activity(&[None]), Activity::Unknown);
    assert_eq!(tab_activity(&[Some(u32::MAX)]), Activity::Unknown);
}

/// Whether a process with this id still exists (a zombie counts).
fn exists(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process can be signalled.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Start `script` on a PTY and read the process id it prints on its first line.
fn spawn_printing_pid(script: &str) -> anyhow::Result<(PtySession, i32)> {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", script]);
    let session = PtySession::spawn(command, PtySize::default())?;
    let mut reader = session.reader()?;
    let (tx, rx) = mpsc::channel();
    // Like the application, keep reading until the end: on macOS a shell cannot finish
    // exiting while its output is not being read.
    thread::spawn(move || {
        let mut text = String::new();
        let mut sent = false;
        let mut buf = [0; 256];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            if !sent {
                text.push_str(&String::from_utf8_lossy(&buf[..n]));
                if text.contains('\n') {
                    sent = true;
                    let _ = tx.send(text.clone());
                }
            }
        }
    });
    let text = rx.recv_timeout(Duration::from_secs(5))?;
    let pid = text.trim().parse::<i32>()?;
    assert!(exists(pid), "the background job should be running");
    Ok((session, pid))
}

fn wait_gone(pid: i32, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while exists(pid) {
        assert!(
            Instant::now() < deadline,
            "{what} (pid {pid}) is still running"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn closing_a_session_ends_background_jobs() -> anyhow::Result<()> {
    let (session, job) = spawn_printing_pid("sleep 300 & echo $!; wait")?;
    drop(session);
    wait_gone(job, "the background job");
    Ok(())
}

#[test]
fn closing_a_session_kills_programs_that_ignore_the_hangup() -> anyhow::Result<()> {
    let (session, job) = spawn_printing_pid("nohup sleep 300 >/dev/null 2>&1 & echo $!; wait")?;
    drop(session);
    wait_gone(job, "the nohup job");
    Ok(())
}

#[test]
fn jobs_left_behind_by_an_exited_shell_are_ended_too() -> anyhow::Result<()> {
    // The shell exits at once. With job control its job has a process group of its own, which
    // the kernel does not hang up when the session leader exits: an orphan of the session.
    let (mut session, job) = spawn_printing_pid("set -m; sleep 300 >/dev/null 2>&1 & echo $!")?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while session.try_wait()?.is_none() {
        assert!(Instant::now() < deadline, "the shell did not exit");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(exists(job), "the orphan outlives its shell");
    drop(session);
    wait_gone(job, "the orphaned job");
    Ok(())
}

#[test]
fn processes_of_other_sessions_are_left_alone() -> anyhow::Result<()> {
    // `setsid` starts its own session, as a daemon would; the job is not a descendant of
    // the shell by the time it runs, so closing the session must not touch it.
    let mut daemon = std::process::Command::new("/bin/sh")
        .args(["-c", "exec sleep 300"])
        .spawn()?;
    let (session, _job) = spawn_printing_pid("sleep 300 & echo $!; wait")?;
    drop(session);
    assert!(
        daemon.try_wait()?.is_none(),
        "an unrelated process was ended"
    );
    daemon.kill()?;
    daemon.wait()?;
    Ok(())
}

/// Set for the copy of this test binary that stands in for an agent.
const STAND_IN: &str = "MOKKATERM_STAND_IN";

/// Not a test of its own: the program started by `an_agent_running_in_a_shell_is_found`.
#[test]
fn stands_in_for_an_agent() {
    if std::env::var_os(STAND_IN).is_some() {
        thread::sleep(Duration::from_secs(300));
    }
}

#[test]
fn an_agent_running_in_a_shell_is_found() -> anyhow::Result<()> {
    use mokkaterm_pty::activity::{Agent, shells_agents};
    // A program called `claude`, as the native binary is, started by a shell, and a shell
    // with nothing of the kind. The program is a copy of this test binary: unlike a copy
    // of a system program, it runs without being signed again.
    let dir = tempfile::tempdir()?;
    let program = dir.path().join("claude");
    std::fs::copy(std::env::current_exe()?, &program)?;
    let script = format!(
        "{STAND_IN}=1 '{}' --exact stands_in_for_an_agent >/dev/null 2>&1 & echo $!; wait",
        program.display()
    );
    let (agent_shell, _job) = spawn_printing_pid(&script)?;
    let (plain_shell, _other) = spawn_printing_pid("sleep 300 & echo $!; wait")?;
    let shells = [agent_shell.process_id(), plain_shell.process_id(), None];
    let expected = vec![Some(Agent::Claude), None, None];
    // The pid is printed as soon as the shell has forked, which can be before the forked
    // process has become the program: look again until it has.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut found = shells_agents(&shells);
    while found != expected && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
        found = shells_agents(&shells);
    }
    assert_eq!(found, expected);
    drop(agent_shell);
    drop(plain_shell);
    Ok(())
}
