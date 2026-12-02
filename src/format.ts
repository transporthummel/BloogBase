import { type TFunction } from "i18next";

// Building an Intl formatter is slow, using one is fast; a library of
// hundreds of cards would build thousands.
const formatters = new Map<string, unknown>();

function cached<T>(kind: string, language: string, options: object, make: () => T): T {
  const key = `${kind} ${language} ${JSON.stringify(options)}`;
  let f = formatters.get(key) as T | undefined;
  if (f === undefined) {
    f = make();
    formatters.set(key, f);
  }
  return f;
}

function dateTimeFormat(language: string, options: Intl.DateTimeFormatOptions) {
  return cached("date", language, options, () => new Intl.DateTimeFormat(language, options));
}

function relativeTimeFormat(language: string, options: Intl.RelativeTimeFormatOptions = {}) {
  return cached(
    "relative",
    language,
    options,
    () => new Intl.RelativeTimeFormat(language, options),
  );
}

function numberFormat(language: string, options: Intl.NumberFormatOptions = {}) {
  return cached("number", language, options, () => new Intl.NumberFormat(language, options));
}

/** "2 h 5 min", "12 min", "< 1 min", or "0 min" when nothing was played. */
export function formatPlayTime(t: TFunction, seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  if (seconds <= 0) return t("time.minutes", { count: 0 });
  if (minutes < 1) return t("time.lessThanMinute");
  const hours = Math.floor(minutes / 60);
  if (hours === 0) return t("time.minutes", { count: minutes });
  return t("time.hoursMinutes", { hours, minutes: minutes % 60 });
}

export function formatDate(language: string, epochSeconds: number): string {
  return dateTimeFormat(language, { dateStyle: "medium" }).format(new Date(epochSeconds * 1000));
}

export function formatDateTime(language: string, epochSeconds: number): string {
  return dateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" }).format(
    new Date(epochSeconds * 1000),
  );
}

const monthNames = [
  "jan",
  "feb",
  "mar",
  "apr",
  "may",
  "jun",
  "jul",
  "aug",
  "sep",
  "oct",
  "nov",
  "dec",
];

/** Year, month and day of a loose date (see below), as far as it has them. */
function parseLooseDate(raw: string): [number, number?, number?] | undefined {
  const text = raw.replace(/\[\d+\]/g, "").trim();
  const month = (name: string) => monthNames.indexOf(name.slice(0, 3).toLowerCase()) + 1;
  let parts: [number, number?, number?] | undefined;
  let m;
  if ((m = /^(\d{4})(?:-(\d{1,2})(?:-(\d{1,2}))?)?$/.exec(text))) {
    parts = [+m[1], m[2] ? +m[2] : undefined, m[3] ? +m[3] : undefined];
  } else if ((m = /^([a-z]+)\.? (?:(\d{1,2})(?:st|nd|rd|th)?,? )?(\d{4})$/i.exec(text))) {
    parts = [+m[3], month(m[1]), m[2] ? +m[2] : undefined];
  } else if ((m = /^(\d{1,2})(?:st|nd|rd|th)?\.? ([a-z]+)\.?,? (\d{4})$/i.exec(text))) {
    parts = [+m[3], month(m[2]), +m[1]];
  }
  if (!parts) return undefined;
  const [year, mon, day] = parts;
  if (mon !== undefined && (mon < 1 || mon > 12)) return undefined;
  const date = new Date(Date.UTC(year, (mon ?? 1) - 1, day ?? 1));
  if (day !== undefined && date.getUTCDate() !== day) return undefined;
  return parts;
}

/**
 * How precise a loose date is, so a text can say "on 4 July 2017" but
 * "in July 2017" or just "2017"; undefined when it isn't a date.
 */
export function looseDatePrecision(raw: string): "day" | "month" | "year" | undefined {
  const parts = parseLooseDate(raw);
  if (!parts) return undefined;
  return parts[2] !== undefined ? "day" : parts[1] !== undefined ? "month" : "year";
}

/**
 * A date as KeenWiki and the index write it ("2017-07-04", "2017-07", "2017",
 * "November 22, 1991[1]", "22 November 1991", "November 1991") in the
 * user's language, as precise as the source. Anything else is shown as is.
 */
export function formatLooseDate(language: string, raw: string): string {
  const parts = parseLooseDate(raw);
  if (!parts) return raw;
  const [year, mon, day] = parts;
  const date = new Date(Date.UTC(year, (mon ?? 1) - 1, day ?? 1));
  return dateTimeFormat(language, {
    timeZone: "UTC",
    year: "numeric",
    ...(mon !== undefined && { month: day !== undefined ? "short" : "long" }),
    ...(day !== undefined && { day: "numeric" }),
  }).format(date);
}

/**
 * A loose date in a sentence: `key` takes the precision as context, so it can
 * say "Released on 4 Jul 2017", "Released in July 2017" or "Released 2017".
 */
export function looseDateText(t: TFunction, language: string, key: string, raw: string): string {
  return t(key, { date: formatLooseDate(language, raw), context: looseDatePrecision(raw) });
}

/**
 * "just now", "5 minutes ago", "yesterday", "2 weeks ago". Days and longer
 * count calendar boundaries, so last night reads "yesterday" this morning.
 */
export function formatRelative(
  t: TFunction,
  language: string,
  epochSeconds: number,
  now: number = Date.now(),
): string {
  const then = new Date(epochSeconds * 1000);
  const today = new Date(now);
  const minutes = Math.floor((now - then.getTime()) / 60_000);
  if (minutes < 1) return t("time.justNow");
  // "auto" only for days: "last week" would count calendar weeks, which we don't.
  const rtf = relativeTimeFormat(language);
  if (minutes < 60) return rtf.format(-minutes, "minute");
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(today) - midnight(then)) / 86_400_000);
  // Shortly after midnight, "2 hours ago" says more than "yesterday".
  if (days === 0 || minutes < 6 * 60) return rtf.format(-Math.floor(minutes / 60), "hour");
  if (days < 7) return relativeTimeFormat(language, { numeric: "auto" }).format(-days, "day");
  if (days < 30) return rtf.format(-Math.floor(days / 7), "week");
  const months =
    (today.getFullYear() - then.getFullYear()) * 12 +
    today.getMonth() -
    then.getMonth() -
    (today.getDate() < then.getDate() ? 1 : 0);
  if (months < 12) return rtf.format(-Math.max(months, 1), "month");
  return rtf.format(-Math.floor(months / 12), "year");
}

export function formatNumber(language: string, n: number): string {
  return numberFormat(language).format(n);
}

const MB = 1024 * 1024;

function inUnit(language: string, bytes: number, megabytes: boolean): string {
  return megabytes
    ? numberFormat(language, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(
        bytes / MB,
      )
    : numberFormat(language).format(Math.ceil(bytes / 1024));
}

/** A download's size: "850 KB" below a megabyte, else "2.0 MB" ("2,0 MB" in German). */
export function formatDownloadSize(language: string, bytes: number): string {
  const mb = bytes >= MB;
  return `${inUnit(language, bytes, mb)} ${mb ? "MB" : "KB"}`;
}

/** Received and total of a download, both in the total's unit: "120", "400 KB". */
export function formatDownloadProgress(language: string, received: number, total: number) {
  const mb = total >= MB;
  return { received: inUnit(language, received, mb), total: formatDownloadSize(language, total) };
}

/**
 * "0.7 KB", "850 KB", "48.3 MB", "1.2 GB": kilobytes at the least, as
 * players rarely count bytes, and "KB" rather than Intl's "kB".
 */
export function formatBytes(language: string, bytes: number): string {
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1000;
  let unit = 0;
  // Up as soon as it would round to 1000: "1 MB", not "1,000 KB".
  while (value >= (unit === 0 ? 999.5 : 999.95) && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  // Under a kilobyte a fraction, which isn't 0 unless it is.
  const digits =
    unit === 0 && value > 0 && value < 1
      ? { maximumSignificantDigits: 1 }
      : { maximumFractionDigits: unit === 0 ? 0 : 1 };
  return `${numberFormat(language, digits).format(value)} ${units[unit]}`;
}
