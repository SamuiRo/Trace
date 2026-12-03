import type { MetadataEntry } from './types';

export type CategoryId =
  | 'location'
  | 'author'
  | 'dates'
  | 'device'
  | 'description'
  | 'capture'
  | 'other'
  | 'technical';

export interface Category {
  id: CategoryId;
  title: string;
  entries: MetadataEntry[];
}

const TITLES: Record<CategoryId, string> = {
  location: 'Геолокація',
  author: 'Автор і права',
  dates: 'Дати й час',
  device: 'Пристрій і програми',
  description: 'Опис і коментарі',
  capture: 'Параметри зйомки',
  other: 'Інші вбудовані поля',
  technical: 'Технічні дані',
};

const ORDER: CategoryId[] = ['location', 'author', 'dates', 'device', 'description', 'capture', 'other', 'technical'];

const AUTHOR = /artist|author|creator|copyright|rights|owner|by-?line|credit|contact|publisher|usage|webstatement/i;
const DATES = /date|^time(created|stamp)|subsectime|offsettime|^timezone/i;
const DEVICE = /^(make|model)$|serial|lens|camera|body|firmware|software|hostcomputer|^device|uniqueid|imageuniqueid|documentid|instanceid|history/i;
const DESCRIPTION = /comment|description|title|caption|keyword|subject|headline|label|rating|instructions|^text$|^notes?$/i;
const MAKER_GROUPS = /^(MakerNotes|Apple|Canon|Nikon|Sony|Olympus|Panasonic|Pentax|Fujifilm|Samsung|Google|Huawei|Xiaomi)/i;

export function categoryOf(entry: MetadataEntry): CategoryId {
  if (!entry.sensitive) return 'technical';
  if (entry.location) return 'location';
  if (AUTHOR.test(entry.name)) return 'author';
  if (DATES.test(entry.name)) return 'dates';
  if (DEVICE.test(entry.name) || MAKER_GROUPS.test(entry.group)) return 'device';
  if (DESCRIPTION.test(entry.name)) return 'description';
  if (entry.group === 'ExifIFD') return 'capture';
  return 'other';
}

export function categorize(entries: MetadataEntry[]): Category[] {
  const buckets = new Map<CategoryId, MetadataEntry[]>();
  for (const entry of entries) {
    const id = categoryOf(entry);
    buckets.set(id, [...(buckets.get(id) ?? []), entry]);
  }
  return ORDER.filter((id) => buckets.has(id)).map((id) => ({ id, title: TITLES[id], entries: buckets.get(id)! }));
}

/** Short Ukrainian summary of what kinds of private data an image carries. */
export function findings(entries: MetadataEntry[]): string[] {
  return categorize(entries.filter((e) => e.sensitive)).map((c) => c.title.toLowerCase());
}
