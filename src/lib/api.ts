import { invoke, isTauri } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type { CleanResult, CollectedPaths, ImageInfo, Mode } from './types';
import type { Decoy } from './decoy';
import { EXTENSIONS } from './types';
import { demoImage, demoClean } from './demo';

export const desktop = isTauri();
/** Browser-only interface review with sample data: http://127.0.0.1:1420/?demo */
export const demo = !desktop && new URLSearchParams(location.search).has('demo');

export async function pickFiles(): Promise<string[]> {
  const result = await open({
    multiple: true,
    directory: false,
    filters: [{ name: 'Зображення', extensions: EXTENSIONS }],
  });
  return result ? (Array.isArray(result) ? result : [result]) : [];
}

export async function pickFolder(title: string): Promise<string | null> {
  const result = await open({ directory: true, multiple: false, title });
  return typeof result === 'string' ? result : null;
}

export function collect(paths: string[]): Promise<CollectedPaths> {
  if (demo) return Promise.resolve({ files: paths, skipped: 0, truncated: false });
  return invoke<CollectedPaths>('collect_images', { paths });
}

export function inspect(path: string): Promise<ImageInfo> {
  if (demo) return demoImage(path);
  return invoke<ImageInfo>('inspect_image', { path });
}

export function clean(path: string, outputDir: string, mode: Mode, decoy: Decoy | null): Promise<CleanResult> {
  if (demo) return demoClean(path, outputDir, mode);
  return invoke<CleanResult>('clean_image', { path, outputDir, mode, decoy });
}

export async function preview(path: string): Promise<string | null> {
  if (demo) return null;
  const bytes = await invoke<ArrayBuffer>('preview_image', { path });
  return URL.createObjectURL(new Blob([bytes]));
}

export function reveal(path: string): Promise<void> {
  if (demo) return Promise.resolve();
  return invoke('reveal_path', { path });
}
