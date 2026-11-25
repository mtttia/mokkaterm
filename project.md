# Terminal — Project Specification

> Stato: proposta architetturale iniziale. Nome provvisorio: Terminal.
> Questo documento è la fonte di riferimento per il coding agent. Le decisioni proposte devono essere validate tramite prototipi prima di diventare definitive.

## 1. Visione

Realizzare un emulatore di terminale desktop moderno, essenziale, veloce, multipiattaforma e modulare, orientato agli sviluppatori. Unire la semplicità di Ghostty, la modernità di Warp, il multiplexing di WezTerm e l'organizzazione di Zellij, senza replicarne necessariamente le interfacce.

Principi: keyboard-first, UI minimale, nessuna dipendenza obbligatoria da servizi cloud, rispetto delle configurazioni dell'utente, prestazioni misurabili, separazione tra GUI e motore. Open source è una direzione proposta; licenza e nome definitivo da concordare.

## 2. Piattaforme

- macOS: Apple Silicon e Intel, previa validazione delle versioni minime supportate.
- Linux: x86_64 e ARM64 come obiettivo; Wayland e X11. Test iniziali su Ubuntu, Fedora e Arch Linux.
- Windows non rientra nel perimetro iniziale.
- Non promettere compatibilità con ogni distribuzione prima di testarla. Definire una matrice di supporto documentata.

## 3. Requisiti funzionali MVP

### 3.1 Shell e processi

Avviare shell installate dall'utente tramite PTY reale, usando la shell predefinita del sistema o un profilo esplicito. Supportare Bash, Zsh, Fish, Nushell, PowerShell e altre shell compatibili con PTY. Rispettare modalità login/interattiva, PATH, ambiente, directory iniziale e file di configurazione. Non modificare automaticamente .zshrc, .bashrc o altri dotfile.

I comandi sono eseguiti dalla shell o dal sistema, non reimplementati dall'emulatore. `ls`, `cd`, `git`, `ssh`, `clear` devono funzionare quando disponibili. `cls` non è universale su Unix: documentare l'alias opzionale `alias cls=clear`, senza iniettarlo automaticamente.

Compatibilità con Oh My Zsh, Oh My Posh, Starship, Powerlevel10k e Nerd Fonts, se installati e configurati dall'utente. Gestire stdin/stdout/stderr attraverso il PTY, segnali, job control, processi figli, resize e terminazione. Non lasciare processi zombie.

### 3.2 Emulazione

- Sequenze ANSI/VT/xterm, colori 16/256/true color, attributi del testo.
- Buffer a celle, cursore, wrapping, scrollback limitabile, alternate screen.
- UTF-8, caratteri combinanti, caratteri wide, emoji e fallback dei font; verificare casi Unicode complessi.
- Selezione, copia/incolla, mouse reporting, bracketed paste, modalità tastiera e focus.
- TERM e terminfo coerenti con le capacità effettive; non dichiarare protocolli non supportati.
- Test con Vim/Neovim, htop, less, SSH, tmux, shell personalizzate e output ad alta frequenza.
- Gestire risposte del terminale verso il PTY, non soltanto il rendering dell'output.

### 3.3 GUI

Interfaccia desktop minimale, tema chiaro/scuro, font e dimensioni configurabili, sidebar richiudibile per workspace, tab bar, pannelli con separatori ridimensionabili, status bar discreta e opzionale. Il terminale deve poter occupare tutta la finestra. Supportare DPI scaling, IME, clipboard, focus e scorciatoie native della piattaforma. Nessuna AI o telemetria obbligatoria.

### 3.4 Multiplexing nativo

- Creare, chiudere, rinominare, riordinare e selezionare tab.
- Split orizzontali e verticali ricorsivi; ridimensionamento, focus tramite mouse/tastiera, chiusura e massimizzazione temporanea di un pane.
- Ogni sessione possiede PTY, processo shell e stato terminale indipendenti.
- Sessioni non visibili continuano a ricevere output mentre l'app è aperta.
- Propagare le dimensioni in righe/colonne al PTY quando cambia il layout.
- Conferma configurabile prima di chiudere sessioni attive.
- MVP: multiplexing grafico, non persistenza dei processi dopo chiusura dell'app. Futuro: daemon indipendente con IPC tramite Unix domain socket e detach/reattach.

### 3.5 Workspace

Gerarchia: Workspace → Tab → Layout → Pane → Session. Creare, rinominare, eliminare e cambiare workspace senza interrompere gli altri workspace attivi. Salvare nomi, ordine, layout, proporzioni, profili shell, directory e comandi di avvio esplicitamente configurati. Ripristinare la struttura all'avvio, non lo stato dei processi terminati. Non rieseguire automaticamente comandi recuperati dalla cronologia. La persistenza dei processi è una funzionalità distinta.

### 3.6 Configurazione

TOML per preferenze, temi, font, profili shell, scorciatoie, scrollback e comportamento della finestra. Serde per serializzazione. Directory appropriate a macOS e XDG su Linux. Valori predefiniti ragionevoli, validazione, errori leggibili e salvataggio atomico. Stato dei workspace separato dalle preferenze; schema versionato e migrazioni. Non salvare segreti o output del terminale per impostazione predefinita.

## 4. Stack tecnologico proposto

| Componente | Tecnologia candidata |
|---|---|
| Linguaggio | Rust stable |
| GUI | GPUI |
| Emulazione | alacritty_terminal |
| PTY | portable-pty |
| Concorrenza | thread e channel; Tokio se necessario |
| Configurazione | serde, toml |
| Logging | tracing |
| Plugin futuri | Wasmtime / WebAssembly |

Rust è preferito per sicurezza della memoria, concorrenza, controllo delle risorse e distribuzione nativa. Non implementare un parser VT o renderer GPU completo da zero nell'MVP. GPUI richiede un prototipo di rendering a celle, input, font e supporto macOS/Linux. Verificare API, versioni, licenze, manutenzione e interoperabilità di tutte le dipendenze. Non assumere che alacritty_terminal e portable-pty siano direttamente integrabili: definire un adapter per alimentare il parser e gestire gli eventi, oppure valutare il backend PTY di Alacritty se più adatto. Evitare due proprietari dello stesso PTY.

Alternative: Iced, egui, winit + wgpu; Tauri + xterm.js se la priorità diventa la velocità di prototipazione anziché una GUI Rust nativa. Documentare ogni cambio di stack in un ADR.

## 5. Architettura

```text
GUI (window, workspace, tab, pane, renderer)
                 ↕ commands / events / snapshots
Application Core (state, actions, orchestration)
       ├── Workspace / Layout Manager
       ├── Session Manager
       │     ├── Terminal Engine (parser, grid, modes)
       │     └── PTY Backend (process, read/write, resize)
       ├── Config / Persistence
       └── Plugin Host (future)
```

Flusso input: GUI → encoding secondo modalità terminale → PTY → shell/processo. Flusso output: PTY → parser → aggiornamento stato terminale → rendering GUI. Le risposte del parser ritornano al PTY. La GUI non interpreta comandi shell e non accede direttamente ai file descriptor.

I/O bloccante su thread dedicati; non bloccare il thread UI. Usare code con backpressure, batching degli aggiornamenti e notifiche di redraw. Non perdere byte del flusso PTY per ridurre il carico grafico. Limitare memoria e scrollback per sessione. Definire ownership, shutdown e cancellazione espliciti. Evitare lock mantenuti durante I/O o rendering.

### 5.1 Repository

```text
terminal/
├── Cargo.toml
├── Cargo.lock
├── project.md
├── crates/
│   ├── app/
│   ├── core/
│   ├── ui/
│   ├── terminal/
│   ├── pty/
│   ├── session/
│   ├── workspace/
│   ├── config/
│   ├── plugin-api/       # futuro
│   └── plugin-host/      # futuro
├── assets/
│   ├── icons/
│   └── themes/
├── tests/
├── docs/
│   └── adr/
├── README.md
└── LICENSE              # dopo decisione sulla licenza
```

Struttura obiettivo, non obbligo di creare subito crate vuoti. Iniziare con pochi moduli/crate coesi, estrarre componenti quando utile. Core indipendente dalla GUI; dipendenze senza cicli.

### 5.2 Modello dati

Identificatori stabili distinti per workspace, tab, pane e sessione. Un pane fa riferimento a una sessione; separare la vista dal ciclo di vita del processo.

```rust
enum Layout {
    Pane { pane_id: PaneId, session_id: SessionId },
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<Layout>,
        second: Box<Layout>,
    },
}
enum Axis { Horizontal, Vertical }
```

Schema illustrativo, non codice completo. Definire Horizontal come disposizione affiancata e Vertical come disposizione sovrapposta. Validare ratio, dimensioni minime, focus e rimozione dei nodi; collassare split con un solo figlio. Il modello persistito contiene descrittori di sessione, non handle PTY.

### 5.3 Eventi e comandi

Azioni tipizzate: CreateSession, CloseSession, WriteInput, ResizeSession, CreateTab, SplitPane, FocusPane, SwitchWorkspace, SaveLayout. Eventi: SessionStarted, TerminalUpdated, SessionExited, SessionError, LayoutChanged. Nomi indicativi; evitare un event bus generico prematuro. Testare la logica di layout senza GUI.

## 6. Plugin — fase futura

Estensioni per temi, Git, Docker, monitoraggio risorse, SSH manager, command palette e pannelli personalizzati. Prima introdurre punti di estensione dichiarativi: sidebar, status bar, menu, comandi e pannelli. Non consentire modifiche arbitrarie alla GUI o accesso diretto alle strutture interne.

Runtime candidato: Wasmtime con API versionata, manifest, capability esplicite, limiti di memoria/CPU, isolamento degli errori e permessi revocabili. Nessun accesso predefinito a filesystem, rete, processi, clipboard o contenuto delle sessioni. Le API host devono applicare i permessi; WASM da solo non garantisce sicurezza. Valutare WIT/component model e SDK dopo la stabilizzazione del core. Registry e marketplace esclusi dall'MVP.

## 7. Requisiti non funzionali

- UI reattiva anche con più sessioni e output intenso; misurare latenza input, startup, memoria e throughput prima di fissare soglie numeriche.
- Rendering efficiente, redraw su cambiamenti, niente polling aggressivo in idle.
- Robustezza contro output malformato, resize frequenti, shell che termina e configurazione corrotta.
- Sicurezza: trattare output PTY come input non fidato; limitare sequenze e buffer; policy esplicita per OSC 52, hyperlink, clipboard e paste multilinea. Nessuna esecuzione di comandi in risposta a output arbitrario.
- Accessibilità: navigazione da tastiera, focus visibile, contrasto, scaling; valutare supporto screen reader del framework.
- Privacy locale per default; log senza contenuti sensibili, comandi o variabili d'ambiente.
- Packaging macOS (.app, firma/notarizzazione per distribuzione) e Linux (formato iniziale da decidere dopo test).

## 8. Testing e criteri di accettazione

| Area | Criterio |
|---|---|
| PTY | Shell interattiva reale, input/output, Ctrl-C, Ctrl-D, job control, resize e cleanup verificati |
| Emulazione | Colori, Unicode, cursore, alternate screen e applicazioni TUI funzionanti |
| Shell | Bash/Zsh/Fish e almeno un prompt personalizzato verificati su piattaforme disponibili |
| Multiplexing | Tab e split indipendenti, focus corretto, resize propagato, output in background |
| Workspace | Salvataggio e ripristino layout, cambio workspace senza terminare sessioni |
| Config | Default, configurazione non valida e migrazione gestiti senza crash |
| Cross-platform | Build e smoke test su macOS e Linux; Wayland/X11 verificati dove disponibili |
| Sicurezza | Output ostile non causa esecuzione arbitraria o crescita illimitata della memoria |

Unit test per layout, configurazione e stato; integration test PTY con processi controllati e timeout; fixture per sequenze VT; test manuali per GUI, font, IME e applicazioni interattive. CI con cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings e cargo test --workspace. Aggiungere build per le piattaforme target; non dichiarare test passati se non eseguiti.

## 9. Roadmap

| Milestone | Deliverable | Stima indicativa |
|---|---|---|
| 0.1 | Prototipo PTY + finestra + input/output/resize | 1–3 settimane |
| 0.2 | Engine VT, rendering, Unicode, clipboard, TUI | 3–6 settimane |
| 0.3 | GUI, temi, profili e scorciatoie | 2–4 settimane |
| 0.4 | Tab, split, focus, sessioni indipendenti | 2–4 settimane |
| 0.5 | Workspace, persistenza layout e ripristino | 2–4 settimane |
| 1.0 | Test, ottimizzazione, packaging, documentazione | 4–8 settimane |
| 2.x | Plugin e valutazione multiplexing persistente | Da definire |

Stime per sviluppatore esperto con riuso di librerie: MVP circa 3–6 mesi; maturità 9–18 mesi o più. Non sono impegni di consegna. Difficoltà complessiva alta, soprattutto emulazione, rendering, concorrenza e portabilità.

## 10. Istruzioni operative per il coding agent

1. Leggere questo documento e ispezionare il repository prima di modificare file.
2. Verificare toolchain, OS, dipendenze e documentazione delle API effettivamente disponibili. Non inventare API.
3. Creare un piano breve per la milestone corrente; non implementare tutte le milestone insieme.
4. Iniziare con uno spike PTY/engine/GUI e documentare risultati e compromessi in docs/adr/0001-stack.md.
5. Consegnare incrementi piccoli, compilabili e testabili. Usare Rust idiomatico, Result, errori contestualizzati; evitare unwrap/expect nei percorsi di runtime fallibili. Isolare e motivare eventuale unsafe.
6. Preferire soluzioni semplici e testabili; evitare astrazioni speculative, crate vuoti, dipendenze superflue e refactoring non richiesti.
7. Aggiornare README con istruzioni di build/run, prerequisiti e limitazioni. Registrare i test eseguiti e quelli non eseguibili.
8. Non modificare configurazioni personali, installare componenti globali, pubblicare pacchetti o scegliere una licenza definitiva senza autorizzazione.
9. Non dichiarare una funzionalità completata finché non soddisfa i criteri di accettazione pertinenti.
10. Fermarsi davanti a un cambiamento sostanziale di architettura, perimetro o sicurezza; proporre alternative motivate.

### Primo incarico: milestone 0.1

- [ ] Inizializzare Cargo workspace minimale e README.
- [ ] Verificare compatibilità e licenze delle librerie candidate.
- [ ] Avviare una shell interattiva reale con portable-pty o backend equivalente.
- [ ] Collegare lettura/scrittura al motore terminale e gestire eventi di risposta.
- [ ] Aprire una finestra GPUI con una sola vista terminale e rendering essenziale.
- [ ] Gestire input, resize, Ctrl-C, uscita della shell e cleanup.
- [ ] Aggiungere test e documentare limiti del prototipo.
- [ ] Validare su piattaforme disponibili; registrare le verifiche mancanti.

Definition of done: una finestra esegue una shell reale, visualizza correttamente output di base e colori, riceve input, propaga resize, termina senza processi zombie e compila con istruzioni riproducibili. Non iniziare plugin o workspace prima di validare questo percorso verticale.

## 11. Competenze da sviluppare

Rust (ownership, borrowing, lifetime, trait, enum, error handling, Cargo); Unix system programming (PTY, termios, file descriptor, segnali, process group); protocolli VT/ANSI, terminfo e Unicode; thread, channel, Arc/Mutex ed event loop; GUI, font, input, clipboard, layout e rendering; architettura modulare, testing, CI e packaging macOS/Linux; WASM e sandboxing in futuro.

## 12. Riferimenti tecnici

- Alacritty: https://github.com/alacritty/alacritty — emulazione e rendering.
- WezTerm: https://github.com/wezterm/wezterm — PTY e multiplexing.
- Zellij: https://github.com/zellij-org/zellij — layout e plugin.
- Ghostty: https://github.com/ghostty-org/ghostty — architettura e performance.
- Zed: https://github.com/zed-industries/zed — GPUI e integrazione terminale.
- Rio: https://github.com/raphamorim/rio — rendering.
- Kitty: https://github.com/kovidgoyal/kitty — protocolli terminale.
- Rust: https://doc.rust-lang.org/book/
- portable-pty: https://docs.rs/portable-pty/
- Wasmtime: https://docs.wasmtime.dev/

## 13. Decisioni aperte e non-obiettivi

Da confermare: nome, licenza, versioni OS minime, stack GUI definitivo, backend PTY, packaging, scorciatoie, temi e metriche prestazionali. Le proposte non sono state validate sperimentalmente. Esclusi dall'MVP: Windows, AI, cloud sync, marketplace, daemon persistente, protocolli grafici avanzati e reimplementazione delle shell. Qualsiasi estensione del perimetro richiede una decisione esplicita.
