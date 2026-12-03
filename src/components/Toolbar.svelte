<script lang="ts">
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import { settings } from '../lib/settings.svelte';
  import type { Theme } from '../lib/types';

  let { onAddFiles, onAddFolder, disabled }: { onAddFiles: () => void; onAddFolder: () => void; disabled: boolean } = $props();

  const THEMES: Record<Theme, { next: Theme; label: string; icon: 'system' | 'sun' | 'moon' }> = {
    system: { next: 'light', label: 'Тема: як у системі', icon: 'system' },
    light: { next: 'dark', label: 'Тема: світла', icon: 'sun' },
    dark: { next: 'system', label: 'Тема: темна', icon: 'moon' },
  };
  const theme = $derived(THEMES[settings.theme]);
</script>

<header class="toolbar">
  <div class="brand"><Mark size={20} /><span>Trace</span></div>
  <div class="actions">
    <button class="tool" onclick={onAddFiles} {disabled} title="Додати файли (Ctrl+O)">
      <Icon name="add" /> Додати файли
    </button>
    <button class="tool" onclick={onAddFolder} {disabled} title="Додати всі зображення з теки (Ctrl+Shift+O)">
      <Icon name="folder" /> Додати теку
    </button>
  </div>
  <span class="local">Обробка лише на цьому пристрої</span>
  <button class="tool icon-only" title={`${theme.label}. Натисніть, щоб змінити`} aria-label={theme.label}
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
  .actions { display: flex; gap: 2px; }
  .local { margin-left: auto; margin-right: 8px; color: var(--text-muted); font-size: 12px; }
  .tool {
    display: inline-flex; align-items: center; gap: 7px;
    height: 32px; padding: 0 11px;
    border: 0; border-radius: var(--radius); background: transparent; color: var(--text);
    font-size: 13px;
  }
  .tool:hover:enabled { background: var(--hover); }
  .tool:active:enabled { background: var(--pressed); }
  .icon-only { width: 32px; padding: 0; justify-content: center; color: var(--text-muted); }
  @media (max-width: 900px) { .local { display: none; } .actions { margin-right: auto; } }
</style>
