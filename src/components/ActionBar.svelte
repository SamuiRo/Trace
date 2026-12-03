<script lang="ts">
  import { queue } from '../lib/queue.svelte';
  import { settings } from '../lib/settings.svelte';
  import { count, FILES } from '../lib/format';
  import type { Destination, Mode } from '../lib/types';
  import { describeProfile } from '../lib/decoy';

  let { onClean, onChooseFolder, canProcess }: { onClean: () => void; onChooseFolder: () => void; canProcess: boolean } = $props();

  const busy = $derived(queue.phase !== 'idle');
  const ready = $derived(queue.cleanable.length);
  const percent = $derived(queue.progress.total ? (queue.progress.done / queue.progress.total) * 100 : 0);

  /** The end of a path is what identifies a folder; keep the last two parts. */
  function shortPath(path: string) {
    const parts = path.split(/[\\/]/).filter(Boolean);
    return parts.length > 2 ? `…${path.includes('\\') ? '\\' : '/'}${parts.slice(-2).join(path.includes('\\') ? '\\' : '/')}` : path;
  }

  function setMode(mode: Mode) { settings.mode = mode; settings.save(); }
  function setDestination(destination: Destination) {
    settings.destination = destination;
    settings.save();
    if (destination === 'folder' && !settings.outputDir) onChooseFolder();
  }
</script>

<footer class="bar">
  <div class="options">
    <div class="option" role="radiogroup" aria-label="Що прибрати">
      <span class="label">Прибрати</span>
      <div class="segmented">
        <button role="radio" aria-checked={settings.mode === 'private'} disabled={busy} onclick={() => setMode('private')}
          title="GPS, автор, пристрій, дати, коментарі та інші вбудовані поля">Усі приватні дані</button>
        <button role="radio" aria-checked={settings.mode === 'location'} disabled={busy} onclick={() => setMode('location')}
          title="GPS і відомі поля місця зйомки; решта залишається">Лише геолокацію</button>
        <button role="radio" aria-checked={settings.mode === 'decoy'} disabled={busy} onclick={() => setMode('decoy')}
          title="Прибрати приватні дані й записати правдоподібні вигадані: пристрій, дату, місце, параметри зйомки">Замінити вигаданими</button>
      </div>
    </div>
    <div class="option" role="radiogroup" aria-label="Куди зберегти копії">
      <span class="label">Копії</span>
      <div class="segmented">
        <button role="radio" aria-checked={settings.destination === 'beside'} disabled={busy} onclick={() => setDestination('beside')}
          title="Поруч з оригіналом, з суфіксом _clean">Поруч з оригіналом</button>
        <button role="radio" aria-checked={settings.destination === 'folder'} disabled={busy} onclick={() => setDestination('folder')}>В окрему теку</button>
      </div>
      {#if settings.destination === 'folder'}
        <button class="folder" disabled={busy || !canProcess} onclick={onChooseFolder} title={settings.outputDir || 'Вибрати теку'}>
          {settings.outputDir ? shortPath(settings.outputDir) : 'Вибрати теку…'}
        </button>
      {/if}
    </div>
  </div>

  {#if settings.mode === 'decoy'}
    <div class="decoy">
      <span class="label">Вигадана зйомка для наступної пачки</span>
      <strong>{describeProfile(queue.profile)}</strong>
      <button class="link" disabled={busy} onclick={() => queue.newProfile()}>Інший набір</button>
    </div>
  {/if}

  <div class="status" role="status" aria-live="polite">
    {#if queue.phase === 'cleaning'}
      <div class="progress" aria-hidden="true"><span style:width={`${percent}%`}></span></div>
      <span>{queue.stopRequested ? 'Завершуємо поточний файл…' : `Очищення ${queue.progress.done + 1} з ${queue.progress.total}`}</span>
    {:else if queue.phase === 'reading'}
      <span>{queue.stopRequested ? 'Зупиняємо…' : 'Читання метаданих…'}</span>
    {:else if queue.notice}
      <span class={queue.notice.tone}>{queue.notice.text}</span>
    {:else if queue.items.length}
      <span class="muted">
        {#if queue.totals.withLocation}{count(queue.totals.withLocation, FILES)} з геолокацією · {/if}{queue.totals.done} збережено
      </span>
    {/if}
  </div>

  {#if busy}
    <button class="button" onclick={() => queue.stop()} disabled={queue.stopRequested}>Зупинити</button>
  {:else}
    <button class="button primary" onclick={onClean} disabled={!ready || !canProcess} title="Ctrl+Enter">
      {ready ? `Очистити ${count(ready, FILES)}` : 'Очистити'}
    </button>
  {/if}
</footer>

<style>
  .bar {
    display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 20px;
    padding: 10px 16px; background: var(--surface-sunken); border-top: 1px solid var(--line);
  }
  .options { display: flex; gap: 20px; flex-wrap: wrap; }
  .option { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .label { font-size: 12px; color: var(--text-muted); }
  .segmented { display: flex; padding: 2px; border-radius: calc(var(--radius) + 2px); background: var(--field); }
  .segmented button { height: 28px; padding: 0 10px; border: 0; border-radius: var(--radius); background: transparent; color: var(--text-muted); font-size: 12px; white-space: nowrap; }
  .segmented button:hover:enabled { color: var(--text); }
  .segmented button[aria-checked='true'] { background: var(--surface-raised); color: var(--text); font-weight: 600; box-shadow: 0 0 0 1px var(--line-strong); }
  .folder { max-width: 260px; height: 28px; padding: 0 8px; border: 0; border-radius: var(--radius); background: transparent; color: var(--accent-text); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .folder:hover:enabled { background: var(--hover); }
  .status { display: flex; align-items: center; gap: 10px; min-width: 0; font-size: 12px; justify-content: flex-end; text-align: right; }
  .status span { overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .muted, .info { color: var(--text-muted); }
  .success { color: var(--ok); }
  .error { color: var(--bad); }
  .progress { width: 120px; height: 4px; border-radius: 2px; background: var(--line-strong); overflow: hidden; flex-shrink: 0; }
  .progress span { display: block; height: 100%; background: var(--accent); transition: width 0.2s; }
  .primary { min-width: 150px; }
  .decoy { grid-column: 1 / -1; grid-row: 2; display: flex; align-items: baseline; gap: 10px; font-size: 12px; min-width: 0; }
  .decoy strong { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .link { border: 0; background: none; padding: 2px 6px; border-radius: var(--radius); color: var(--accent-text); font-size: 12px; }
  .link:hover:enabled { background: var(--hover); }
  @media (max-width: 1100px) { .bar { grid-template-columns: 1fr auto; } .status { grid-column: 1 / -1; grid-row: 3; justify-content: flex-start; text-align: left; } }
</style>
