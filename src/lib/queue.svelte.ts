import * as api from './api';
import { basename, dirname, errorText } from './format';
import { i18n } from './i18n.svelte';
import { settings } from './settings.svelte';
import type { QueueItem } from './types';
import { createProfile, expandProfile, type DecoyProfile } from './decoy';

export type Tone = 'info' | 'success' | 'error';

class Queue {
  items = $state<QueueItem[]>([]);
  selectedPath = $state('');
  phase = $state<'idle' | 'reading' | 'cleaning'>('idle');
  stopRequested = $state(false);
  progress = $state({ done: 0, total: 0 });
  /** A function, so the message follows a language switch. */
  notice = $state<{ text: () => string; tone: Tone } | null>(null);
  previews = $state<Record<string, string | null>>({});
  /** The invented trip the next decoy batch will describe. */
  profile = $state<DecoyProfile>(createProfile());

  private pending: string[] = [];

  selected = $derived(this.items.find((item) => item.path === this.selectedPath));
  /** Files that can be (re)cleaned now: read successfully and not already done. */
  cleanable = $derived(this.items.filter((item) => item.image && (item.status === 'ready' || item.status === 'error')));
  totals = $derived({
    sensitive: this.items.reduce((sum, item) => sum + (item.status === 'done' ? 0 : item.image?.sensitiveCount ?? 0), 0),
    withLocation: this.items.filter((item) => item.status !== 'done' && (item.image?.locationCount ?? 0) > 0).length,
    done: this.items.filter((item) => item.status === 'done').length,
    errors: this.items.filter((item) => item.status === 'error').length,
  });

  private find(path: string) {
    return this.items.find((item) => item.path === path);
  }

  say(text: string | (() => string), tone: Tone = 'info') {
    this.notice = { text: typeof text === 'string' ? () => text : text, tone };
  }

  async add(paths: string[]) {
    if (this.phase === 'cleaning' || !paths.length) return;
    let collected;
    try {
      collected = await api.collect(paths);
    } catch (error) {
      this.say(errorText(error), 'error');
      return;
    }
    const known = new Set(this.items.map((item) => item.path));
    const fresh = collected.files.filter((path) => !known.has(path) && !this.pending.includes(path));
    const listed = collected.files.length;
    const notes = () => {
      const t = i18n.t;
      const parts: string[] = [];
      if (collected.skipped) parts.push(t.skipped(collected.skipped));
      if (collected.truncated) parts.push(t.truncated);
      if (!fresh.length && !parts.length && listed) parts.push(t.alreadyListed);
      if (!fresh.length && !listed) parts.unshift(t.noneFound);
      return parts;
    };
    this.notice = notes().length ? { text: () => capitalize(notes().join('; ')) + '.', tone: 'info' } : null;
    if (!fresh.length) return;
    this.items.push(...fresh.map((path): QueueItem => ({ path, name: basename(path), status: 'reading' })));
    this.selectedPath ||= fresh[0];
    this.pending.push(...fresh);
    if (this.phase === 'idle') await this.readPending();
  }

  private async readPending() {
    this.phase = 'reading';
    this.stopRequested = false;
    try {
      while (this.pending.length && !this.stopRequested) {
        const path = this.pending.shift()!;
        const item = this.find(path);
        if (!item) continue;
        try {
          item.image = await api.inspect(path);
          item.status = 'ready';
          item.error = undefined;
          item.failedStep = undefined;
        } catch (error) {
          item.status = 'error';
          item.failedStep = 'read';
          item.error = errorText(error);
        }
      }
      if (this.stopRequested) {
        // Files that were never read are dropped rather than left half-loaded.
        const skipped = new Set(this.pending);
        this.pending = [];
        this.items = this.items.filter((item) => !skipped.has(item.path));
        if (!this.find(this.selectedPath)) this.selectedPath = this.items[0]?.path ?? '';
      }
    } finally {
      this.phase = 'idle';
      this.stopRequested = false;
    }
  }

  /** Clean every ready file. Returns false if the user still needs to pick a folder. */
  async cleanAll(): Promise<boolean> {
    if (this.phase !== 'idle' || !this.cleanable.length) return true;
    if (settings.destination === 'folder' && !settings.outputDir) return false;
    const batch = this.cleanable.map((item) => item.path);
    const mode = settings.mode;
    // One profile per batch: consecutive shots of the same invented trip.
    const decoys = mode === 'decoy' ? expandProfile(this.profile, batch.length) : [];
    const destination = settings.destination;
    const replace = destination === 'replace';
    this.phase = 'cleaning';
    this.stopRequested = false;
    this.progress = { done: 0, total: batch.length };
    this.notice = null;
    let failed = 0;
    try {
      for (const [index, path] of batch.entries()) {
        if (this.stopRequested) break;
        const item = this.find(path);
        if (!item) continue;
        item.status = 'cleaning';
        item.error = undefined;
        try {
          const decoy = decoys[index] ?? null;
          const outputDir = replace ? null : destination === 'folder' ? settings.outputDir : dirname(path);
          item.result = await api.clean(path, outputDir, mode, decoy);
          item.decoy = decoy && item.result.written ? decoy : undefined;
          item.replaced = replace;
          item.status = 'done';
          item.failedStep = undefined;
          if (replace) await this.refresh(item);
        } catch (error) {
          item.status = 'error';
          item.failedStep = 'clean';
          item.error = errorText(error);
          failed += 1;
        }
        this.progress.done += 1;
      }
      const { done, total } = this.progress;
      const saved = done - failed;
      if (this.stopRequested) this.say(() => i18n.t.stopped(done, total), 'info');
      else if (failed) this.say(() => i18n.t.partly(saved, total, failed), 'error');
      else this.say(() => (replace ? i18n.t.allReplaced(saved) : i18n.t.allSaved(saved)), 'success');
    } finally {
      this.phase = 'idle';
      this.stopRequested = false;
    }
    return true;
  }

  /** After replacing, the inspector shows what the file holds now. */
  private async refresh(item: QueueItem) {
    try {
      item.image = await api.inspect(item.path);
    } catch {
      // The replacement was verified already; keep the previous details.
    }
    this.dropPreview(item.path);
  }

  async retry(path: string) {
    const item = this.find(path);
    if (!item || this.phase !== 'idle') return;
    if (item.failedStep === 'read' || !item.image) {
      item.status = 'reading';
      item.error = undefined;
      this.pending.push(path);
      await this.readPending();
    } else {
      item.status = 'ready';
      item.error = undefined;
    }
  }

  newProfile() {
    this.profile = createProfile();
  }

  stop() {
    this.stopRequested = true;
  }

  remove(path: string) {
    if (this.phase === 'cleaning') return;
    const index = this.items.findIndex((item) => item.path === path);
    if (index < 0) return;
    this.pending = this.pending.filter((p) => p !== path);
    this.items.splice(index, 1);
    this.dropPreview(path);
    if (this.selectedPath === path) this.selectedPath = this.items[Math.min(index, this.items.length - 1)]?.path ?? '';
  }

  clear() {
    if (this.phase !== 'idle') return;
    for (const path of Object.keys(this.previews)) this.dropPreview(path);
    this.items = [];
    this.selectedPath = '';
    this.notice = null;
  }

  move(delta: number) {
    if (!this.items.length) return;
    const index = this.items.findIndex((item) => item.path === this.selectedPath);
    const next = Math.max(0, Math.min(this.items.length - 1, (index < 0 ? 0 : index + delta)));
    this.selectedPath = this.items[next].path;
  }

  async loadPreview(path: string) {
    if (path in this.previews) return;
    this.previews[path] = null;
    try {
      const url = await api.preview(path);
      if (url && this.find(path)) this.previews[path] = url;
      else if (url) URL.revokeObjectURL(url);
    } catch {
      // No preview: the inspector shows a placeholder.
    }
  }

  private dropPreview(path: string) {
    const url = this.previews[path];
    if (url) URL.revokeObjectURL(url);
    delete this.previews[path];
  }
}

function capitalize(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export const queue = new Queue();
