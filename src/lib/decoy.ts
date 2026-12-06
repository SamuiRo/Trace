// Plausible replacement metadata. One profile describes a believable "trip":
// one device, one city, one afternoon. Each file in a batch gets the next shot
// of that trip: a few minutes later, a short walk away, its own exposure.
//
// Plausible, not forensically perfect: there are no maker notes, thumbnails
// or sensor-specific fields that a real camera would add.

export interface Decoy {
  make: string;
  model: string;
  software: string | null;
  lensModel: string | null;
  dateTime: string;
  offset: string;
  utcDateTime: string;
  latitude: number;
  longitude: number;
  altitude: number;
  exposureTime: number;
  fNumber: number;
  iso: number;
  focalLength: number;
  focalLength35mm: number | null;
}

interface Device {
  label: string;
  make: string;
  model: string;
  year: number;
  /** Phones whose firmware version is written: the version follows the shot date. */
  software: 'ios' | null;
  /** Fixed-lens phones: one lens. Cameras: a zoom with its aperture stops. */
  lens: string | null;
  focal: [number, number];
  apertures: number[];
  crop: number;
  iso: number[];
}

interface City {
  name: string;
  nameEn: string;
  lat: number;
  lon: number;
  alt: number;
  zone: string;
}

const DEVICES: Device[] = [
  { label: 'iPhone 12', make: 'Apple', model: 'iPhone 12', year: 2020, software: 'ios', lens: 'iPhone 12 back dual wide camera 4.2mm f/1.6', focal: [4.2, 4.2], apertures: [1.6], crop: 26 / 4.2, iso: [32, 40, 50, 64, 80, 100, 125] },
  { label: 'iPhone 13', make: 'Apple', model: 'iPhone 13', year: 2021, software: 'ios', lens: 'iPhone 13 back dual wide camera 5.1mm f/1.6', focal: [5.1, 5.1], apertures: [1.6], crop: 26 / 5.1, iso: [50, 64, 80, 100, 125, 160] },
  { label: 'iPhone 14', make: 'Apple', model: 'iPhone 14', year: 2022, software: 'ios', lens: 'iPhone 14 back dual wide camera 5.7mm f/1.5', focal: [5.7, 5.7], apertures: [1.5], crop: 26 / 5.7, iso: [50, 64, 80, 100, 125] },
  { label: 'iPhone 15 Pro', make: 'Apple', model: 'iPhone 15 Pro', year: 2023, software: 'ios', lens: 'iPhone 15 Pro back triple camera 6.765mm f/1.78', focal: [6.765, 6.765], apertures: [1.78], crop: 24 / 6.765, iso: [64, 80, 100, 125, 160] },
  { label: 'Galaxy S23', make: 'samsung', model: 'SM-S911B', year: 2023, software: null, lens: null, focal: [5.4, 5.4], apertures: [1.8], crop: 23 / 5.4, iso: [50, 64, 80, 100, 125, 160] },
  { label: 'Pixel 7', make: 'Google', model: 'Pixel 7', year: 2022, software: null, lens: null, focal: [6.81, 6.81], apertures: [1.85], crop: 24 / 6.81, iso: [45, 57, 69, 87, 103, 125] },
  { label: 'Canon EOS R6', make: 'Canon', model: 'Canon EOS R6', year: 2020, software: null, lens: 'RF24-105mm F4 L IS USM', focal: [24, 105], apertures: [4, 5, 5.6, 7.1, 8], crop: 1, iso: [100, 125, 160, 200, 400] },
  { label: 'Sony A7 III', make: 'SONY', model: 'ILCE-7M3', year: 2018, software: null, lens: 'FE 24-70mm F2.8 GM', focal: [24, 70], apertures: [2.8, 4, 5.6, 8], crop: 1, iso: [100, 125, 160, 200, 400] },
  { label: 'Fujifilm X-T4', make: 'FUJIFILM', model: 'X-T4', year: 2020, software: null, lens: 'XF18-55mmF2.8-4 R LM OIS', focal: [18, 55], apertures: [2.8, 4, 5.6, 8], crop: 1.5, iso: [160, 200, 320, 400] },
  { label: 'Nikon Z 6II', make: 'NIKON CORPORATION', model: 'NIKON Z 6_2', year: 2020, software: null, lens: 'NIKKOR Z 24-70mm f/4 S', focal: [24, 70], apertures: [4, 5.6, 8], crop: 1, iso: [100, 200, 400] },
];

const CITIES: City[] = [
  { name: 'Київ', nameEn: 'Kyiv', lat: 50.4501, lon: 30.5234, alt: 179, zone: 'Europe/Kyiv' },
  { name: 'Львів', nameEn: 'Lviv', lat: 49.8419, lon: 24.0315, alt: 296, zone: 'Europe/Kyiv' },
  { name: 'Одеса', nameEn: 'Odesa', lat: 46.4825, lon: 30.7233, alt: 40, zone: 'Europe/Kyiv' },
  { name: 'Варшава', nameEn: 'Warsaw', lat: 52.2297, lon: 21.0122, alt: 100, zone: 'Europe/Warsaw' },
  { name: 'Краків', nameEn: 'Kraków', lat: 50.0647, lon: 19.945, alt: 219, zone: 'Europe/Warsaw' },
  { name: 'Прага', nameEn: 'Prague', lat: 50.0755, lon: 14.4378, alt: 235, zone: 'Europe/Prague' },
  { name: 'Відень', nameEn: 'Vienna', lat: 48.2082, lon: 16.3738, alt: 190, zone: 'Europe/Vienna' },
  { name: 'Берлін', nameEn: 'Berlin', lat: 52.52, lon: 13.405, alt: 34, zone: 'Europe/Berlin' },
  { name: 'Лісабон', nameEn: 'Lisbon', lat: 38.7223, lon: -9.1393, alt: 45, zone: 'Europe/Lisbon' },
  { name: 'Барселона', nameEn: 'Barcelona', lat: 41.3874, lon: 2.1686, alt: 12, zone: 'Europe/Madrid' },
  { name: 'Рим', nameEn: 'Rome', lat: 41.9028, lon: 12.4964, alt: 21, zone: 'Europe/Rome' },
  { name: 'Париж', nameEn: 'Paris', lat: 48.8566, lon: 2.3522, alt: 35, zone: 'Europe/Paris' },
  { name: 'Амстердам', nameEn: 'Amsterdam', lat: 52.3676, lon: 4.9041, alt: 2, zone: 'Europe/Amsterdam' },
  { name: 'Вільнюс', nameEn: 'Vilnius', lat: 54.6872, lon: 25.2797, alt: 112, zone: 'Europe/Vilnius' },
  { name: 'Будапешт', nameEn: 'Budapest', lat: 47.4979, lon: 19.0402, alt: 102, zone: 'Europe/Budapest' },
  { name: 'Тбілісі', nameEn: 'Tbilisi', lat: 41.7151, lon: 44.8271, alt: 490, zone: 'Asia/Tbilisi' },
  { name: 'Стамбул', nameEn: 'Istanbul', lat: 41.0082, lon: 28.9784, alt: 39, zone: 'Europe/Istanbul' },
];

/** iOS releases with their month; a shot only gets a version that existed then. */
const IOS: [string, string][] = [
  ['15.4.1', '2022-03'], ['15.6', '2022-07'], ['16.1', '2022-10'], ['16.3', '2023-01'], ['16.5', '2023-05'],
  ['16.6', '2023-07'], ['17.1', '2023-10'], ['17.2.1', '2023-12'], ['17.4.1', '2024-03'], ['17.5.1', '2024-05'],
  ['17.6.1', '2024-08'], ['18.1', '2024-10'], ['18.2', '2024-12'], ['18.3.2', '2025-03'], ['18.5', '2025-05'],
  ['18.6', '2025-07'], ['26.0.1', '2025-09'], ['26.1', '2025-11'],
];

function iosAt(instant: number): string | null {
  const month = new Date(instant).toISOString().slice(0, 7);
  const released = IOS.filter(([, date]) => date < month).map(([version]) => version);
  // People update with some delay: one of the two latest versions at the time.
  return released.length ? pick(released.slice(-2)) : null;
}

const SHUTTER = [1 / 60, 1 / 100, 1 / 120, 1 / 160, 1 / 200, 1 / 250, 1 / 320, 1 / 400, 1 / 500, 1 / 640, 1 / 800, 1 / 1000, 1 / 1250, 1 / 1600, 1 / 2000];

/** A batch template: shown to the user and expanded into one decoy per file. */
export interface DecoyProfile {
  device: Device;
  city: City;
  software: string | null;
  /** UTC milliseconds of the first shot. */
  start: number;
}

function random(): number {
  const value = new Uint32Array(1);
  crypto.getRandomValues(value);
  return value[0] / 2 ** 32;
}
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)];
const between = (min: number, max: number) => min + random() * (max - min);

const DAY = 24 * 60 * 60 * 1000;

function localParts(instant: number, zone: string) {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat('en-GB', {
      timeZone: zone, hourCycle: 'h23', timeZoneName: 'longOffset',
      year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit',
    }).formatToParts(new Date(instant)).map((p) => [p.type, p.value]),
  );
  const offset = parts.timeZoneName === 'GMT' ? '+00:00' : parts.timeZoneName.replace('GMT', '').replace('−', '-');
  return { ...parts, offset } as Record<string, string>;
}

const exifDate = (p: Record<string, string>) => `${p.year}:${p.month}:${p.day} ${p.hour}:${p.minute}:${p.second}`;

export function createProfile(now = Date.now()): DecoyProfile {
  const device = pick(DEVICES);
  const city = pick(CITIES);
  // Some time after the device came out, within the last three years, not in the last two days.
  const earliest = Math.max(Date.UTC(device.year, 9, 1), now - 3 * 365 * DAY);
  const latest = now - 2 * DAY;
  let start = latest;
  for (let attempt = 0; attempt < 100; attempt++) {
    const candidate = Math.floor(between(earliest, latest));
    const hour = Number(localParts(candidate, city.zone).hour);
    if (hour >= 9 && hour <= 17) { start = candidate; break; }
  }
  return { device, city, software: device.software === 'ios' ? iosAt(start) : null, start };
}

/** Moves a point by a distance in metres in a random direction. */
function walk(lat: number, lon: number, metres: number): [number, number] {
  const angle = random() * 2 * Math.PI;
  const dLat = (metres * Math.cos(angle)) / 111_320;
  const dLon = (metres * Math.sin(angle)) / (111_320 * Math.cos((lat * Math.PI) / 180));
  return [lat + dLat, lon + dLon];
}

const round = (value: number, digits: number) => Number(value.toFixed(digits));

/** One decoy per file, in order, continuing the same walk and afternoon. */
export function expandProfile(profile: DecoyProfile, count: number): Decoy[] {
  const { device, city } = profile;
  let instant = profile.start;
  let [lat, lon] = walk(city.lat, city.lon, between(100, 1500));
  const decoys: Decoy[] = [];
  for (let index = 0; index < count; index++) {
    if (index > 0) {
      instant += Math.floor(between(40, 18 * 60)) * 1000;
      [lat, lon] = walk(lat, lon, between(20, 350));
    }
    const local = localParts(instant, city.zone);
    const utc = localParts(instant, 'UTC');
    const focal = device.focal[0] === device.focal[1] ? device.focal[0] : Math.round(between(device.focal[0], device.focal[1]));
    decoys.push({
      make: device.make,
      model: device.model,
      software: profile.software,
      lensModel: device.lens,
      dateTime: exifDate(local),
      offset: local.offset,
      utcDateTime: exifDate(utc),
      latitude: round(lat, 6),
      longitude: round(lon, 6),
      altitude: round(city.alt + between(-8, 15), 1),
      exposureTime: pick(SHUTTER),
      fNumber: pick(device.apertures),
      iso: pick(device.iso),
      focalLength: focal,
      focalLength35mm: Math.round(focal * device.crop),
    });
  }
  return decoys;
}

export function describeProfile(profile: DecoyProfile, locale: string): string {
  const date = new Intl.DateTimeFormat(locale, { timeZone: profile.city.zone, day: 'numeric', month: 'long', year: 'numeric' })
    .format(new Date(profile.start));
  const city = locale.startsWith('uk') ? profile.city.name : profile.city.nameEn;
  return `${profile.device.label} · ${city} · ${date}`;
}
