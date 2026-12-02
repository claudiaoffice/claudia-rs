// How Claudia says a size in bytes (E3.13): one formatter for Fonts…, Add font… and Server settings ▸ Fonts, with the
// number written for the App Language ("1.5 GB", German "1,5 GB"). MB and GB are binary (MiB, GiB), as the pages say.
import { languageNow, translate } from './i18n'

type T = (msgid: string, vars?: Record<string, string | number>) => string

const MB = 1024 * 1024
const GB = 1024 * MB

/** `n` with at most one decimal, as the App Language writes it. */
function number(n: number, decimals: number, language: string): string {
  return new Intl.NumberFormat(language, { minimumFractionDigits: decimals, maximumFractionDigits: decimals, useGrouping: false }).format(n)
}

/** A number of megabytes with one decimal, "0" for none and never "0.0" for some bytes: how much of a download
 *  has arrived ("0.4 of 1.2 MB"). */
export function megabytesNumber(bytes: number, language = languageNow()): string {
  return bytes ? number(Math.max(0.1, Math.round((bytes / MB) * 10) / 10), 1, language) : '0'
}

/** A size in words: MB below a GB (one decimal below 10 MB, and never "0.0 MB" for some bytes), GB from there
 *  ("140 MB", "1.5 GB"); `t` for a page that brings its own translator, `language` for the number. */
export function sizeWords(bytes: number, t: T = translate, language = languageNow()): string {
  if (bytes >= GB) {
    const gb = Math.round((bytes / GB) * 10) / 10
    return t('{n} GB', { n: number(gb, Number.isInteger(gb) ? 0 : 1, language) })
  }
  const mb = bytes / MB
  return t('{n} MB', { n: mb < 10 && mb > 0 ? megabytesNumber(bytes, language) : number(Math.round(mb), 0, language) })
}
