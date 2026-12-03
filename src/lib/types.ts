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
  entries: MetadataEntry[];
  sensitiveCount: number;
  locationCount: number;
  warnings: string[];
}

export interface CleanResult {
  outputPath: string;
  remainingSensitive: number;
  warnings: string[];
}

export interface QueueItem {
  path: string;
  name: string;
  image?: ImageInfo;
  status: 'reading' | 'ready' | 'cleaning' | 'done' | 'error';
  error?: string;
  outputPath?: string;
}
