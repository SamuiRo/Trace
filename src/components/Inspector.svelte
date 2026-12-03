<script lang="ts">
  import Icon from './Icon.svelte';
  import { queue } from '../lib/queue.svelte';
  import { settings } from '../lib/settings.svelte';
  import { categorize, findings } from '../lib/categories';
  import { count, dirname, errorText, fileSize, FIELDS, PRIVATE_FIELDS } from '../lib/format';
  import * as api from '../lib/api';

  let query = $state('');
  let showTechnical = $state(false);
  let previewFailed = $state<Record<string, boolean>>({});

  const item = $derived(queue.selected);
  const image = $derived(item?.image);
  const previewUrl = $derived(item ? queue.previews[item.path] : null);

  $effect(() => {
    if (item?.image) void queue.loadPreview(item.path);
  });

  const categories = $derived.by(() => {
    if (!image) return [];
    const needle = query.trim().toLowerCase();
    const visible = image.entries.filter((entry) =>
      (showTechnical || entry.sensitive || needle) &&
      (!needle || `${entry.name} ${entry.group} ${entry.value}`.toLowerCase().includes(needle)));
    return categorize(visible);
  });
  const technicalCount = $derived(image?.entries.filter((e) => !e.sensitive).length ?? 0);
  const kinds = $derived(image ? findings(image.entries) : []);

  async function reveal(path: string) {
    try { await api.reveal(path); } catch (error) { queue.say(errorText(error), 'error'); }
  }
</script>

<section class="pane" aria-label="Відомості про зображення">
  {#if !item}
    <div class="placeholder">
      <p>Виберіть зображення у списку, щоб побачити, які дані в ньому записані.</p>
    </div>
  {:else}
    <div class="scroll">
      {#if image}
        <div class="preview">
          {#if previewUrl && !previewFailed[item.path]}
            <img src={previewUrl} alt={`Попередній перегляд: ${item.name}`} onerror={() => { previewFailed[item.path] = true; }} />
          {:else}
            <div class="no-preview">
              <Icon name="image" size={28} />
              <span>Попередній перегляд {image.format} недоступний</span>
            </div>
          {/if}
        </div>
      {/if}

      <header class="head">
        <h2 title={item.name}>{item.name}</h2>
        <p class="path" title={item.path}>{dirname(item.path)}</p>
        {#if image}
          <p class="facts">
            {image.format} · {fileSize(image.size)}{#if image.width && image.height} · {image.width}×{image.height} пкс{/if}
          </p>
        {/if}
      </header>

      {#if item.status === 'error'}
        <div class="callout bad" role="alert">
          <strong>{item.failedStep === 'read' ? 'Файл не вдалося прочитати' : 'Копію не збережено'}</strong>
          <p>{item.error}</p>
          <button class="button small" disabled={queue.phase !== 'idle'} onclick={() => queue.retry(item.path)}><Icon name="retry" size={14} /> Спробувати ще раз</button>
        </div>
      {:else if item.status === 'done' && item.result}
        <div class="callout ok">
          <strong>Очищену копію збережено</strong>
          <p>
            Прибрано {count(item.result.removed, FIELDS)}.
            {item.result.pixelsVerified ? 'Дані зображення звірено: пікселі не змінилися.' : 'Повторне читання не знайшло цільових полів.'}
          </p>
          {#if item.decoy}
            <p>
              Записано {count(item.result.written, ['вигадане поле', 'вигадані поля', 'вигаданих полів'])}:
              {item.decoy.make} {item.decoy.model}, {item.decoy.dateTime.replace(/^(\d{4}):(\d{2}):(\d{2})/, '$3.$2.$1')}
              (UTC{item.decoy.offset}), {item.decoy.latitude.toFixed(5)}, {item.decoy.longitude.toFixed(5)}.
            </p>
          {/if}
          <p class="output" title={item.result.outputPath}>{item.result.outputPath}</p>
          <button class="button small" onclick={() => reveal(item.result!.outputPath)}><Icon name="reveal" size={14} /> Показати у теці</button>
        </div>
      {:else if image}
        <div class="summary">
          {#if image.sensitiveCount}
            <p><strong class="private">{count(image.sensitiveCount, PRIVATE_FIELDS)}</strong>: {kinds.join(', ')}.</p>
            {#if settings.mode === 'decoy'}
              <p class="hint">
                {image.format === 'GIF'
                  ? 'GIF буде лише очищено: вигадані дані камери в GIF виглядали б неправдоподібно.'
                  : 'Їх буде прибрано, а замість них записано вигадані пристрій, дату, місце й параметри зйомки.'}
              </p>
            {:else if settings.mode === 'location'}
              <p class="hint">
                {image.locationCount
                  ? `Режим «Лише геолокація» прибере ${count(image.locationCount, FIELDS)}, решта залишиться.`
                  : 'Геолокації немає: у режимі «Лише геолокація» копія майже не відрізнятиметься.'}
              </p>
            {/if}
          {:else}
            <p>Приватних полів не знайдено. Копія все одно пройде повторну перевірку.</p>
          {/if}
        </div>
      {/if}

      {#each image?.warnings ?? [] as warning}<div class="callout bad"><p>{warning}</p></div>{/each}

      {#if image}
        <div class="filters">
          <label class="search">
            <Icon name="search" size={14} />
            <input type="search" placeholder="Пошук у полях" bind:value={query} aria-label="Пошук у метаданих" />
          </label>
          <label class="check"><input type="checkbox" bind:checked={showTechnical} /> Технічні дані ({technicalCount})</label>
        </div>

        {#each categories as category (category.id)}
          <section class="category" class:technical={category.id === 'technical'}>
            <h3>{category.title} <span>{category.entries.length}</span></h3>
            <dl>
              {#each category.entries as entry (entry.key)}
                <div class="entry">
                  <dt title={entry.key}>{entry.name}<span>{entry.group}</span></dt>
                  <dd>{entry.value}</dd>
                </div>
              {/each}
            </dl>
          </section>
        {:else}
          <p class="nothing">{query ? 'Нічого не знайдено.' : 'Тут порожньо. Увімкніть «Технічні дані», щоб побачити решту полів.'}</p>
        {/each}

        <p class="scope">
          Показано дані оригіналу. Колірний профіль і орієнтація зберігаються. Назва файлу, системні дати
          й те, що видно на самому зображенні, не змінюються.
        </p>
      {/if}
    </div>
  {/if}
</section>

<style>
  .pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; background: var(--surface-raised); }
  .placeholder { padding: 24px; color: var(--text-muted); max-width: 36ch; }
  .scroll { overflow: auto; flex: 1; padding-bottom: 24px; }

  .preview { height: 220px; background: var(--preview-bg); display: grid; place-items: center; border-bottom: 1px solid var(--line); }
  .preview img { max-width: 100%; max-height: 220px; object-fit: contain; display: block; }
  .no-preview { display: flex; flex-direction: column; align-items: center; gap: 8px; color: var(--text-muted); font-size: 12px; }

  .head { padding: 14px 20px 0; }
  h2 { font-size: 15px; font-weight: 600; overflow-wrap: anywhere; line-height: 1.35; }
  .path { font-size: 12px; color: var(--text-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: 2px; user-select: text; }
  .facts { font-size: 12px; color: var(--text-muted); margin-top: 2px; font-variant-numeric: tabular-nums; }

  .summary { padding: 12px 20px 0; font-size: 13px; }
  .summary .private { color: var(--private); }
  .hint { color: var(--text-muted); font-size: 12px; margin-top: 4px; }

  .callout { margin: 12px 20px 0; padding: 12px 14px; border-radius: var(--radius); font-size: 13px; display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .callout p { overflow-wrap: anywhere; }
  .callout .button { margin-top: 6px; }
  .callout.ok { background: var(--ok-surface); color: var(--ok-text); }
  .callout.bad { background: var(--bad-surface); color: var(--bad-text); }
  .output { font-size: 12px; opacity: 0.85; user-select: text; }

  .filters { display: flex; align-items: center; gap: 12px; padding: 16px 20px 6px; flex-wrap: wrap; }
  .search { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 160px; height: 30px; padding: 0 8px; border-radius: var(--radius); background: var(--field); color: var(--text-muted); }
  .search:focus-within { outline: 2px solid var(--focus); outline-offset: 0; }
  .search input { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--text); font-size: 13px; outline: none; }
  .check { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--text-muted); white-space: nowrap; }
  .check input { accent-color: var(--accent); margin: 0; }

  .category { padding: 10px 20px 0; }
  h3 { font-size: 12px; font-weight: 600; color: var(--text); padding: 6px 0; display: flex; gap: 6px; }
  h3 span { color: var(--text-muted); font-weight: 400; font-variant-numeric: tabular-nums; }
  .category:not(.technical) h3 { color: var(--private-text); }
  dl { margin: 0; }
  .entry { display: grid; grid-template-columns: minmax(110px, 38%) minmax(0, 1fr); gap: 12px; padding: 5px 0; border-top: 1px solid var(--line); font-size: 12px; }
  dt { color: var(--text-muted); overflow-wrap: anywhere; }
  dt span { display: block; font-size: 11px; opacity: 0.75; }
  dd { margin: 0; font-family: var(--mono); overflow-wrap: anywhere; white-space: pre-wrap; max-height: 120px; overflow: auto; user-select: text; }
  .nothing { padding: 16px 20px; color: var(--text-muted); font-size: 12px; }
  .scope { padding: 16px 20px 0; font-size: 12px; color: var(--text-muted); max-width: 60ch; }
</style>
