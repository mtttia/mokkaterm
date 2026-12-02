// Copies the app screenshots from docs/screenshots (the single source, exported
// from MokkaTerm.figcraft) into public/shots with English names.
import { copyFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const from = join(root, '..', 'docs', 'screenshots');
const to = join(root, 'public', 'shots');
const names = {
  'terminal.png': 'terminal.png',
  'pannelli.png': 'panes.png',
  'editor-temi.png': 'theme-editor.png',
  'impostazioni.png': 'settings-appearance.png',
  'incolla.png': 'paste-dialog.png',
  'scorciatoie.png': 'shortcuts.png',
  'impostazioni-generali.png': 'settings-general.png',
  'impostazioni-generali-figlia.png': 'settings-general-dependent.png',
  'impostazioni-terminale.png': 'settings-terminal.png',
  'impostazioni-about.png': 'settings-about.png',
};
mkdirSync(to, { recursive: true });
for (const [src, dst] of Object.entries(names)) copyFileSync(join(from, src), join(to, dst));
console.log(`Synced ${Object.keys(names).length} screenshots to public/shots`);
