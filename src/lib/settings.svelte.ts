import type { Destination, Mode, Theme } from './types';

const KEY = 'trace.settings.v1';

interface Stored {
  mode: Mode;
  destination: Destination;
  outputDir: string;
  theme: Theme;
}

function load(): Stored {
  const defaults: Stored = { mode: 'private', destination: 'beside', outputDir: '', theme: 'system' };
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return {
      mode: ['location', 'decoy'].includes(raw.mode) ? raw.mode : defaults.mode,
      destination: raw.destination === 'folder' ? 'folder' : defaults.destination,
      outputDir: typeof raw.outputDir === 'string' ? raw.outputDir : '',
      theme: ['light', 'dark'].includes(raw.theme) ? raw.theme : 'system',
    };
  } catch {
    return defaults;
  }
}

class Settings {
  mode = $state<Mode>('private');
  destination = $state<Destination>('beside');
  outputDir = $state('');
  theme = $state<Theme>('system');

  constructor() {
    Object.assign(this, load());
  }

  save() {
    const value: Stored = { mode: this.mode, destination: this.destination, outputDir: this.outputDir, theme: this.theme };
    try { localStorage.setItem(KEY, JSON.stringify(value)); } catch { /* storage may be unavailable */ }
  }
}

export const settings = new Settings();
