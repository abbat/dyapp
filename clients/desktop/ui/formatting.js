import { locale, strings } from './locale.js';

const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
/** @param {number} bytes */
const sizeText = (bytes) => {
  let unit = 0;
  let value = bytes;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit ? 1 : 0;
  const number = new Intl.NumberFormat(locale, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(value);
  return `${number} ${strings[`usage.unit.${units[unit]}`]}`;
};

/** @param {{ sentAtMs?: number | null } | null | undefined} message */
const chatTime = (message) =>
  message?.sentAtMs == null
    ? ''
    : new Intl.DateTimeFormat(document.documentElement.lang, {
        dateStyle: 'short',
        timeStyle: 'short',
      }).format(new Date(message.sentAtMs));
/** @param {{ sentAtMs?: number | null } | null | undefined} message */
const chatClock = (message) =>
  message?.sentAtMs == null
    ? ''
    : new Intl.DateTimeFormat(document.documentElement.lang, {
        hour: '2-digit',
        minute: '2-digit',
      }).format(new Date(message.sentAtMs));
export { sizeText, chatTime, chatClock };
