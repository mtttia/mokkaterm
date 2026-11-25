# Verifica milestone 0.1

Ambiente: 2026-11-25, macOS Darwin ARM64, Rust/Cargo 1.96.0. I test usano un processo controllato `/bin/sh`, non una shell interattiva.

- `cargo fmt --all -- --check`: superato.
- `cargo test --workspace --offline`: superato; un test di integrazione ha verificato input e output effettivi, resize 31×97 osservato tramite `stty`, e uscita del figlio con timeout.
- `cargo clippy --workspace --all-targets --offline -- -D warnings`: superato.

Non verificati: shell interattiva e prompt dell'utente, Ctrl-C/Ctrl-D, job control e discendenti, cleanup alla chiusura della finestra, parser VT e risposte, colori, finestra GPUI, input e resize della GUI, Linux/Wayland/X11 e macOS Intel. Nessuna misura prestazionale. La definition of done della 0.1 non è soddisfatta.
