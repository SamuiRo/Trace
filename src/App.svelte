<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
  import Mark from './Mark.svelte';
  import type { CleanResult, ImageInfo, QueueItem } from './lib/types';
  import { version } from '../package.json';

  let files = $state<QueueItem[]>([]);
  let selectedPath = $state('');
  let mode = $state<'private' | 'location'>('private');
  let outputDir = $state('');
  let busy = $state<'reading' | 'cleaning' | null>(null);
  let dragging = $state(false);
  let notice = $state('');
  let cancelRequested = $state(false);
  let completed = $state(0);
  let total = $state(0);
  let onlySensitive = $state(false);
  const desktop = isTauri();

  const selected = $derived(files.find((file) => file.path === selectedPath));
  const entries = $derived(selected?.image?.entries.filter((entry) => !onlySensitive || entry.sensitive) ?? []);
  const ready = $derived(files.filter((file) => file.image && file.status !== 'done' && file.status !== 'reading'));
  const doneCount = $derived(files.filter((file) => file.status === 'done').length);
  const privateCount = $derived(files.reduce((sum, file) => sum + (file.image?.sensitiveCount ?? 0), 0));

  function update(path: string, change: Partial<QueueItem>) {
    files = files.map((file) => file.path === path ? { ...file, ...change } : file);
  }

  function errorText(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  function size(bytes: number) {
    return bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} КБ` : `${(bytes / 1024 / 1024).toFixed(1)} МБ`;
  }

  function status(file: QueueItem) {
    if (file.status === 'reading') return 'Читання…';
    if (file.status === 'cleaning') return 'Очищення…';
    if (file.status === 'done') return 'Копію збережено';
    if (file.status === 'error') return 'Потрібна увага';
    return file.image?.sensitiveCount ? `${file.image.sensitiveCount} приватних полів` : 'Лише технічні дані';
  }

  async function addPaths(paths: string[]) {
    if (busy) return;
    notice = '';
    busy = 'reading';
    cancelRequested = false;
    try {
      for (const path of paths) {
        if (cancelRequested) break;
        if (files.some((file) => file.path === path)) continue;
        const name = path.split(/[\\/]/).pop() ?? path;
        files = [...files, { path, name, status: 'reading' }];
        selectedPath ||= path;
        try {
          const image = await invoke<ImageInfo>('inspect_image', { path });
          update(path, { image, status: 'ready' });
        } catch (error) {
          update(path, { status: 'error', error: errorText(error) });
        }
      }
    } finally { busy = null; }
  }

  async function browse() {
    if (!desktop) { notice = 'Вибір файлів доступний у desktop-версії Trace. Запуск: npm run desktop:dev'; return; }
    try {
      const paths = await open({ multiple: true, directory: false, filters: [{ name: 'Зображення', extensions: ['jpg', 'jpeg', 'png', 'webp'] }] });
      if (paths) await addPaths(Array.isArray(paths) ? paths : [paths]);
    } catch (error) { notice = errorText(error); }
  }

  async function chooseOutput() {
    try {
      const directory = await open({ directory: true, multiple: false, title: 'Де зберегти очищені копії?' });
      if (typeof directory === 'string') outputDir = directory;
    } catch (error) { notice = errorText(error); }
  }

  async function clean() {
    if (busy || !ready.length) return;
    if (!outputDir) await chooseOutput();
    if (!outputDir) return;
    const batch = [...ready];
    const batchMode = mode;
    const destination = outputDir;
    busy = 'cleaning';
    cancelRequested = false;
    completed = 0;
    total = batch.length;
    notice = '';
    try {
      for (const file of batch) {
        if (cancelRequested) break;
        update(file.path, { status: 'cleaning', error: undefined });
        try {
          const result = await invoke<CleanResult>('clean_image', { path: file.path, outputDir: destination, mode: batchMode });
          update(file.path, { status: 'done', outputPath: result.outputPath });
        } catch (error) {
          update(file.path, { status: 'error', error: errorText(error) });
        }
        completed += 1;
      }
      notice = cancelRequested
        ? `Зупинено після поточного файлу. Оброблено ${completed} із ${total}.`
        : `Оброблено ${completed} ${completed === 1 ? 'файл' : 'файлів'}. Результат кожного — у списку.`;
    } finally { busy = null; }
  }

  function remove(path: string) {
    files = files.filter((file) => file.path !== path);
    if (selectedPath === path) selectedPath = files[0]?.path ?? '';
  }

  onMount(() => {
    if (!desktop) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebviewWindow().onDragDropEvent((event) => {
      if (event.payload.type === 'over') dragging = !busy;
      if (event.payload.type === 'leave') dragging = false;
      if (event.payload.type === 'drop') {
        dragging = false;
        void addPaths(event.payload.paths);
      }
    }).then((cleanup) => { if (disposed) cleanup(); else unlisten = cleanup; })
      .catch((error) => { notice = errorText(error); });
    return () => { disposed = true; unlisten?.(); };
  });
</script>

<svelte:head><title>Trace — очищення метаданих</title></svelte:head>

<div class="app-shell">
  <aside class="sidebar">
    <a class="brand" href="#main" aria-label="Trace — головна"><span class="brand-icon"><Mark /></span>Trace<span class="version">{version}</span></a>
    <div class="workspace-label">РОБОЧИЙ ПРОСТІР</div>
    <div class="nav-current"><span aria-hidden="true">▧</span> Очищення зображень <span class="nav-dot"></span></div>
    <div class="sidebar-bottom">
      <div class="local-symbol" aria-hidden="true">⌁</div>
      <strong>Ваші файли. Ваш пристрій.</strong>
      <p>Обробка локально.<br />Без завантаження у хмару.</p>
      <span class="license">OPEN SOURCE · MIT</span>
    </div>
  </aside>

  <main id="main">
    <header class="page-heading">
      <div><div class="eyebrow">МЕНШЕ СЛІДІВ. БІЛЬШЕ ПРИВАТНОСТІ.</div><h1>Поділіться фото.<br /><span>Залиште особисте при собі.</span></h1><p>Перегляньте й очистіть метадані перед публікацією.</p></div>
      <span class="local-badge"><span></span> Локально та офлайн</span>
    </header>

    {#if !desktop}<div class="preview-note">Попередній перегляд інтерфейсу · Обробка файлів доступна у desktop-програмі.</div>{/if}

    <section class:dragging class="drop-zone" aria-label="Додавання зображень">
      <div class="drop-icon" aria-hidden="true"><svg width="29" height="29" viewBox="0 0 32 32" fill="none"><rect x="5" y="7" width="22" height="20" rx="4" stroke="currentColor" stroke-width="1.5"/><path d="m7 23 6-7 5 5 3-3 5 6M16 3v9m-4-5 4-4 4 4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg></div>
      <div class="drop-copy"><h2>{dragging ? 'Відпустіть файли тут' : 'Перетягніть зображення сюди'}</h2><p>JPEG, PNG, WebP <span>·</span> до 200 МБ на файл</p></div>
      <button class="button button-dark" onclick={browse} disabled={!!busy}><span aria-hidden="true">＋</span> Додати файли</button>
    </section>

    <div class="work-area">
      <section class="files-panel" aria-label="Список файлів">
        <div class="section-heading"><h2>Зображення <span class="counter">{files.length}</span></h2><button class="text-button" disabled={!!busy || !files.length} onclick={() => { files = []; selectedPath = ''; notice = ''; }}>Очистити список</button></div>
        {#if !files.length}
          <div class="empty-state"><div class="empty-art" aria-hidden="true"><div class="paper back"></div><div class="paper front"><svg width="36" height="36" viewBox="0 0 36 36" fill="none"><rect x="5" y="6" width="26" height="24" rx="3" stroke="currentColor" stroke-width="1.4"/><circle cx="13" cy="14" r="2.5" stroke="currentColor" stroke-width="1.4"/><path d="m6 26 9-8 6 6 4-4 5 5" stroke="currentColor" stroke-width="1.4"/></svg></div></div><h3>Почнімо з ваших зображень</h3><p>Додайте одне фото або цілу добірку.<br />Trace покаже, які дані приховані всередині.</p></div>
        {:else}
          <div class="file-list">
            {#each files as file (file.path)}
              <div class="file-row" class:selected={selectedPath === file.path}>
                <button class="file-select" onclick={() => { selectedPath = file.path; }} aria-pressed={selectedPath === file.path}>
                  <span class="file-icon" class:done={file.status === 'done'} aria-hidden="true">{file.status === 'done' ? '✓' : '▧'}</span>
                  <span class="file-info"><strong title={file.path}>{file.name}</strong><span>{file.image ? `${file.image.format} · ${size(file.image.size)}` : 'Зображення'}</span></span>
                  <span class="file-status" class:error={file.status === 'error'} class:success={file.status === 'done'}>{status(file)}</span>
                </button>
                <button class="remove-button" aria-label={`Прибрати ${file.name}`} disabled={!!busy} onclick={() => remove(file.path)}>×</button>
              </div>
            {/each}
          </div>
          <div class="list-summary"><span>{privateCount} приватних полів у вихідних файлах</span><span>{doneCount} копій збережено</span></div>
        {/if}
      </section>

      <section class="metadata-panel" aria-label="Метадані вибраного зображення">
        <div class="section-heading"><h2>Метадані</h2><span class="muted small">{selected?.image?.entries.length ?? 0} полів</span></div>
        {#if selected}
          <div class="metadata-file" title={selected.path}>{selected.name}</div>
          {#if selected.error}<div class="error-message" role="alert">{selected.error}</div>{/if}
          {#if selected.outputPath}<div class="success-message">Перевірену копію збережено:<br /><span>{selected.outputPath}</span></div>{/if}
          {#each selected.image?.warnings ?? [] as warning}<div class="error-message">{warning}</div>{/each}
          {#if selected.image}
            <label class="filter"><input type="checkbox" bind:checked={onlySensitive} /> Лише приватні та невідомі поля</label>
            <div class="metadata-list">
              {#each entries as entry (entry.key)}
                <div class="metadata-entry"><div><span class="tag-dot" class:sensitive={entry.sensitive}></span><span>{entry.name}</span><span class="tag-group">{entry.group}</span></div><p>{entry.value}</p></div>
              {:else}<p class="metadata-empty">Таких полів не виявлено.</p>{/each}
            </div>
            <p class="scope-note">Показано дані оригіналу. Профіль кольору й орієнтація зберігаються; назва файлу та системні дати не очищуються.</p>
          {/if}
        {:else}
          <div class="metadata-placeholder"><span aria-hidden="true">≡</span><p>Тут з’являться дані<br />вибраного зображення</p></div>
        {/if}
      </section>
    </div>

    <section class="settings-panel" aria-label="Налаштування очищення">
      <div class="section-heading"><h2>Що прибрати</h2><span class="muted small">Оригінали залишаться без змін</span></div>
      <div class="mode-options">
        <label class="mode-card" class:active={mode === 'private'}><input type="radio" bind:group={mode} value="private" disabled={!!busy} /><span><strong>Приватні метадані</strong><small>GPS, автор, камера, дати та інші вбудовані поля</small></span></label>
        <label class="mode-card" class:active={mode === 'location'}><input type="radio" bind:group={mode} value="location" disabled={!!busy} /><span><strong>Лише геолокація</strong><small>GPS і відомі поля місця зйомки</small></span></label>
      </div>
      <div class="output-setting"><span>Зберегти копії у</span><button class="folder-button" disabled={!!busy || !desktop} onclick={chooseOutput} title={outputDir || 'Виберіть папку'}><span aria-hidden="true">▱</span><span>{outputDir || 'Виберіть папку результату'}</span><span aria-hidden="true">↗</span></button></div>
    </section>

    <footer class="action-bar"><div class="action-info"><span class="safe-icon" aria-hidden="true">✓</span><div><strong>{busy === 'cleaning' ? `Обробка ${completed} із ${total}` : 'Очищені копії. Збережені оригінали.'}</strong><span>{busy === 'cleaning' ? 'Зупинка завершить поточний файл перед виходом.' : 'Кожна копія проходить повторну перевірку метаданих.'}</span></div></div>
      {#if busy}<button class="button button-light" onclick={() => { cancelRequested = true; }} disabled={cancelRequested}>{cancelRequested ? 'Зупиняємо…' : 'Зупинити'}</button>{:else}<button class="button button-primary" onclick={clean} disabled={!ready.length || !desktop}>Очистити {ready.length ? `(${ready.length})` : 'зображення'} <span aria-hidden="true">↗</span></button>{/if}
    </footer>
    <div class="notice" role="status" aria-live="polite">{notice}</div>
    <div class="footer-note">TRACE <span>·</span> Приватність починається з деталей.</div>
  </main>
</div>
