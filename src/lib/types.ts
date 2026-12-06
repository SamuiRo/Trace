import type { Decoy } from './decoy';

export interface MetadataEntry {
  key: string;
  group: string;
  name: string;
  value: string;
  sensitive: boolean;
  location: boolean;
}

export interface ImageInfo {
  path: string;
  name: string;
  size: number;
  format: string;
  width: number | null;
  height: number | null;
  entries: MetadataEntry[];
  sensitiveCount: number;
  locationCount: number;
  warnings: string[];
}

export interface CleanResult {
  outputPath: string;
  remainingSensitive: number;
  removed: number;
  pixelsVerified: boolean;
  written: number;
  warnings: string[];
}

export interface CollectedPaths {
  files: string[];
  skipped: number;
  truncated: boolean;
}

export type Mode = 'private' | 'location' | 'decoy';
export type Destination = 'beside' | 'folder' | 'replace';
export type Lang = 'uk' | 'en';
export type Theme = 'system' | 'light' | 'dark';

export interface QueueItem {
  path: string;
  name: string;
  image?: ImageInfo;
  status: 'reading' | 'ready' | 'cleaning' | 'done' | 'error';
  /** Which step failed, so retry knows whether to re-read or re-clean. */
  failedStep?: 'read' | 'clean';
  error?: string;
  result?: CleanResult;
  /** The original itself was overwritten with the verified result. */
  replaced?: boolean;
  /** The replacement values written in decoy mode. */
  decoy?: Decoy;
}

export const EXTENSIONS = ['jpg', 'jpeg', 'png', 'webp', 'tif', 'tiff', 'gif', 'heic', 'heif', 'avif'];
export const FORMAT_LABEL = 'JPEG, PNG, WebP, TIFF, GIF, HEIC, AVIF';
