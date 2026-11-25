# MokkaTerm — spike 0.1

Progetto iniziale di un emulatore di terminale; [project.md](project.md) è la specifica di riferimento. La milestone 0.1 è **in corso**: questo workspace contiene solo uno spike PTY, non un'applicazione utilizzabile.

## Prerequisiti e verifica

Rust stable e Cargo; per i test PTY Unix servono `/bin/sh` e `stty`. Su macOS ARM64 è stato usato Rust 1.96.0. Per scaricare le dipendenze serve accesso a crates.io.

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Non esiste ancora un comando per aprire una finestra: GUI, shell interattiva, parser VT e rendering sono da realizzare. L'esito e il perimetro delle verifiche sono in [docs/validation-0.1.md](docs/validation-0.1.md); decisioni e piano sono in [docs/adr/0001-stack.md](docs/adr/0001-stack.md).
