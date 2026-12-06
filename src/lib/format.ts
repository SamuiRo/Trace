import { i18n } from './i18n.svelte';

export function fileSize(bytes: number): string {
  const [b, kb, mb] = i18n.t.bytes;
  if (bytes < 1024) return `${bytes} ${b}`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} ${kb}`;
  return `${(bytes / 1024 / 1024).toFixed(1)} ${mb}`;
}

export function basename(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function dirname(path: string): string {
  const index = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  if (index <= 0) return path;
  // Keep the root separator: "C:\" rather than "C:".
  return /^[A-Za-z]:$/.test(path.slice(0, index)) ? path.slice(0, index + 1) : path.slice(0, index);
}

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
