# Piano di sviluppo

`project.md` resta la specifica principale. I cinque task seguono l'ordine della roadmap e coprono il percorso fino all'MVP 1.0. Ogni task produce un incremento utilizzabile o verificabile, mantiene il workspace compilabile e include i test pertinenti. Il task successivo parte dopo la verifica del precedente.

Il marcatore `[]` indica un task aperto. Alla sua effettiva conclusione, sostituirlo con la data nel formato `[AAAA-MM-GG]`, registrando i risultati e le eventuali limitazioni nella documentazione. Le attività già esplorate non rendono completo un task.

In ogni incremento eseguire `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace`, oltre alle verifiche specifiche. Registrare ambiente, comandi, risultati e verifiche non eseguite. Aggiornare README e ADR quando cambiano istruzioni o decisioni. Verificare versioni, API e licenze delle dipendenze prima dell'integrazione; proporre per approvazione eventuali modifiche sostanziali all'architettura.

## [] Task 1 — Finestra con shell reale (milestone 0.1)

**Obiettivo.** Consegnare un percorso verticale con una finestra GPUI e una sessione shell reale, capace di ricevere input e mostrare output di base e colori.

**Lavoro tecnico.**

- Evolvere lo spike `crates/pty`: avviare la shell predefinita o un eseguibile esplicito con modalità interattiva appropriata, ambiente e directory ereditati, senza alterare dotfile. Mantenere un solo proprietario del PTY e propagare errori con contesto.
- Definire ciclo di vita e shutdown espliciti per PTY, reader, writer e processo: gestire uscita, chiusura, segnali, process group e job; evitare attese indefinite sul thread GUI e raccogliere il figlio. Verificare il comportamento su macOS e Linux invece di assumere che coincidano.
- Integrare `alacritty_terminal` con un adapter che alimenti il parser dai byte del PTY, esponga una vista della griglia e inoltri al writer le risposte generate dal motore. Definire code limitate, backpressure e notifiche di redraw senza scartare byte; evitare lock durante I/O e rendering.
- Validare la versione effettiva di GPUI, aprire una finestra con una vista a celle, collegare input tastiera, Ctrl-C, resize in righe e colonne, uscita della shell e cleanup. Il design FigCraft è un riferimento visivo, da adattare alle capacità effettivamente realizzate. Dichiarare un `TERM` coerente con le capacità verificate.

**Verifica e consegna.** Test di integrazione con timeout per input/output, resize osservato dal processo, uscita, segnali e cleanup; test per sequenze di base, colori e risposta del terminale. Avviare manualmente la finestra, eseguire comandi nella shell e verificare chiusura e assenza di zombie; documentare piattaforme e casi non verificati. Il task è completo quando la definition of done 0.1 di `project.md` è soddisfatta e le istruzioni di build e avvio sono riproducibili.

## [] Task 2 — Emulazione e interazione terminale (milestone 0.2)

**Obiettivo.** Rendere la singola sessione adatta a programmi terminali interattivi e a output Unicode, mantenendo il percorso PTY/GUI verificato nel task 1.

**Lavoro tecnico.**

- Completare l'adapter del motore per cursore, wrapping, attributi, colori 16/256/true color, scrollback limitabile, alternate screen e sequenze di risposta. Allineare `TERM` e terminfo ai comportamenti effettivi.
- Renderizzare caratteri UTF-8, combinanti e wide, emoji e fallback dei font; verificare misurazione delle celle, clipping e ridisegno dopo resize. Gestire input secondo le modalità attive, focus, IME, selezione, copia/incolla, bracketed paste e mouse reporting.
- Definire e applicare policy per output non fidato, OSC 52, hyperlink e paste multilinea; limitare memoria, sequenze e scrollback. Evitare esecuzioni di comandi originate dall'output del PTY.

**Verifica e consegna.** Fixture automatizzate per sequenze VT, colori, Unicode, alternate screen, risposte e input malformato; test di limiti e resize ripetuti. Provare manualmente Vim o Neovim, `less`, `htop`, tmux e SSH dove disponibili, documentando versioni e risultati. Il task è completo quando i comportamenti realizzati e le eccezioni sono documentati e i casi pertinenti della sezione emulazione di `project.md` sono verificati.

## [] Task 3 — Interfaccia e configurazione locale (milestone 0.3)

**Obiettivo.** Consegnare un'interfaccia per una sessione singola configurabile e utilizzabile da tastiera su macOS e Linux.

**Lavoro tecnico.**

- Implementare tema chiaro/scuro, font e dimensione configurabili, stato della sessione, scorciatoie e comportamento della finestra. Applicare le convenzioni native, DPI scaling, focus visibile e navigazione da tastiera; permettere al terminale di occupare tutta la finestra.
- Introdurre preferenze TOML serializzate con Serde, percorsi appropriati a macOS e XDG, default, validazione e messaggi di errore leggibili. Usare salvataggio atomico e schema versionato; mantenere lo stato dei workspace separato dalle preferenze. Non salvare segreti o output per impostazione predefinita.
- Aggiungere profili shell espliciti con directory, ambiente e modalità configurabili, rispettando le configurazioni dell'utente. Documentare `alias cls=clear` come scelta opzionale, senza iniettarlo.

**Verifica e consegna.** Test per default, file assente o corrotto, valori non validi, profili, salvataggio e migrazioni disponibili. Verificare manualmente temi, font, scorciatoie, focus, clipboard, IME e scaling sulle piattaforme accessibili. Il task è completo quando l'utente può configurare e riavviare una sessione singola senza modifiche automatiche ai propri dotfile.

## [] Task 4 — Tab e pannelli indipendenti (milestone 0.4)

**Obiettivo.** Permettere più sessioni simultanee tramite tab e split ricorsivi, mantenendo attive anche le sessioni non visibili.

**Lavoro tecnico.**

- Introdurre identificatori distinti per tab, pane e sessione e separare il layout grafico dal ciclo di vita dei processi. Modellare split ricorsivi con asse orizzontale affiancato e verticale sovrapposto, rapporto validato e dimensioni minime; collassare i nodi dopo la rimozione di un pane.
- Implementare creazione, chiusura, rinomina, riordino e selezione delle tab; split, resize tramite separatori, focus da mouse e tastiera, chiusura e massimizzazione temporanea dei pane. Prevedere conferma configurabile per sessioni attive.
- Assegnare a ogni sessione PTY e stato terminale indipendenti. Continuare a leggere output in background, propagare a ciascun PTY le dimensioni del pane e applicare shutdown e backpressure del task 1 a ogni sessione.

**Verifica e consegna.** Unit test del modello di layout per split annidati, ratio invalidi, focus, resize e rimozione; test di integrazione con più processi controllati per indipendenza, output in background e dimensioni. Verificare manualmente tab, separatori, focus e chiusura di sessioni attive. Il task è completo quando ogni pane mantiene una sessione distinta e il passaggio fra tab non interrompe i processi.

## [] Task 5 — Workspace, validazione e distribuzione MVP (milestone 0.5 e 1.0)

**Obiettivo.** Conservare e ripristinare l'organizzazione del lavoro e preparare una versione distribuibile, con una matrice di supporto basata su test effettivi.

**Lavoro tecnico.**

- Implementare gerarchia Workspace → Tab → Layout → Pane → Session, selezione e gestione dei workspace senza interrompere gli altri. Salvare nomi, ordine, layout, proporzioni e descrittori di sessione, inclusi profili, directory e soli comandi di avvio configurati esplicitamente.
- Versionare e migrare lo stato separatamente dalle preferenze; validare dati e rapporti prima del ripristino, usare scritture atomiche e gestire file danneggiati. Al riavvio ricreare la struttura, senza dichiarare persistenti i processi terminati né rieseguire comandi ricavati dalla cronologia.
- Completare CI con fmt, clippy, test e build per i target disponibili. Eseguire smoke test e prove di compatibilità su macOS e Linux, includendo Wayland e X11 dove disponibili; registrare versioni, architetture e lacune nella matrice di supporto.
- Misurare startup, latenza input, memoria e throughput con scenari ripetibili; correggere i problemi rilevati e documentare risultati e limiti. Preparare packaging macOS e Linux dopo aver scelto e validato i formati; documentare firma e notarizzazione macOS quando necessarie per la distribuzione. Licenza e versioni minime restano decisioni da concordare.

**Verifica e consegna.** Test per round-trip, migrazione, configurazione corrotta, ripristino dei layout e isolamento dei workspace; prove manuali di riavvio e passaggio tra workspace con sessioni attive. Eseguire la matrice di accettazione pertinente di `project.md`, includendo shell, TUI, sicurezza e carico. Il task è completo quando build, istruzioni, risultati e limiti sono documentati e l'MVP soddisfa i criteri di accettazione sulle piattaforme dichiarate supportate.

Plugin, marketplace, daemon e persistenza dei processi dopo la chiusura restano fuori da questi cinque task MVP; saranno valutati nella fase 2.x prevista dalla roadmap.
