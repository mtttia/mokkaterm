# MokkaTerm

<p align="center">
  <img src="assets/logo/mokkaterm-logo.svg" alt="Logo MokkaTerm: una moka stilizzata con il profumo del caffè e un prompt >_ sulla caldaia" width="480">
</p>

MokkaTerm è un **emulatore di terminale desktop sperimentale**, scritto in Rust, con tab e pannelli multipli. Ogni pannello avvia una shell indipendente su uno pseudoterminale (PTY); la finestra disegna il contenuto interpretato dal motore di Alacritty.

Il progetto è un prototipo in sviluppo per macOS, Linux e Windows (testato solamente su macOS). Le versioni scaricabili (release stabili dalla 0.2.0; le 0.1.x erano pre-release) sono per **macOS con Apple Silicon**: non sono firmate né notarizzate e la chiusura dei gruppi di processi discendenti è incompleta. La specifica e gli obiettivi del progetto sono in [docs/project.md](docs/project.md).

## Interfaccia

![Vista del terminale MokkaTerm](docs/screenshots/terminal.png)

Le immagini mostrano la GUI implementata su macOS; colori, font, trasparenza e dettagli dei componenti possono variare nel programma effettivo.

| Pannelli indipendenti | Settings · General |
| --- | --- |
| ![Due pannelli sovrapposti](docs/screenshots/pannelli.png) | ![Pagina General: conferme di chiusura, incolla e appunti](docs/screenshots/impostazioni-generali.png) |

| Settings · Appearance | Settings · Terminal |
| --- | --- |
| ![Pagina Appearance: modalità, opacità e temi chiari](docs/screenshots/impostazioni.png) | ![Pagina Terminal: font, scrollback e shell](docs/screenshots/impostazioni-terminale.png) |

| Settings · Shortcuts | Settings · About |
| --- | --- |
| ![Elenco delle scorciatoie con ricerca e modifica](docs/screenshots/scorciatoie.png) | ![Pagina About: versione, aggiornamenti e file di configurazione](docs/screenshots/impostazioni-about.png) |

| Theme editor | General · opzione figlia |
| --- | --- |
| ![Editor dei temi con cursori di colore e anteprima](docs/screenshots/editor-temi.png) | ![L'opzione «Always confirm» è attenuata quando la conferma di chiusura è spenta](docs/screenshots/impostazioni-generali-figlia.png) |

La finestra di conferma dell'incolla permette di controllare e modificare il testo prima di inviarlo alla sessione:

![Finestra di conferma dell'incolla](docs/screenshots/incolla.png)

### Logo

Il logo è una moka stilizzata da cui sale il profumo del caffè, con un prompt `>_` sulla caldaia: aprire il terminale è una routine quotidiana, come preparare il caffè. I file sono in [assets/logo](assets/logo):

| File | Contenuto |
| --- | --- |
| `mokkaterm-icon.svg` / `.png` | Icona dell'app su fondo bianco arrotondato, 1024 × 1024 px secondo la griglia delle icone macOS. |
| `mokkaterm-mark.svg` / `.png` | Solo il simbolo, su fondo trasparente, 1024 × 1024 px. |
| `mokkaterm-logo.svg` / `.png` | Simbolo e scritta affiancati; testo convertito in tracciati, PNG a 2320 × 800 px. |
| `*.vectorcraft` | Sorgenti modificabili con VectorCraft. |
| `generate.py` | Script che produce i comandi VectorCraft da cui derivano tutti i file. |

Colori: espresso `#2B1A12`, faccetta `#4A2F22`, crema `#E39B45`. Il logo è l'icona dell'applicazione: `scripts/package-macos.sh` ne ricava `MokkaTerm.icns` per il bundle, e una build avviata dai sorgenti (senza bundle) mostra comunque il logo nel Dock.

## Sito e documentazione

Il sito (landing page e documentazione in Markdown) è in [`website/`](website/README.md), realizzato con Astro e Starlight, e viene pubblicato su GitHub Pages a ogni modifica da `.github/workflows/pages.yml`.

## Funzionalità

### Terminale e shell

- Avvio della shell predefinita come login shell o di un programma e profilo configurati esplicitamente. MokkaTerm rispetta gli argomenti, la directory e le variabili d'ambiente configurate e non modifica i file della shell.
- Emulazione basata su `alacritty_terminal`: griglia a celle, sequenze ANSI/VT, colori a 16 e 256 colori e true color, cursore a blocco, sottolineatura o barra (scelto dal programma con DECSCUSR, senza lampeggio), wrapping, alternate screen e storico configurabile fino a 10.000 righe.
- Supporto a testo UTF-8, caratteri combinanti e caratteri larghi; selezione automatica di un Nerd Font monospace installato, con fallback al font di sistema e famiglia configurabile.
- Selezione del testo con il mouse: clic e trascinamento selezionano i caratteri, **doppio clic** una parola (trascinando si estende parola per parola), **triplo clic** una riga intera (copiata senza l'a capo finale, così incollarla non esegue il comando). Copia con `Cmd-C` (`Ctrl-Shift-C` su Linux), scorrimento dello storico e supporto ai principali eventi del mouse richiesti dalle applicazioni terminali. Con il mouse reporting attivo, la rotella viene inviata all’applicazione; tieni premuto `Shift` per selezionare il testo o scorrere lo storico del terminale. Nella schermata alternativa, quando è attivo alternate scroll, la rotella invia le frecce su e giù.
- **Ricerca** nell'output e nello storico con `Cmd-F` (`Ctrl-Shift-F` su Linux): una barra in alto a destra nel pannello cerca mentre scrivi, evidenzia tutte le corrispondenze e distingue quella corrente. Il testo è cercato alla lettera; le maiuscole sono ignorate finché non ne scrivi una (smart case). `Invio` (o `Cmd-G`, `F3`) va alla corrispondenza più vecchia, `Shift-Invio` alla più recente, con ritorno all'inizio; la barra mostra la posizione (`3 of 12`) e `Esc` la chiude. Con del testo selezionato su una riga la ricerca parte da quello. Le corrispondenze si aggiornano mentre arriva nuovo output (fino a 10.000) e possono continuare su una riga a capo automatico.
- **Pulizia dello schermo:** `Cmd-K` (`Ctrl-Shift-K` su Linux) svuota schermo e storico lasciando la riga che stai scrivendo; se la shell segna i prompt (OSC 133) un prompt su più righe resta intero. I programmi a schermo intero non vengono toccati.
- **Trascinare file:** file e cartelle lasciati su un pannello scrivono i loro percorsi, con i caratteri speciali protetti da `\` e separati da spazi. Nulla viene eseguito finché non premi `Invio`, quindi non passa dalla revisione dell'incolla; un nome con caratteri di controllo (per esempio un a capo) è rifiutato.
- **Menu del tasto destro:** Copia, Incolla, Pulisci, Cerca, i due split e Chiudi pannello; si usa anche con le frecce, `Invio` ed `Esc`. I programmi con il mouse reporting non ricevono il tasto destro, quindi il menu si apre anche sopra di loro.
- **Link cliccabili:** `Cmd-clic` (`Ctrl-clic` su Linux) apre l'indirizzo sotto il puntatore, sia i link che un programma imposta con OSC 8 (`ls --hyperlink`, `gcc`, `git`…) sia gli indirizzi `http://`, `https://` e `mailto:` riconosciuti nel testo, anche quando vanno a capo. Tenendo premuto il tasto il link si sottolinea, il puntatore diventa una mano e in basso a sinistra compare l'indirizzo vero: il testo di un link OSC 8 può dire altro. Per sicurezza si aprono solo gli schemi `http`, `https` e `mailto`, fino a 4096 byte e senza spazi o caratteri di controllo; `file:`, `ssh:`, gestori di applicazioni e il resto non sono né sottolineati né cliccabili. Il clic non è inviato al programma, nemmeno se ha attivato il mouse.
- Risposte del terminale a richieste di posizione del cursore, colori e dimensioni dell'area di testo; modalità application cursor, focus reporting e bracketed paste quando richieste dall'applicazione in esecuzione.
- Tastiera: protocollo tastiera di kitty e `modifyOtherKeys` di xterm quando un programma li richiede, così combinazioni come `Shift-Invio`, `Ctrl-Invio` o `Ctrl-Tab` arrivano distinte ai programmi che le usano (Claude Code, Neovim, Helix, fish, vim). Altrimenti vale la codifica xterm classica: i modificatori su frecce e tasti funzione restano (`Ctrl-→` è `CSI 1;5C`), `Shift-Tab` è `CSI Z` e `Shift-Invio` resta un Invio, come negli altri terminali.
- Su macOS il segnale terminale **BEL** richiede attenzione tramite l'icona nel Dock quando l'app è inattiva. Puoi provarlo con `printf '\a'`. Per ricevere il segnale alla fine di un'attività, il programma deve effettivamente inviare BEL: una notifica esterna, ad esempio quella configurata da Codex, non viene intercettata automaticamente.

- **Tasto Option (macOS):** con layout non americani `Option` serve a scrivere caratteri, per esempio `@` (`Option-ò`), `#` (`Option-à`), `[` `]` `{` `}` sulla tastiera italiana. Per impostazione predefinita (`terminal.option_as_alt = "auto"`) `Option` scrive il carattere ASCII che il layout gli assegna e resta **Meta** per le altre combinazioni, così `Option-b` e `Option-f` mandano `ESC b` / `ESC f` (movimento per parola in zsh, bash, readline). `"always"` rende `Option` sempre Meta (non si scrivono più i caratteri di `Option`), `"never"` scrive sempre il carattere del layout (`∫`, `ß`, `€`…) e non c'è Meta. Si cambia in **Settings → Terminal → Keyboard** e dalla palette comandi.

### Tab e pannelli

- Creazione, chiusura, rinomina, riordino e selezione delle tab. Le tab si riordinano anche **trascinandole** lungo la barra: la tab trascinata passa in primo piano e prende il posto di un'altra quando il puntatore ne supera la metà. La barra scorre orizzontalmente; su macOS è integrata nella barra del titolo e, in fullscreen con una sola tab, viene nascosta; la barra dei menu di macOS ha i menu MokkaTerm, Shell, Edit, View e Window, con le scorciatoie in uso (anche quelle personalizzate). Le tab hanno un contatore globale (Terminal 1, 2, …) e ogni tab ha un proprio contatore dei pannelli (Pane 1, 2, 3, … che riparte da 1 in ogni tab). Su Linux compare con almeno due tab.
- **Ripristino all'avvio:** all'apertura l'app ripresenta tab e pannelli dell'ultima volta, con ordine, divisioni, proporzioni, nomi, tab e pannello attivi, pannello massimizzato e cartella di ogni shell. Le shell sono **nuove**: i programmi che giravano non ripartono, nessun comando viene rieseguito e il contenuto dello schermo e lo storico non vengono salvati. Lo stato sta in `workspaces.toml`, accanto a `config.toml`, e si aggiorna all'uscita e, mentre l'app è aperta, entro un paio di secondi da ogni modifica. Chiudendo le tab una per una fino all'ultima si riparte da una tab nuova; `Cmd-Q` o la chiusura della finestra invece le conservano. Una cartella che non c'è più è sostituita da quella predefinita; un file di stato illeggibile viene spostato in `workspaces.toml.broken`, con un avviso. Con più istanze aperte vale l'ultima che salva. Si spegne con **Reopen tabs and panes at launch** in **General** (`restore_session = false`), che cancella anche il file.
- Split ricorsivi affiancati o sovrapposti. Ogni pannello mantiene la propria shell, il PTY e lo stato terminale; i pannelli non visibili continuano a ricevere output mentre l'app è aperta.
- Focus, spostamento, ridimensionamento, chiusura, rinomina e massimizzazione temporanea dei pannelli. Il separatore tra due pannelli si **trascina col mouse** (il cursore cambia e il separatore si illumina): si sposta solo quello split, e ogni lato conserva almeno un decimo dello spazio e circa 80×60 punti per pannello. Un pannello può essere spostato in una nuova tab; viceversa una tab intera può essere convertita in pannelli della tab a sinistra o a destra (il suo layout si affianca a quello della tab vicina, con le sessioni ancora attive e il focus sul pannello che lo aveva). Quando la tab contiene un solo pannello, la sua intestazione è nascosta.
- Le dimensioni del pannello vengono tradotte in righe e colonne e propagate al PTY. Quando una sessione termina, il pannello viene rimosso; se era l'ultimo della tab, si chiude anche la tab.
- Per impostazione predefinita la chiusura di una tab o di un pannello chiede conferma solo quando sono individuati processi attivi o non è possibile verificare lo stato; se la shell è inattiva si chiude subito. In **Settings → General** si può spegnere la domanda (`confirm_close_running`) oppure chiedere sempre conferma, anche con shell inattiva (`confirm_close_always`, figlia della precedente: non ha effetto finché la madre è spenta). Anche l'uscita (⌘Q o chiusura della finestra) chiede conferma quando un terminale esegue qualcosa (`confirm_quit_running`).
- Le nuove tab si aggiungono in fondo alla barra, oppure subito dopo quella corrente con `new_tab_after_current`.
- Finché una tab non viene rinominata, il suo nome dipende da `tab_names` (**Settings → General**): `"directory"` (predefinito) è il nome della cartella in cui si trova la shell del pannello attivo (`~` per la home; richiede l'integrazione della shell, OSC 7), `"title"` è il titolo che il programma imposta per la sessione (OSC 0 / 2), `"number"` è «Terminal N». Se il dato non è noto si usa il numero. Un nome dato con la rinomina vince sempre; `e` nel menu TAB lo toglie e la tab torna al nome predefinito, e `e` nel menu PANE fa lo stesso per il pannello attivo («Pane N»). I pannelli non cambiano.

- **Riapri la tab chiusa:** `Cmd-Shift-T` (`Ctrl-Alt-Shift-T` su Linux) riapre l'ultima tab chiusa, al suo posto, con nome, pannelli e proporzioni (fino a dieci tab, finché l'app è aperta). Le shell sono **nuove** e partono nelle cartelle di quelle chiuse: processi e storico sono persi. Una tab chiusa perché la shell è terminata (`exit`, `Ctrl-D`) non viene ricordata.
- **Chiusura pulita dei processi:** quando un pannello o una tab si chiude (o l'app esce), MokkaTerm termina tutto ciò che appartiene alla sessione della shell, non solo la shell: i job in background (`server &`), i processi che ignorano l'hangup (`nohup`) e quello che la shell ha lasciato in esecuzione dopo l'uscita. Prima manda un `SIGHUP` (con `SIGCONT`, per i job fermati con `Ctrl-Z`), poi dopo 0,6 secondi `SIGKILL` a chi è ancora vivo. Appartengono alla sessione i processi della sessione della shell e i suoi discendenti; un demone che si è staccato di proposito (propria sessione, nessun legame di parentela con la shell) non viene toccato. Un identificativo è verificato anche con l'ora di avvio, per non colpire un processo che ha riusato lo stesso numero.

La verifica dei processi è una fotografia dello stato al momento del controllo: può cambiare prima della chiusura. I comandi builtin possono non essere distinguibili da una shell inattiva e le shell non riconosciute vengono considerate da confermare.

### Integrazione con la shell

MokkaTerm legge due sequenze che la shell può emettere, e non tocca i tuoi file di configurazione: per attivarle aggiungi tu lo snippet qui sotto al file della tua shell.

- **OSC 7** dice in quale directory si trova la shell. Con `inherit_directory` (acceso di default, pagina **General**) una nuova tab o un nuovo split si aprono nella directory del pannello a fuoco. Si usa solo se l'host indicato è questo computer (una shell collegata con `ssh` riporta il nome dell'altra macchina e viene ignorata) e la directory esiste; altrimenti la shell parte dove di solito. Se in `[shell]` hai configurato una directory, vale solo quando la shell non ha detto dove si trova.
- **OSC 133** segna dove iniziano il prompt, il comando e il suo output, e come finisce il comando. Il segno sta nelle celle, quindi scorre, si riflette al ridimensionamento e sparisce con il testo nello storico. Ne derivano:
  - **`Cmd-↑` / `Cmd-↓`** (`Ctrl-Shift-↑` / `↓` su Linux) per andare al prompt precedente o successivo; dopo l'ultimo si torna in fondo.
  - **`Cmd-Shift-A`** (`Ctrl-Shift-A` su Linux) per selezionare l'output dell'ultimo comando che ha stampato qualcosa (anche mentre ancora gira); poi `Cmd-C` lo copia. Con `copy_on_select` si copia subito.
  - **Segno sulla tab**: quando finisce un comando durato almeno `long_command_seconds` (10 di default) mentre non stai guardando quella tab, vicino al nome compare un pallino verde (riuscito) o rosso (uscita diversa da zero), e se la finestra è in secondo piano l'icona nel Dock richiama l'attenzione. Il pallino sparisce quando guardi la tab. Si spegne con `mark_long_commands` (pagina **General**).

  Se la shell non segna i prompt, quelle scorciatoie mostrano per qualche secondo un avviso nel pannello. Per selezionare l'output serve anche l'inizio del comando (`C`); un comando che va a capo o occupa più righe è trattato come parte del prompt fino a quel momento.

**zsh** (alla fine di `~/.zshrc`, dopo tema e framework: se ricostruiscono `PS1` dopo di te perdi il segno del prompt):

```zsh
__mokka_url_path() {
  local i ch hex LC_CTYPE=C LC_COLLATE=C LC_ALL= LANG=
  REPLY=
  for ((i = 1; i <= ${#PWD}; ++i)); do
    ch=$PWD[i]
    if [[ $ch == [/._~A-Za-z0-9-] ]]; then REPLY+=$ch; else printf -v hex '%02X' "'$ch"; REPLY+=%$hex; fi
  done
}
__mokka_precmd() {
  local code=$?
  __mokka_url_path
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$code" "$HOST" "$REPLY"
  [[ $PS1 == *'133;A'* ]] || PS1=$'%{\e]133;A\a%}'$PS1$'%{\e]133;B\a%}'
}
__mokka_preexec() { printf '\e]133;C\a' }
autoload -Uz add-zsh-hook
add-zsh-hook precmd __mokka_precmd
add-zsh-hook preexec __mokka_preexec
```

**bash** (in `~/.bashrc`; `PS0`, che segna l'inizio del comando, esiste da bash 4.4: il bash 3.2 di macOS non lo ha e le tab non ricevono il segno di fine comando, ma OSC 7, i salti tra prompt e le directory funzionano):

```bash
__mokka_url_path() {
  local i c n LC_ALL=C
  for ((i = 0; i < ${#PWD}; i++)); do
    c=${PWD:i:1}
    case $c in
      [a-zA-Z0-9/._~-]) printf '%s' "$c" ;;
      *) printf -v n '%d' "'$c"; printf '%%%02X' $((n & 255)) ;;
    esac
  done
}
__mokka_prompt() {
  local code=$?
  printf '\e]133;D;%s\a\e]7;file://%s%s\a' "$code" "$HOSTNAME" "$(__mokka_url_path)"
}
PROMPT_COMMAND="__mokka_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
PS1='\[\e]133;A\a\]'$PS1'\[\e]133;B\a\]'
PS0=$'\e]133;C\a'
```

Le altre shell vanno bene se emettono `ESC ] 133 ; A/B/C/D BEL` e `ESC ] 7 ; file://host/percorso BEL` (con il percorso in percent-encoding). I segni sono celle con un collegamento interno `mokkaterm:prompt`: non sono mai cliccabili e non compaiono nel testo copiato.

### Aspetto e controlli

- L'interfaccia è disponibile **solo in inglese**; tutte le scritte sono in un catalogo (vedi «Internazionalizzazione») pronto ad accogliere altre lingue.
- Il tema è globale: cambia colori di terminale, barra delle tab, barra di stato, impostazioni e finestre di dialogo (sfondo, testo, colore primario, bordi). Il tema predefinito è **Mokka**, in tonalità caffè e crema ispirate al logo. Modalità chiara, scura o legata all'aspetto del sistema; sette temi scuri — Mokka, Midnight, Graphite, Deep sea, Aubergine, Dusk e Ghostty — e sei chiari — Latte, Cloud, Paper, Mist, Sand e Frost. Puoi scegliere un tema chiaro e uno scuro preferiti, e creare i tuoi con l'editor dei temi.
- Opacità dello sfondo regolabile dalle impostazioni, da **50% a 100%**; il valore predefinito è **92%**. La visibilità dell'effetto dipende dal sistema e da ciò che si trova dietro la finestra.
- Famiglia e dimensione del font si impostano in **Settings → Terminal** (la famiglia si applica subito a tutti i terminali aperti con `Invio`) e nel file TOML; la dimensione si cambia anche a runtime con `Cmd-+` / `Cmd--` o dal menu RESIZE. I preset modificano sfondo, testo predefinito e cursore del terminale e, da questi, i colori di tutta l'interfaccia; Ghostty imposta anche la propria palette ANSI, che può essere modificata dalle sequenze del terminale.
- Barra inferiore con modalità TAB, PANE e RESIZE. I comandi e le singole direzioni sono cliccabili e disponibili anche da tastiera. In modalità TAB le frecce `←` / `→` cambiano tab e `h` / `l` le spostano a sinistra / a destra, senza uscire dal menu; in modalità PANE e RESIZE le frecce e `h`, `j`, `k`, `l` si possono ripetere. Si esce con `Esc`, con `Invio` o con un altro comando.
- Impostazioni raggiungibili dall'icona in basso a destra o dalla scorciatoia di piattaforma, in cinque pagine, elencate in una barra laterale (`Esc` o **Back to terminal** tornano al terminale). Le scelte vengono validate, applicate subito e salvate nella configurazione. Ogni impostazione è una riga con nome e spiegazione a sinistra e il controllo a destra.
  - **General:** interruttori per il comportamento dell'app, nella sezione `[general]` (scritta nel file solo se diversa dai valori predefiniti): conferma di chiusura con processo attivo (`confirm_close_running`, predefinito attivo) e la figlia «sempre» (`confirm_close_always`, spenta); conferma all'uscita (`confirm_quit_running`, attiva); revisione dell'incolla (`review_paste`, attiva) e la figlia «solo testo multilinea» (`review_paste_multiline_only`, spenta); copia alla selezione (`copy_on_select`, spenta); scrittura degli appunti da parte dei programmi via OSC 52 (`allow_clipboard_write`, attiva); attenzione alla campanella (`bell_attention`, attiva); ritorno al prompt quando si scrive o incolla (`scroll_on_input`, attivo); riapertura di tab e pannelli all'avvio (`restore_session`, attiva); nuove tab accanto a quella corrente (`new_tab_after_current`, spenta); nome delle tab non rinominate (`tab_names`: cartella, titolo della sessione o numero); controllo automatico degli aggiornamenti.
  - **Appearance:** modalità (System, Light, Dark), opacità dello sfondo, tema chiaro e tema scuro preferiti e **theme editor**. L'editor crea un tema nuovo, duplica uno esistente o modifica i tuoi temi: si dà un nome, si sceglie la famiglia (chiaro o scuro) e si imposta ciascuno dei nove colori — sfondo, testo e cursore del terminale, sfondo della finestra, barre, testo secondario, selezione, colore primario e bordi — con un campo esadecimale o con i cursori di tonalità, saturazione e luminosità, vedendo subito l'anteprima. I temi predefiniti non si modificano: si duplicano.
  - **Terminal:** famiglia e dimensione del font, scrollback (da 0 a 10.000 righe a passi di 1.000, per i terminali aperti dopo la modifica) e shell dei nuovi terminali: programma, argomenti e cartella iniziale, applicati con `Invio` e validati (un programma con percorso deve esistere, la cartella deve essere una cartella; `~` iniziale è espanso). Profili e variabili d'ambiente restano nel file; con un `default_profile` impostato i campi della shell non sono usati.
  - **Shortcuts:** elenco di tutte le combinazioni, divise per gruppo, con **ricerca** (per nome, tasti o gruppo). Per cambiarne una clicca la combinazione e premi i nuovi tasti: `Esc` annulla. La nuova combinazione deve includere `Cmd`, `Ctrl` o `Alt` e non può essere già usata da un'altra azione. **Reset** riporta una scorciatoia al valore predefinito, **Reset all** le azzera tutte. Le scorciatoie fisse (copia, incolla, storico, parola e uscita dai menu) sono elencate ma non modificabili.
  - **About:** versione in uso, **Check now** per il controllo aggiornamenti, percorso del file di configurazione con **Show in Finder**.

### Notifiche

MokkaTerm si accorge quando **Claude Code** o **Codex** finiscono un compito e quando un programma chiede una notifica, e lo segnala secondo dove stai guardando:

- stai guardando quel pannello (finestra davanti, tab visibile): niente;
- sei nella finestra ma su un'altra tab (o nelle impostazioni): la **tab si colora** (sfondo e testo in colore primario, in grassetto, sottolineatura più tenue di quella della tab attiva) finché non la apri;
- sei in un'altra applicazione: l'icona nel **Dock salta** finché non porti la finestra davanti (macOS) e arriva una **notifica di sistema** con il nome dell'agente e della tab. La notifica non contiene mai l'output del terminale. La prima volta il sistema chiede il permesso; da build senza bundle (avviata dai sorgenti) si usa `osascript`.

Né Claude Code né Codex avvisano il terminale a fine compito, quindi MokkaTerm lo deduce: ogni 1,5 secondi guarda quale processo gira nella sessione di ogni pannello (il binario `claude` o `codex`, oppure uno script `node` dei pacchetti npm `@anthropic-ai/claude-code` e `@openai/codex`) e quando disegna. Un compito è un periodo di lavoro continuo di almeno 5 secondi seguito da 3 secondi in cui lo schermo non cambia; gli echi di ciò che scrivi non contano, e un agente che esce subito dopo aver lavorato (`codex exec …`) ha finito. È un'euristica: un compito che stampa a intermittenza con pause più lunghe di 3 secondi può essere segnalato prima del tempo. I programmi che notificano da soli (OSC 9 come lo leggono iTerm2 e WezTerm, `OSC 777;notify;titolo;testo`) sono ascoltati in ogni pannello, anche senza agente; i testi sono ripuliti dai caratteri di controllo e tagliati a 200 caratteri.

In **Settings → General → Notifications** si regolano: l'interruttore generale (`agent_notifications`) e, da esso dipendenti, l'evidenziazione della tab (`notify_tab`), il salto del Dock (`notify_dock`) e la notifica di sistema (`notify_system`). Notifiche ravvicinate (meno di 1,5 secondi) valgono come una. La campanella (BEL) resta separata, con `bell_attention`.

### Palette comandi

`Cmd-Shift-P` (`Ctrl-Shift-P` su Linux), o **Commands** nella barra inferiore, apre una lista con ricerca di tutti i comandi: tab, pannelli (spostare il fuoco, spostare, ridimensionare in ogni direzione, rinominare), font, ricerca e prompt, impostazioni. Gli interruttori mostrano **On** / **Off** e si invertono con un invio (tutte le opzioni di General, controllo e installazione degli aggiornamenti), le scelte mostrano **Current** (nome delle tab, tasto Option, modalità chiaro/scuro) e ci sono le scorciatoie per aprire ogni pagina delle impostazioni. Si scrive per filtrare: ogni parola deve comparire (`pane close` e `close pane` equivalgono), oppure le iniziali (`nt` trova «New tab»). `↑` `↓` (o `Ctrl-P` / `Ctrl-N`) scelgono, `Invio` esegue, `Esc` chiude. La scorciatoia si cambia in **Settings → Shortcuts** (`palette.open`).

### Incolla e protezioni

Per impostazione predefinita ogni incolla nel terminale apre una finestra con un campo di testo multilinea modificabile (si può spegnere con `review_paste = false`: il testo sicuro va subito alla shell, ma il testo che non si può inviare così com'è, cioè multilinea senza bracketed paste od oltre il limite, viene comunque rivisto). Con `review_paste_multiline_only = true` la finestra si apre solo per testo che contiene un a capo: una singola riga va subito alla shell, mentre una riga che termina con un a capo viene rivista perché si eseguirebbe appena incollata. **Cancella** chiude la finestra; **Incolla** invia il testo modificato al pannello originale. `Esc` annulla, mentre `Cmd-Invio` su macOS o `Ctrl-Invio` su Linux conferma. Il campo usa il componente `Input` multilinea di `gpui-component`.

Prima dell'invio vengono rimossi i caratteri di controllo non testuali. Il testo oltre **65.536 byte** viene rifiutato; anche il testo multilinea viene rifiutato se l'applicazione nel pannello non ha abilitato bracketed paste. Il messaggio nella finestra indica il motivo del rifiuto. La modalità bracketed paste aggiunge i delimitatori previsti dal protocollo.

OSC 52 è abilitato solo in scrittura: un programma (per esempio Claude Code, che copia così la propria selezione) può scrivere negli appunti di sistema, ma solo dal pannello in uso, fino a 1 MiB e senza poterli leggere (`allow_clipboard_write = false` lo disattiva); l'incolla passa comunque dalla revisione. Con `copy_on_select` la selezione viene copiata appena si rilascia il mouse. Le sequenze OSC oltre 4.096 byte (512 KiB per OSC 52) vengono scartate fino al terminatore, per limitare la memoria usata dal parser.

### Stato e funzionalità future

Tab, nomi e layout tornano al riavvio, ma i processi non sopravvivono alla chiusura dell'app come farebbero con un daemon di multiplexing.

Il crate `mokkaterm-workspace` contiene il modello di workspace e layout in cui le tab vengono salvate, ma la GUI non espone ancora la gestione dei workspace: ce n'è uno solo, implicito. Pannelli flottanti o impilati, detach/reattach e plugin sono funzionalità future. Le pagine *concept* del file FigCraft possono rappresentare anche queste proposte.

## Roadmap

Le prossime funzionalità sono elencate nell'ordine previsto. Sono obiettivi di sviluppo e non fanno ancora parte della versione attuale.

1. **Supporto ai plugin:** introdurre un sistema di estensioni per aggiungere funzionalità a MokkaTerm.
2. **Ottimizzazione per Linux e Windows:** migliorare e validare l'esperienza su Linux e introdurre il supporto a Windows in una fase successiva al perimetro iniziale.

## Uso

### Installazione (macOS, Apple Silicon)

Le versioni precompilate sono nella pagina [Releases](https://github.com/mtttia/mokkaterm/releases): ogni push su `main` pubblica automaticamente una nuova release stabile (`v0.2.0`, `v0.2.1`, …). Servono macOS 13 o successivo e un Mac con Apple Silicon (M1 o successivi); i Mac Intel non sono supportati dalle release.

1. Scarica il file `MokkaTerm-<versione>-macos-arm64.dmg` dall'ultima release, aprilo e trascina **MokkaTerm** nella cartella **Applicazioni**. In alternativa c'è lo `.zip` con la sola app.
2. L'app non è firmata né notarizzata, quindi al primo avvio macOS la blocca. Rimuovi l'attributo di quarantena:

   ```sh
   xattr -d com.apple.quarantine /Applications/MokkaTerm.app
   ```

   oppure apri **Impostazioni di Sistema → Privacy e sicurezza** e premi **Apri comunque** dopo il primo tentativo di apertura.
3. Facoltativo: verifica il download con `shasum -a 256 -c MokkaTerm-<versione>-macos-arm64.sha256` nella cartella dei file scaricati.

La configurazione resta in `~/Library/Application Support/mokkaterm/config.toml`, come descritto più avanti. Il pacchetto si ricostruisce in locale, dopo `cargo build --release -p mokkaterm`, con `scripts/package-macos.sh <versione>`; il risultato è nella cartella `dist/`. La pipeline è in `.github/workflows/release.yml`: esegue i test, compila, impacchetta, firma il manifest degli aggiornamenti e pubblica la release; il numero di versione è `MAJOR.MINOR` di `crates/app/Cargo.toml` più un contatore incrementale, e viene passato alla compilazione (`MOKKATERM_VERSION`) perché l'app sappia quale versione è.

### Aggiornamenti

All'avvio e poi una volta al giorno MokkaTerm controlla se esiste una release più recente. Per il controllo scarica soltanto due file statici dell'ultima release stabile, `latest.json` (versione, link e checksum) e `latest.json.minisig` (la firma), da `github.com/mtttia/mokkaterm/releases/latest/download/`. Non invia identificativi né dati sulla macchina. Il manifest viene usato solo se la firma è valida per la chiave pubblica incorporata nell'app (`crates/update/minisign.pub`) e se i link puntano al repository del progetto; una versione uguale o più vecchia di quella in uso viene ignorata. I controlli falliti non mostrano errori.

Se trova una versione più recente, l'app scarica in background lo `.zip` in `~/Library/Caches/mokkaterm/updates` e lo usa solo se dimensione e SHA-256 coincidono con il manifest firmato e se contiene MokkaTerm (`io.github.mtttia.mokkaterm`) alla versione annunciata. La barra di stato mostra allora «Update X.Y.Z ready · Install». **Install now** (barra di stato o **Impostazioni → About**) chiede conferma, perché l'app si chiude interrompendo tutte le tab, i pannelli e ciò che vi gira, poi installa e riapre la nuova versione. Con **Install downloaded updates when you quit** (`[updates] install_on_quit`, attivo) l'aggiornamento viene installato alla chiusura e la nuova versione parte all'avvio successivo. L'installazione sostituisce `MokkaTerm.app` con due rename nella sua cartella e ripristina il bundle precedente se il secondo fallisce; lo zip scaricato dall'app non è in quarantena, quindi non serve `xattr`. Se l'app non gira da `MokkaTerm.app`, gira da una posizione temporanea (aperta dal `.dmg` o ancora in quarantena) o la sua cartella non è scrivibile, resta il link alla pagina della release. Senza firma Developer ID, macOS può dimenticare dopo ogni aggiornamento i permessi di privacy concessi al terminale (per esempio Accesso completo al disco).

In **Impostazioni → General** si attiva o disattiva il controllo automatico (`[updates] check`) e l'installazione all'uscita; in **Impostazioni → About** si vede la versione in uso, si lancia il controllo a mano con **Check now** e si segue lo stato di download e installazione. Le build di sviluppo (`debug`) non controllano da sole.

Per chi mantiene il progetto: la chiave di firma è un file di chiave segreta minisign senza password, salvato come secret `MINISIGN_SECRET_KEY` del repository (`gh secret set MINISIGN_SECRET_KEY < minisign.key`). Senza il secret la pipeline si ferma prima di compilare. Si genera con `rsign generate -W --unencrypted -p crates/update/minisign.pub -s minisign.key`; cambiare la chiave richiede una nuova release perché le app già installate hanno quella vecchia.

### Compilare dai sorgenti

Servono una toolchain Rust con supporto all'**edizione 2024** e Cargo. Su macOS servono inoltre Xcode e i relativi strumenti a riga di comando; la configurazione GPUI usa shader compilati a runtime. Su Linux servono le dipendenze di sistema per i backend GPUI Wayland e X11. La compilazione iniziale scarica le dipendenze da crates.io.

Dalla root del repository:

```sh
cargo build --workspace
cargo run -p mokkaterm
```

All'avvio viene aperta la shell configurata, oppure la shell predefinita del sistema. Il primo avvio può richiedere tempo per la compilazione delle dipendenze.

### Modalità della barra inferiore

La barra mostra le azioni disponibili. Su macOS premi `Option-T`, `Option-P` o `Option-N`; su Linux usa `Alt-T`, `Alt-P` o `Alt-N`. Puoi anche selezionare le modalità e le azioni con il mouse.

| Modalità | Comandi |
| --- | --- |
| **TAB** | `n` nuova tab; `←` / `→` cambia tab e resta nel menu; `h` / `l` sposta la tab a sinistra / a destra e resta nel menu; `j` / `k` converte la tab in pannelli della tab a sinistra / a destra; `x` chiudi; `r` rinomina; `e` toglie il nome dato e torna a quello predefinito. |
| **PANE** | `n` nuovo pannello sotto quello attivo; frecce per spostarlo; `h` / `j` / `k` / `l` per spostare il focus a sinistra / in basso / in alto / a destra; `x` chiudi; `c` rinomina; `e` toglie il nome dato (torna «Pane N»); `t` trasforma il pannello attivo in una nuova tab. |
| **RESIZE** | Le frecce espandono il bordo nella direzione indicata; `h` / `j` / `k` / `l` riducono rispettivamente il bordo sinistro / inferiore / superiore / destro. Se non esiste uno split su quel bordo, il layout resta invariato. `+` ingrandisce e `-` riduce il font (da 8 a 36 punti, un punto per volta); il valore viene salvato nella configurazione e vale per tutti i pannelli. |

Le azioni direzionali di PANE e RESIZE e i tasti `+` / `-` di RESIZE restano attivi e ripetibili, così come `←` / `→` e `h` / `l` in TAB; le altre azioni riconosciute escono dalla modalità. `Esc` o `Invio` chiudono qualsiasi modalità. Nella rinomina `Invio` conferma e `Esc` annulla; un nome vuoto conserva quello attuale. Le combinazioni `Ctrl-T`, `Ctrl-P` e `Ctrl-N` restano disponibili alla shell.

### Scorciatoie principali

La tabella riporta i valori predefiniti.

| Azione | macOS | Linux |
| --- | --- | --- |
| Nuova tab | `Cmd-T` | `Ctrl-Shift-T` |
| Chiudi tab | `Cmd-W` | `Ctrl-Shift-W` |
| Riapri la tab chiusa | `Cmd-Shift-T` | `Ctrl-Alt-Shift-T` |
| Rinomina tab | `Cmd-Shift-R` | `Ctrl-Shift-R` |
| Riordina tab | `Cmd-Option-Shift-PageUp` / `PageDown` | `Ctrl-Alt-Shift-PageUp` / `PageDown` |
| Converti tab in pannelli della tab a sinistra / destra | `Cmd-Option-Shift-J` / `K` | `Ctrl-Alt-Shift-J` / `K` |
| Tab successiva / precedente | `Ctrl-Tab` / `Ctrl-Shift-Tab`; `Cmd-Shift-]` / `Cmd-Shift-[` | `Ctrl-Tab` / `Ctrl-Shift-Tab` |
| Dividi affiancato | `Cmd-D` | `Ctrl-Shift-D` |
| Dividi sopra e sotto | `Cmd-Shift-D` | `Ctrl-Alt-Shift-D` |
| Chiudi pannello | `Cmd-Shift-W` | `Ctrl-Alt-Shift-W` |
| Massimizza / ripristina pannello | `Cmd-Shift-Invio` | `Ctrl-Shift-Invio` |
| Sposta pannello in una nuova tab | `Cmd-Shift-E` | `Ctrl-Shift-E` |
| Cambia pannello | `Cmd-Option-←` / `→` | `Ctrl-Alt-←` / `→` |
| Sposta pannello | `Cmd-Option-Shift-←` / `→` | `Ctrl-Alt-Shift-←` / `→` |
| Ridimensiona pannello | `Cmd-Option-↑` / `↓` | `Ctrl-Alt-↑` / `↓` |
| Ingrandisci / riduci il font | `Cmd-+` / `Cmd--` | `Ctrl-Shift-+` / `Ctrl-Shift--` |
| Cerca nell'output e nello storico | `Cmd-F` | `Ctrl-Shift-F` |
| Prompt precedente / successivo | `Cmd-↑` / `Cmd-↓` | `Ctrl-Shift-↑` / `↓` |
| Seleziona l'output dell'ultimo comando | `Cmd-Shift-A` | `Ctrl-Shift-A` |
| Impostazioni | `Cmd-,` | `Ctrl-Shift-,` |
| Svuota schermo e storico | `Cmd-K` | `Ctrl-Shift-K` |
| Palette comandi | `Cmd-Shift-P` | `Ctrl-Shift-P` |
| Scorri storico | `Shift-PageUp` / `Shift-PageDown` | `Shift-PageUp` / `Shift-PageDown` |
| Sposta il cursore per parola | `Option-←` / `→` | `Alt-←` / `→` |
| Copia / incolla | `Cmd-C` / `Cmd-V` | `Ctrl-Shift-C` / `Ctrl-Shift-V` |

Tutte le combinazioni della tabella, tranne quelle fisse, si possono cambiare dalla schermata **Shortcuts** delle impostazioni; nelle impostazioni `Esc` chiude l'editor dei temi oppure torna al terminale. Durante la selezione, `Shift`-clic estende il testo selezionato; il mouse vicino al bordo o la rotella permettono di scorrere lo storico.

## Configurazione

MokkaTerm legge `mokkaterm/config.toml` nella directory di configurazione della piattaforma:

- **macOS:** `~/Library/Application Support/mokkaterm/config.toml`
- **Linux:** `$XDG_CONFIG_HOME/mokkaterm/config.toml`, oppure `~/.config/mokkaterm/config.toml` se `XDG_CONFIG_HOME` non è impostata.

Se il file non esiste, l'app usa i valori predefiniti senza crearlo. Se il file **esiste ma non si può leggere** (TOML non valido, chiave sconosciuta, valore fuori intervallo, versione diversa da `1`) l'app si apre comunque, senza shell, e mostra un avviso con il percorso e il motivo: **Reset to factory settings** sposta il file accanto all'originale come `config.toml.broken` (o `.broken-2`, `.broken-3`… se esiste già: non si cancella e non si sovrascrive nulla), riparte con i valori predefiniti e apre la prima tab; **Quit** chiude l'app. Chiudere l'avviso in altro modo chiude l'app. Il caricamento rifiuta chiavi sconosciute, valori non validi e versioni diverse da `1`, con l'avviso descritto sopra. Le modifiche dalle impostazioni vengono validate e salvate con sostituzione atomica. Un tema personalizzato o una scorciatoia non valida (colore diverso da `#rrggbb`, azione sconosciuta, combinazione senza `cmd`, `ctrl` o `alt`, due azioni sulla stessa combinazione) produce lo stesso avviso, con un errore leggibile.

```toml
version = 1
# default_profile = "work"

[appearance]
language = "en"            # lingua dell'interfaccia: per ora solo en
theme = "dark"              # system, dark, light
dark_palette = "mokka"      # mokka, midnight, graphite, deep-sea, aubergine, dusk, ghostty
light_palette = "latte"    # latte, cloud, paper, mist, sand, frost
font_family = "auto"        # Nerd Font monospace, se disponibile
font_size = 14.0            # da 8.0 a 36.0
background_opacity = 0.92   # da 0.50 a 1.00

[terminal]
scrollback = 10000          # da 0 a 10000 righe
# option_as_alt = "auto"    # auto, always, never: cosa fa Option (non scritto se auto)

# Aggiornamenti; i valori predefiniti (true) non vengono scritti nel file.
# [updates]
# check = false
# install_on_quit = false   # installa l'aggiornamento scaricato alla chiusura

# Comportamento (pagina General); la sezione è scritta solo se diversa dai predefiniti.
# [general]
# review_paste = true            # finestra di revisione dell'incolla
# review_paste_multiline_only = false  # rivedi solo testo con un a capo (richiede review_paste)
# confirm_close_running = true   # chiedi prima di chiudere con un processo attivo
# confirm_close_always = false   # chiedi sempre (richiede confirm_close_running)
# confirm_quit_running = true    # chiedi prima di uscire con un processo attivo
# restore_session = true         # riapri tab e pannelli all'avvio
# copy_on_select = false         # copia la selezione al rilascio del mouse
# allow_clipboard_write = true   # OSC 52 in scrittura
# bell_attention = true          # rimbalzo del Dock sulla campanella
# scroll_on_input = true         # torna al prompt quando scrivi o incolli
# new_tab_after_current = false  # nuove tab accanto a quella corrente
# agent_notifications = true     # avvisa quando Claude Code o Codex finiscono e per OSC 9/777
# notify_tab = true              # evidenzia la tab con una notifica (richiede agent_notifications)
# notify_dock = true             # fa saltare il Dock a finestra in secondo piano (idem)
# notify_system = true           # notifica di sistema a finestra in secondo piano (idem)
# tab_names = "directory"       # nome delle tab non rinominate: "number", "directory" o "title"
# inherit_directory = true       # nuove tab e split nella directory del pannello (OSC 7)
# mark_long_commands = true      # pallino sulla tab a fine di un comando lungo (OSC 133)
# long_command_seconds = 10      # da 1 a 86400: durata oltre la quale un comando è lungo

# Temi personalizzati: l'id è in minuscolo, con cifre e '-', e non può coincidere con un tema predefinito.
# Si possono usare come dark_palette / light_palette a seconda di `mode`.
# [themes.mio-tema]
# name = "Mio tema"
# mode = "dark"             # dark, light
# background = "#1f130d"    # sfondo del terminale
# foreground = "#f0e2cf"    # testo del terminale
# cursor = "#e39b45"
# window = "#241810"        # sfondo di impostazioni e finestre
# bar = "#33241b"           # barre delle tab e di stato, schede
# muted = "#9a8a7a"         # testo secondario
# selected = "#5b3d20"      # elemento selezionato
# accent = "#e39b45"        # colore primario
# border = "#4a3a2e"

# Scorciatoie: id azione -> combinazione. Quelle omesse mantengono il valore predefinito.
# Modificatori: cmd, ctrl, alt, shift; il tasto va in fondo, separato da '+'.
# [shortcuts]
# "tab.new" = "cmd+shift+n"
# "font.increase" = "cmd+="

[shell]
# program = "/bin/zsh"      # omesso: shell predefinita come login shell
# args = ["-i"]             # richiede program esplicito
# directory = "/percorso/esistente"
# [shell.env]
# EDITOR = "vim"

# [profiles.work]
# program = "/bin/zsh"
# args = ["-i"]
# directory = "/percorso/esistente"
```

Id delle azioni per `[shortcuts]`: `tab.new`, `tab.close`, `tab.reopen`, `tab.rename`, `tab.next`, `tab.previous`, `tab.move_left`, `tab.move_right`, `tab.to_pane_left`, `tab.to_pane_right`, `pane.split_horizontal`, `pane.split_vertical`, `pane.close`, `pane.maximize`, `pane.to_new_tab`, `pane.next`, `pane.previous`, `pane.move_next`, `pane.move_previous`, `pane.grow`, `pane.shrink`, `mode.tab`, `mode.pane`, `mode.resize`, `font.increase`, `font.decrease`, `settings`, `terminal.clear`. `tab.reopen` e `terminal.clear` sono arrivate dopo: se il file assegna già i loro tasti a un'altra azione, vince la tua scelta e restano senza scorciatoia. Il valore sostituisce tutte le combinazioni predefinite dell'azione; la schermata **Shortcuts** delle impostazioni li scrive per te.

I profili nominati si definiscono in `[profiles.nome]` e si selezionano con `default_profile`; senza un profilo selezionato viene usata la sezione `[shell]`. Se specifichi `program`, aggiungi ad `args` le opzioni desiderate, comprese quelle per una login shell. `TERM` e `COLORTERM` sono gestite da MokkaTerm e non possono essere sovrascritte in `[shell.env]`.

Con `font_family = "auto"`, l'app cerca un Nerd Font monospace e, se non lo trova, usa un font di sistema. I prompt della shell normalmente non comunicano al terminale quale font scegliere: per usarne uno preciso inserisci il nome della famiglia. Se la shell non fornisce `cls`, puoi aggiungere `alias cls=clear` alla sua configurazione; MokkaTerm non aggiunge alias automaticamente.

## Internazionalizzazione

Le scritte visibili nell'interfaccia non sono nel codice: stanno nel catalogo `crates/i18n/locales/en.txt`, una riga `chiave = testo` per voce (`#` per i commenti, `{nome}` per i segnaposto). Il codice le richiede per chiave con `t("settings.title")` oppure, se ci sono segnaposto, con `tr("tab.default_name", &[("number", "2")])`. La lingua si sceglie con `appearance.language` nel file di configurazione; per ora l'unico valore valido è `en`, quindi l'interfaccia è solo in inglese. Un valore diverso interrompe l'avvio con un errore leggibile.

Per aggiungere una lingua:

1. crea `crates/i18n/locales/<codice>.txt` con **le stesse chiavi** e gli stessi segnaposto di `en.txt`;
2. registrala in `Locale` (`crates/i18n/src/lib.rs`: variante, `from_code`, `code`, `catalog_source`) e in `SUPPORTED`;
3. esegui `cargo test -p mokkaterm-i18n`: i test verificano che ogni lingua abbia le stesse chiavi e segnaposto dell'inglese, che ogni chiave usata nel codice esista e che nessuna chiave resti inutilizzata.

Una chiave mancante fa fallire un'asserzione nelle build di debug; nelle release mostra «[missing text]». Le scritte delle azioni, dei gruppi e dei campi di tema usano chiavi costruite a partire dagli id (`action.<id>`, `group.<gruppo>`, `fixed.<id>`, `theme_field.<campo>`).

## Architettura e dettagli tecnici

### Stack

| Area | Implementazione |
| --- | --- |
| Linguaggio e build | Rust, edizione 2024; workspace Cargo. |
| Interfaccia | GPUI 0.2.2; `gpui-component` 0.5.1 per il campo di testo multilinea nella conferma dell'incolla. |
| Emulazione | `alacritty_terminal` 0.26 per parser VT, griglia, modalità e stato terminale. |
| Processi e I/O | `portable-pty` 0.9 per PTY e shell; `sysinfo` per la verifica dei processi prima della chiusura. |
| Concorrenza | Thread dedicati, canali limitati di `std::sync::mpsc` e `async-channel` per il passaggio degli eventi alla GUI. |
| Configurazione | `serde` e `toml`; `dirs` per i percorsi e `tempfile` per il salvataggio atomico. |
| Integrazione macOS | `objc2` e AppKit per la richiesta di attenzione del Dock e il trascinamento della finestra. |

### Flusso di una sessione

```mermaid
flowchart LR
    User["Tastiera / mouse"] --> UI["GUI GPUI\nTab e pannelli"]
    UI -->|"input e resize"| PTY["Sessione PTY\nportable-pty"]
    PTY <--> Shell["Shell e processi"]
    PTY -->|"output a blocchi"| Bridge["Thread e canali limitati"]
    Bridge --> VT["Parser e griglia\nalacritty_terminal"]
    VT -->|"celle ed eventi"| UI
    VT -->|"risposte del terminale"| PTY
    Config["config.toml"] --> UI
    Config --> PTY
```

Il reader PTY esegue letture bloccanti in un thread dedicato; un controller gestisce scritture, ridimensionamento e ciclo di vita del processo figlio. Le code limitate applicano backpressure all'output. Un bridge porta gli eventi alla GUI, che elabora i blocchi in gruppi e aggiorna il rendering. Le richieste di risposta prodotte dal motore terminale vengono scritte nel PTY.

Ogni pannello associa una vista GPUI a una sessione e al relativo motore terminale. Il layout è un albero ricorsivo di pannelli e split; il crate workspace calcola posizioni, proporzioni e dimensioni minime. La vista attiva riceve l'input, mentre le altre sessioni aperte continuano a elaborare l'output.

Alla shell vengono impostate le variabili `TERM=xterm-256color`, `COLORTERM=truecolor` e `TERM_PROGRAM=MokkaTerm`. L'input del terminale e le risposte al programma passano attraverso il PTY; MokkaTerm non reimplementa comandi come `cd`, `git` o `ssh`.

### Struttura del repository

```text
MokkaTerm.figcraft          Design: GUI implementata, concept e archivio
.github/workflows/          Pipeline di release (macOS, Apple Silicon)
scripts/                    Packaging macOS (.app, .dmg, .zip) e manifest degli aggiornamenti
Cargo.toml                  Workspace Cargo
crates/
  app/                      Finestra GPUI, rendering, input, tab e pannelli
  terminal/                 Adapter del motore VT, griglia e selezione
  pty/                      PTY, thread di I/O e verifica attività processi
  config/                   Preferenze TOML, validazione e salvataggio
  workspace/                Modello e operazioni su workspace e layout
  i18n/                     Catalogo delle scritte dell'interfaccia (inglese) e funzioni t / tr
  update/                   Aggiornamenti: manifest firmato, versioni, chiave pubblica, download e installazione
  */tests/                  Test dei rispettivi crate
docs/
  project.md                Specifica e direzione del progetto
  screenshots/              Esportazioni FigCraft usate in questo README
```

Il modello workspace è separato dalla GUI e include validazione e serializzazione dello stato. L'app usa il layout in memoria e lo salva con questo modello, in un solo workspace; i processi delle sessioni non vengono salvati.

### Verifiche

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

I test coprono, tra le altre cose, parser e risposte terminali, configurazione, PTY reali, layout e scorciatoie. Alcuni test sono marcati come manuali o dipendono da strumenti installati localmente. Le verifiche automatiche non sostituiscono la prova interattiva della GUI, delle combinazioni di tastiera, dell'IME e dei diversi backend Linux.

Il processo figlio diretto viene terminato e raccolto quando necessario; alla chiusura si terminano anche i processi della sessione e i discendenti della shell (vedi «Chiusura pulita dei processi»); i demoni che hanno creato una propria sessione non vengono toccati. Il supporto dichiarato alle piattaforme e la matrice di compatibilità con programmi terminali restano da verificare.
