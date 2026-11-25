# ADR 0001 — Stack e percorso dello spike 0.1

Stato: provvisorio, 2026-11-25. Riferimento: `project.md`.

## Decisione

Conservare i candidati Rust stable, GPUI, alacritty_terminal e portable-pty; non sono ancora stati validati insieme. Il primo crate isola un PTY e il figlio diretto, senza introdurre un event bus o altri crate vuoti. `portable-pty` è l'unico proprietario del PTY nello spike. La GUI non dovrà accedere ai suoi descrittori. Non viene scelta una licenza del progetto.

## Verifiche di fattibilità

- Rust 1.96.0, macOS ARM64; Xcode e tool Metal disponibili. `portable-pty` 0.9.0 (MIT) compila e comunica con un processo reale. L'API espone master, reader, writer, resize e wait: [documentazione](https://docs.rs/portable-pty/0.9.0/portable_pty/).
- `alacritty_terminal` 0.26.0 (Apache-2.0, Rust minimo dichiarato 1.85) espone `Term`, griglia, parser VTE e proprio backend PTY: [documentazione](https://docs.rs/alacritty_terminal/0.26.0/alacritty_terminal/). L'adattamento del parser, incluse le risposte al PTY, non è ancora provato. Non avviare contemporaneamente i due backend PTY.
- `gpui` 0.2.2 su crates.io dichiara Apache-2.0; GPUI è pre-1.0 e le API cambiano. La [documentazione corrente di upstream](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md) descrive anche `gpui_platform`, quindi va verificata rispetto alla versione effettivamente scelta, non assunta applicabile a 0.2.2. Finestra, rendering, input e build Linux non sono stati provati. macOS richiede tool Apple; Linux richiede backend Wayland/X11 e dipendenze di sistema.
- Licenze indicate dai metadati dei crate principali, non audit transitivo né giudizio di compatibilità con una licenza del progetto ancora da scegliere. Versioni e manutenzione vanno riesaminate quando ciascuna dipendenza viene effettivamente integrata.

## Piano incrementale

1. PTY reale, input/output, resize e test con timeout: primo spike realizzato; estendere a shell interattiva, segnali e cleanup di gruppi e discendenti.
2. Collegare parser e stato di `alacritty_terminal`, instradando le risposte al writer PTY; testare colori e sequenze con fixture. Stabilire buffering limitato, backpressure e cancellazione senza perdita di byte.
3. Validare versione e API GPUI, aprire una finestra e disegnare celle; collegare input, notifiche di aggiornamento e resize senza I/O sul thread UI.
4. Verificare Ctrl-C, uscita, chiusura, shell reali e cleanup; ripetere su Linux e documentare evidenze. Misurare prima di fissare soglie.

## Rischi aperti

Il `Drop` dello spike tenta terminazione e wait del solo figlio diretto e può bloccare; non garantisce terminazione dei job o dei discendenti. Il reader può restare bloccato finché altri processi detengono il PTY. Servono un protocollo di shutdown esplicito e test prima dell'uso GUI. Nessuna garanzia ancora per TERM/terminfo, input, Unicode, sicurezza delle sequenze, rendering o compatibilità delle piattaforme. Un cambio sostanziale di stack richiede motivazione e approvazione.
