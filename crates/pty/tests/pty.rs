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
