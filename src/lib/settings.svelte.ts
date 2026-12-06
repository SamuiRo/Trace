import type { Destination, Lang, Mode, Theme } from './types';

const KEY = 'trace.settings.v1';

interface Stored {
  mode: Mode;
  destination: Destination;
  outputDir: string;
  theme: Theme;
  lang: Lang;
}

/** Ukrainian for Ukrainian systems, English otherwise. */
function systemLanguage(): Lang {
  const preferred = typeof navigator === 'undefined' ? [] : navigator.languages ?? [navigator.language];
  return preferred.some((tag) => /^uk(-|$)/i.test(tag)) ? 'uk' : 'en';
}

function load(): Stored {
  const defaults: Stored = { mode: 'private', destination: 'beside', outputDir: '', theme: 'system', lang: systemLanguage() };
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return {
      mode: ['location', 'decoy'].includes(raw.mode) ? raw.mode : defaults.mode,
      destination: ['folder', 'replace'].includes(raw.destination) ? raw.destination : defaults.destination,
      outputDir: typeof raw.outputDir === 'string' ? raw.outputDir : '',
      theme: ['light', 'dark'].includes(raw.theme) ? raw.theme : 'system',
      lang: ['uk', 'en'].includes(raw.lang) ? raw.lang : defaults.lang,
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
  lang = $state<Lang>('uk');

  constructor() {
    Object.assign(this, load());
  }

  save() {
    const value: Stored = { mode: this.mode, destination: this.destination, outputDir: this.outputDir, theme: this.theme, lang: this.lang };
    try { localStorage.setItem(KEY, JSON.stringify(value)); } catch { /* storage may be unavailable */ }
  }
}

export const settings = new Settings();
