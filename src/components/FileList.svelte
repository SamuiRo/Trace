<script lang="ts">
  import Icon from './Icon.svelte';
  import { queue } from '../lib/queue.svelte';
  import { fileSize } from '../lib/format';
  import { i18n } from '../lib/i18n.svelte';
  import { FORMAT_LABEL, type QueueItem } from '../lib/types';

  let { onAddFiles, onAddFolder, canAdd }: { onAddFiles: () => void; onAddFolder: () => void; canAdd: boolean } = $props();

  let list = $state<HTMLElement>();
  const t = $derived(i18n.t);

  function details(item: QueueItem) {
    const image = item.image;
    if (!image) return item.status === 'error' ? t.readFailed : t.readingMetadata;
    const parts = [image.format, fileSize(image.size)];
    if (image.width && image.height) parts.push(`${image.width}×${image.height}`);
    return parts.join(' · ');
  }

  function onKey(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      queue.move(event.key === 'ArrowDown' ? 1 : -1);
      list?.querySelector(`[data-path="${CSS.escape(queue.selectedPath)}"]`)?.scrollIntoView({ block: 'nearest' });
    } else if ((event.key === 'Delete' || event.key === 'Backspace') && queue.selectedPath) {
      event.preventDefault();
      queue.remove(queue.selectedPath);
    }
  }
</script>

<section class="pane" aria-label={t.images}>
  <div class="pane-head">
    <h2>{t.images}</h2>
    {#if queue.items.length}<span class="count">{queue.items.length}</span>{/if}
    <button class="link" onclick={() => queue.clear()} disabled={queue.phase !== 'idle' || !queue.items.length}>{t.clearList}</button>
  </div>

  {#if !queue.items.length}
    <div class="empty">
      <p class="empty-title">{t.emptyTitle}</p>
      <p class="empty-sub">{t.emptySub}</p>
      <div class="empty-actions">
        <button class="button" onclick={onAddFiles} disabled={!canAdd}><Icon name="add" /> {t.addFiles}</button>
        <button class="button" onclick={onAddFolder} disabled={!canAdd}><Icon name="folder" /> {t.addFolder}</button>
      </div>
      <p class="formats">{FORMAT_LABEL} · {t.perFileLimit}</p>
    </div>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="list" role="listbox" aria-label={t.imageList} tabindex="0" bind:this={list} onkeydown={onKey}
      aria-activedescendant={queue.selectedPath ? `row-${queue.items.findIndex((i) => i.path === queue.selectedPath)}` : undefined}>
      {#each queue.items as item, index (item.path)}
        {@const image = item.image}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="row" id={`row-${index}`} data-path={item.path} role="option" tabindex="-1" aria-selected={queue.selectedPath === item.path}
          class:selected={queue.selectedPath === item.path} onclick={() => { queue.selectedPath = item.path; }}>
          <span class="state {item.status}">
            {#if item.status === 'done'}<Icon name="check" />
            {:else if item.status === 'error'}<Icon name="alert" />
            {:else if item.status === 'reading' || item.status === 'cleaning'}<span class="spinner"></span>
            {:else}<Icon name="image" />{/if}
          </span>
          <span class="text">
            <span class="name" title={item.path}>{item.name}</span>
            <span class="meta">{details(item)}</span>
          </span>
          <span class="summary">
            {#if item.status === 'reading'}<span class="muted">{t.reading}</span>
            {:else if item.status === 'cleaning'}<span class="muted">{t.cleaning}</span>
            {:else if item.status === 'done'}<span class="ok">{item.replaced ? t.replaced : t.saved}</span>
            {:else if item.status === 'error'}<span class="bad">{t.failed}</span>
            {:else if image && image.sensitiveCount}
              <span class="private">
                {#if image.locationCount}<span title={t.hasLocation}><Icon name="pin" size={14} /></span>{/if}
                {t.privateFields(image.sensitiveCount)}
              </span>
            {:else}<span class="muted">{t.noPrivate}</span>{/if}
          </span>
          <span class="row-actions">
            {#if item.status === 'error'}
              <button class="icon-button" tabindex="-1" title={t.retry} aria-label={t.retryItem(item.name)}
                disabled={queue.phase !== 'idle'} onclick={(e) => { e.stopPropagation(); void queue.retry(item.path); }}><Icon name="retry" size={14} /></button>
            {/if}
            <button class="icon-button" tabindex="-1" title={t.removeHint} aria-label={t.removeItem(item.name)}
              disabled={queue.phase === 'cleaning'} onclick={(e) => { e.stopPropagation(); queue.remove(item.path); }}><Icon name="close" size={14} /></button>
          </span>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: var(--surface); }
  .pane-head { display: flex; align-items: center; gap: 8px; height: 40px; padding: 0 12px 0 16px; border-bottom: 1px solid var(--line); flex-shrink: 0; }
  h2 { font-size: 13px; font-weight: 600; }
  .count { font-size: 12px; color: var(--text-muted); font-variant-numeric: tabular-nums; }
  .link { margin-left: auto; border: 0; background: none; color: var(--text-muted); font-size: 12px; padding: 4px 6px; border-radius: var(--radius); }
  .link:hover:enabled { color: var(--text); background: var(--hover); }

  .empty { flex: 1; display: flex; flex-direction: column; justify-content: center; padding: 32px 40px; max-width: 520px; }
  .empty-title { font-size: 20px; font-weight: 600; letter-spacing: -0.3px; line-height: 1.3; }
  .empty-sub { margin-top: 8px; color: var(--text-muted); font-size: 13px; max-width: 42ch; }
  .empty-actions { display: flex; gap: 8px; margin-top: 20px; }
  .formats { margin-top: 14px; font-size: 12px; color: var(--text-muted); }

  .list { flex: 1; overflow: auto; padding: 4px 0; outline: none; }
  .list:focus-visible .row.selected { box-shadow: inset 0 0 0 2px var(--focus); }
  .row {
    display: grid; grid-template-columns: 20px minmax(0, 1fr) auto auto; align-items: center; gap: 10px;
    min-height: 50px; padding: 6px 8px 6px 16px; cursor: default;
  }
  .row:hover { background: var(--hover); }
  .row.selected { background: var(--selected); }
  .state { display: grid; place-items: center; color: var(--text-muted); }
  .state.done { color: var(--ok); }
  .state.error { color: var(--bad); }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .name { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { font-size: 12px; color: var(--text-muted); font-variant-numeric: tabular-nums; }
  .summary { font-size: 12px; white-space: nowrap; }
  .muted { color: var(--text-muted); }
  .ok { color: var(--ok); }
  .bad { color: var(--bad); }
  .private { display: inline-flex; align-items: center; gap: 4px; color: var(--private); font-weight: 550; }
  .row-actions { display: flex; gap: 2px; visibility: hidden; }
  .row:hover .row-actions, .row.selected .row-actions { visibility: visible; }
  .spinner { width: 12px; height: 12px; border: 1.5px solid var(--line-strong); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spinner { animation: none; border-top-color: var(--line-strong); border-color: var(--accent); opacity: 0.6; } }
</style>
