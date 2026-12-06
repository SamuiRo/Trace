<script lang="ts">
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import { settings } from '../lib/settings.svelte';
  import { i18n } from '../lib/i18n.svelte';
  import type { Theme } from '../lib/types';

  let { onAddFiles, onAddFolder, disabled }: { onAddFiles: () => void; onAddFolder: () => void; disabled: boolean } = $props();

  const THEMES: Record<Theme, { next: Theme; icon: 'system' | 'sun' | 'moon' }> = {
    system: { next: 'light', icon: 'system' },
    light: { next: 'dark', icon: 'sun' },
    dark: { next: 'system', icon: 'moon' },
  };
  const t = $derived(i18n.t);
  const theme = $derived(THEMES[settings.theme]);
  const themeLabel = $derived(t.theme[settings.theme]);
</script>

<header class="toolbar">
  <div class="brand"><Mark size={20} /><span>Trace</span></div>
  <div class="actions">
    <button class="tool" onclick={onAddFiles} {disabled} title={t.addFilesHint}>
      <Icon name="add" /> {t.addFiles}
    </button>
    <button class="tool" onclick={onAddFolder} {disabled} title={t.addFolderHint}>
      <Icon name="folder" /> {t.addFolder}
    </button>
  </div>
  <button class="tool lang" title={t.languageSwitch} aria-label={t.languageSwitch}
    onclick={() => { settings.lang = settings.lang === 'uk' ? 'en' : 'uk'; settings.save(); }}>
    {settings.lang === 'uk' ? 'УКР' : 'ENG'}
  </button>
  <button class="tool icon-only" title={`${themeLabel}. ${t.themeHint}`} aria-label={themeLabel}
    onclick={() => { settings.theme = theme.next; settings.save(); }}>
    <Icon name={theme.icon} />
  </button>
</header>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 48px;
    padding: 0 10px 0 16px;
    background: var(--surface-sunken);
    border-bottom: 1px solid var(--line);
  }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 650; font-size: 15px; letter-spacing: -0.2px; color: var(--text); margin-right: 18px; }
  .brand :global(svg) { color: var(--accent); }
  .actions { display: flex; gap: 2px; margin-right: auto; }
  .tool {
    display: inline-flex; align-items: center; gap: 7px;
    height: 32px; padding: 0 11px;
    border: 0; border-radius: var(--radius); background: transparent; color: var(--text);
    font-size: 13px;
  }
  .tool:hover:enabled { background: var(--hover); }
  .tool:active:enabled { background: var(--pressed); }
  .lang { padding: 0 8px; color: var(--text-muted); font-size: 12px; font-weight: 600; letter-spacing: 0.3px; }
  .icon-only { width: 32px; padding: 0; justify-content: center; color: var(--text-muted); }
</style>
