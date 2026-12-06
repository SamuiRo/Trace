<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
  import Toolbar from './components/Toolbar.svelte';
  import FileList from './components/FileList.svelte';
  import Inspector from './components/Inspector.svelte';
  import ActionBar from './components/ActionBar.svelte';
  import * as api from './lib/api';
  import { DEMO_PATHS } from './lib/demo';
  import { errorText } from './lib/format';
  import { queue } from './lib/queue.svelte';
  import { settings } from './lib/settings.svelte';
  import { i18n } from './lib/i18n.svelte';

  const canProcess = api.desktop || api.demo;
  let dragging = $state(false);
  const canAdd = $derived(canProcess && queue.phase !== 'cleaning');
  const t = $derived(i18n.t);

  $effect(() => {
    document.documentElement.lang = settings.lang;
    api.setLanguage(settings.lang).catch(() => { /* messages stay in the previous language */ });
  });

  $effect(() => {
    const root = document.documentElement;
    if (settings.theme === 'system') delete root.dataset.theme;
    else root.dataset.theme = settings.theme;
  });

  async function addFiles() {
    if (!canAdd) return;
    if (api.demo) return queue.add(DEMO_PATHS);
    try { await queue.add(await api.pickFiles()); } catch (error) { queue.say(errorText(error), 'error'); }
  }

  async function addFolder() {
    if (!canAdd) return;
    if (api.demo) return queue.add(DEMO_PATHS);
    try {
      const folder = await api.pickFolder(t.pickSourceFolder);
      if (folder) await queue.add([folder]);
    } catch (error) { queue.say(errorText(error), 'error'); }
  }

  async function chooseOutput(): Promise<boolean> {
    if (api.demo) { settings.outputDir = 'D:\\Фото\\Очищені'; settings.save(); return true; }
    try {
      const folder = await api.pickFolder(t.pickOutputFolder);
      if (!folder) return false;
      settings.outputDir = folder;
      settings.save();
      return true;
    } catch (error) {
      queue.say(errorText(error), 'error');
      return false;
    }
  }

  async function clean() {
    if (queue.phase !== 'idle' || !queue.cleanable.length) return;
    if (settings.destination === 'replace') {
      const confirmed = await api
        .confirmDanger(t.confirmTitle, t.confirmReplace(queue.cleanable.length), t.confirmOk, t.confirmCancel)
        .catch((error) => { queue.say(errorText(error), 'error'); return false; });
      if (!confirmed) return;
    }
    if (!(await queue.cleanAll()) && (await chooseOutput())) await queue.cleanAll();
  }

  function onKey(event: KeyboardEvent) {
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key.toLowerCase() === 'o') {
      event.preventDefault();
      void (event.shiftKey ? addFolder() : addFiles());
    } else if (mod && event.key === 'Enter') {
      event.preventDefault();
      void clean();
    } else if (event.key === 'Escape' && queue.phase !== 'idle') {
      queue.stop();
    }
  }

  onMount(() => {
    if (!api.desktop) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebviewWindow().onDragDropEvent((event) => {
      const kind = event.payload.type;
      if (kind === 'enter' || kind === 'over') dragging = queue.phase !== 'cleaning';
      else if (kind === 'leave') dragging = false;
      else if (kind === 'drop') {
        dragging = false;
        void queue.add(event.payload.paths);
      }
    }).then((cleanup) => { if (disposed) cleanup(); else unlisten = cleanup; })
      .catch((error) => queue.say(errorText(error), 'error'));
    return () => { disposed = true; unlisten?.(); };
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <Toolbar onAddFiles={addFiles} onAddFolder={addFolder} disabled={!canAdd} />

  {#if !canProcess}
    <p class="browser-note">
      {t.browserNote[0]} <code>npm run desktop:dev</code> {t.browserNote[1]} <a href="?demo">{t.browserNote[2]}</a>.
    </p>
  {:else if api.demo}
    <p class="browser-note">{t.demoNote}</p>
  {/if}

  <main class="workspace">
    <FileList onAddFiles={addFiles} onAddFolder={addFolder} {canAdd} />
    <Inspector />
  </main>

  <ActionBar onClean={clean} onChooseFolder={chooseOutput} {canProcess} />

  {#if dragging}
    <div class="drop" aria-hidden="true"><p>{t.dropTitle}<span>{t.dropSub}</span></p></div>
  {/if}
</div>

<style>
  .app { display: flex; flex-direction: column; height: 100vh; position: relative; }
  .workspace { flex: 1; display: grid; grid-template-columns: minmax(340px, 1fr) minmax(380px, 1.1fr); min-height: 0; }
  .workspace > :global(:first-child) { border-right: 1px solid var(--line); }
  .browser-note { padding: 8px 16px; font-size: 12px; background: var(--note-surface); color: var(--note-text); }
  .browser-note code { font-family: var(--mono); }
  .drop {
    position: absolute; inset: 0; z-index: 10; display: grid; place-items: center;
    background: color-mix(in srgb, var(--surface) 82%, transparent);
    outline: 2px dashed var(--accent); outline-offset: -10px;
  }
  .drop p { font-size: 18px; font-weight: 600; display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .drop span { font-size: 13px; font-weight: 400; color: var(--text-muted); }
</style>
