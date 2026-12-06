<script lang="ts">
  import { queue } from '../lib/queue.svelte';
  import { settings } from '../lib/settings.svelte';
  import { i18n } from '../lib/i18n.svelte';
  import type { Destination, Mode } from '../lib/types';
  import { describeProfile } from '../lib/decoy';

  let { onClean, onChooseFolder, canProcess }: { onClean: () => void; onChooseFolder: () => void; canProcess: boolean } = $props();

  const t = $derived(i18n.t);
  const busy = $derived(queue.phase !== 'idle');
  const MODES: Mode[] = ['private', 'location', 'decoy'];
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
    <div class="option" role="radiogroup" aria-label={t.modeGroup}>
      <span class="label">{t.modeLabel}</span>
      <div class="segmented">
        {#each MODES as mode (mode)}
          <button role="radio" aria-checked={settings.mode === mode} disabled={busy} onclick={() => setMode(mode)}
            title={t.modeHint[mode]}>{t.mode[mode]}</button>
        {/each}
      </div>
    </div>
    <div class="option" role="radiogroup" aria-label={t.destinationGroup}>
      <span class="label">{t.destinationLabel}</span>
      <div class="segmented">
        <button role="radio" aria-checked={settings.destination === 'beside'} disabled={busy} onclick={() => setDestination('beside')}
          title={t.besideHint}>{t.beside}</button>
        <button role="radio" aria-checked={settings.destination === 'folder'} disabled={busy} onclick={() => setDestination('folder')}
          title={t.folderHint}>{t.folder}</button>
        <button role="radio" aria-checked={settings.destination === 'replace'} disabled={busy} onclick={() => setDestination('replace')}
          title={t.replaceHint}>{t.replace}</button>
      </div>
      {#if settings.destination === 'folder'}
        <button class="folder" disabled={busy || !canProcess} onclick={onChooseFolder} title={settings.outputDir || t.chooseFolder}>
          {settings.outputDir ? shortPath(settings.outputDir) : t.chooseFolder}
        </button>
      {/if}
    </div>
  </div>

  {#if settings.mode === 'decoy'}
    <div class="decoy">
      <span class="label">{t.decoyNext}</span>
      <strong>{describeProfile(queue.profile, t.locale)}</strong>
      <button class="link" disabled={busy} onclick={() => queue.newProfile()}>{t.otherProfile}</button>
    </div>
  {/if}

  <div class="status" role="status" aria-live="polite">
    {#if queue.phase === 'cleaning'}
      <div class="progress" aria-hidden="true"><span style:width={`${percent}%`}></span></div>
      <span>{queue.stopRequested ? t.finishing : t.cleaningProgress(queue.progress.done + 1, queue.progress.total)}</span>
    {:else if queue.phase === 'reading'}
      <span>{queue.stopRequested ? t.stopping : t.readingProgress}</span>
    {:else if queue.notice}
      <span class={queue.notice.tone}>{queue.notice.text()}</span>
    {:else if queue.items.length}
      <span class="muted">
        {#if queue.totals.withLocation}{t.withLocation(queue.totals.withLocation)} · {/if}{t.doneCount(queue.totals.done)}
      </span>
    {/if}
  </div>

  {#if busy}
    <button class="button" onclick={() => queue.stop()} disabled={queue.stopRequested}>{t.stop}</button>
  {:else}
    <button class="button primary" onclick={onClean} disabled={!ready || !canProcess} title="Ctrl+Enter">
      {ready ? t.cleanFiles(ready) : t.clean}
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
