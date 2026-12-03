export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} Б`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} КБ`;
  return `${(bytes / 1024 / 1024).toFixed(1)} МБ`;
}

/** Ukrainian plural: plural(5, ['файл', 'файли', 'файлів']). */
export function plural(n: number, [one, few, many]: [string, string, string]): string {
  const tens = n % 100;
  const units = n % 10;
  if (tens >= 11 && tens <= 14) return many;
  if (units === 1) return one;
  if (units >= 2 && units <= 4) return few;
  return many;
}

export const count = (n: number, forms: [string, string, string]) => `${n} ${plural(n, forms)}`;

export const FILES: [string, string, string] = ['файл', 'файли', 'файлів'];
export const FIELDS: [string, string, string] = ['поле', 'поля', 'полів'];
export const PRIVATE_FIELDS: [string, string, string] = ['приватне поле', 'приватні поля', 'приватних полів'];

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
