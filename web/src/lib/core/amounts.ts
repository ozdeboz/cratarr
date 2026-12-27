// A track's length and a file's size, each written one way wherever it shows (tests/amounts.test.ts holds the page to it). Pure.

/** A length in seconds as a clock says it, 2:59 or 1:02:59: its whole seconds, what is over let go, as every player's clock does. */
export function clockText(secs: number): string {
  const s = Math.floor(secs);
  const [hours, minutes] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60)];
  const two = (n: number) => String(n).padStart(2, '0');
  return hours ? `${hours}:${two(minutes)}:${two(s % 60)}` : `${minutes}:${two(s % 60)}`;
}

const UNITS = ['kB', 'MB', 'GB', 'TB'];
/** A size in bytes, 8.4 MB or 239 MB: in steps of a thousand, as disks are sold and Cratarr's rooms are counted; one decimal under a
 *  hundred. Anything at all is a kB at least. */
export function sizeText(bytes: number): string {
  const rounded = (n: number) => Number(n.toFixed(n < 100 ? 1 : 0));
  let [n, unit] = [bytes / 1000, 0];
  while (rounded(n) >= 1000 && unit < UNITS.length - 1) [n, unit] = [n / 1000, unit + 1];
  return `${bytes > 0 ? Math.max(rounded(n), unit ? 0 : 1) : 0} ${UNITS[unit]}`;
}
