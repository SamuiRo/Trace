// Sample data for reviewing the interface in a plain browser (`npm run dev`, then `/?demo`).
// Nothing here touches files; the desktop app never loads it.
import type { CleanResult, ImageInfo, MetadataEntry, Mode } from './types';
import { basename } from './format';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function entry(group: string, name: string, value: string, sensitive = true, location = false): MetadataEntry {
  return { key: `${group}:${name}`, group, name, value, sensitive, location };
}

const PHONE: MetadataEntry[] = [
  entry('File', 'FileType', 'JPEG', false),
  entry('File', 'MIMEType', 'image/jpeg', false),
  entry('File', 'ImageWidth', '4032', false),
  entry('File', 'ImageHeight', '3024', false),
  entry('IFD0', 'Make', 'Sample Phone Maker'),
  entry('IFD0', 'Model', 'Sample Phone 12'),
  entry('IFD0', 'Orientation', '6', false),
  entry('IFD0', 'Software', '17.2.1'),
  entry('IFD0', 'ModifyDate', '2026:08:14 18:42:07'),
  entry('IFD0', 'HostComputer', 'Sample Phone 12'),
  entry('ExifIFD', 'ExposureTime', '0.008333'),
  entry('ExifIFD', 'FNumber', '1.6'),
  entry('ExifIFD', 'ISO', '50'),
  entry('ExifIFD', 'DateTimeOriginal', '2026:08:14 18:42:07'),
  entry('ExifIFD', 'OffsetTimeOriginal', '+03:00'),
  entry('ExifIFD', 'LensModel', 'Sample back dual camera 4.2mm f/1.6'),
  entry('ExifIFD', 'ColorSpace', '65535', false),
  entry('GPS', 'GPSLatitudeRef', 'N', true, true),
  entry('GPS', 'GPSLatitude', '50.4501', true, true),
  entry('GPS', 'GPSLongitudeRef', 'E', true, true),
  entry('GPS', 'GPSLongitude', '30.5234', true, true),
  entry('GPS', 'GPSAltitude', '179.2', true, true),
  entry('XMP-dc', 'Creator', 'Олена Приклад'),
  entry('XMP-photoshop', 'City', 'Київ', true, true),
  entry('ICC-header', 'ProfileDescription', 'Display P3', false),
];

const SCREENSHOT: MetadataEntry[] = [
  entry('File', 'FileType', 'PNG', false),
  entry('PNG', 'ImageWidth', '2560', false),
  entry('PNG', 'ImageHeight', '1440', false),
  entry('PNG', 'BitDepth', '8', false),
  entry('PNG', 'ColorType', '6', false),
];

const EDITED: MetadataEntry[] = [
  entry('File', 'FileType', 'WEBP', false),
  entry('XMP-x', 'XMPToolkit', 'Adobe XMP Core 9.1'),
  entry('XMP-xmp', 'CreatorTool', 'Sample Photo Editor 2026 (Windows)'),
  entry('XMP-dc', 'Description', 'Вечір на набережній, дуже довгий підпис, який займає кілька рядків і перевіряє перенесення тексту в інспекторі метаданих.'),
  entry('XMP-xmpMM', 'DocumentID', 'xmp.did:6a1f0c34-0000-4b5e-9e2a-sample'),
  entry('XMP-xmpRights', 'Marked', 'True'),
];

export async function demoImage(path: string): Promise<ImageInfo> {
  await wait(250);
  const name = basename(path);
  if (name.includes('broken')) throw new Error('Вміст файлу (PNG) не відповідає розширенню (jpg)');
  const entries = name.endsWith('.png') ? SCREENSHOT : name.endsWith('.webp') ? EDITED : PHONE;
  const sensitive = entries.filter((e) => e.sensitive);
  return {
    path,
    name,
    size: name.endsWith('.png') ? 812_400 : 3_480_112,
    format: entries[0].value,
    width: name.endsWith('.png') ? 2560 : 4032,
    height: name.endsWith('.png') ? 1440 : 3024,
    entries,
    sensitiveCount: sensitive.length,
    locationCount: sensitive.filter((e) => e.location).length,
    warnings: [],
  };
}

export async function demoClean(path: string, outputDir: string | null, mode: Mode): Promise<CleanResult> {
  await wait(600);
  const info = await demoImage(path);
  const name = basename(path).replace(/(\.[^.]+)$/, '_clean$1');
  return {
    outputPath: outputDir === null ? path : `${outputDir}\\${name}`,
    remainingSensitive: mode === 'location' ? info.sensitiveCount - info.locationCount : 0,
    removed: mode === 'location' ? info.locationCount : info.sensitiveCount,
    pixelsVerified: true,
    written: mode === 'decoy' ? 22 : 0,
    warnings: [],
  };
}

export const DEMO_PATHS = [
  'D:\\Фото\\Відпустка 2026\\IMG_4821.jpg',
  'D:\\Фото\\Відпустка 2026\\IMG_4822.jpg',
  'D:\\Фото\\Знімки екрана\\Знімок екрана 2026-11-02 дуже довга назва файлу для перевірки.png',
  'D:\\Фото\\Обкладинка для статті.webp',
  'D:\\Фото\\broken.jpg',
];
