// The language data of the server (E17.9, D1852): which languages its writing tools have and where the words come
// from, as Help ▸ About ▸ Data and licences shows it. Read from `GET /api/languages`.

/** Stated for words that are never checked nor hyphenated (D1843): not the same as nothing stated. */
export const NO_LANGUAGE = 'zxx'

export interface LanguageSource {
  source: string
  url: string
  licence: string
}

export interface LanguageData {
  languages: { tag: string; name: string; sources: LanguageSource[] }[]
}

/** The server's language data, or `'failed'` when it does not answer with it. */
export async function loadLanguageData(fetcher: typeof fetch = fetch): Promise<LanguageData | 'failed'> {
  try {
    const answer = await fetcher('/api/languages', { credentials: 'same-origin' })
    if (!answer.ok) return 'failed'
    const body = (await answer.json()) as { format?: number } & Partial<LanguageData>
    return body.format === 1 && Array.isArray(body.languages) ? { languages: body.languages } : 'failed'
  } catch {
    return 'failed'
  }
}

/** A language's name in the person's own language ("Deutsch" for `de` when she reads German, "German" in English),
 * from the browser, so no catalog has to carry the names of languages. The tag itself where the browser has none. */
export function languageName(tag: string, locale: string): string {
  try {
    return new Intl.DisplayNames([locale], { type: 'language' }).of(tag) ?? tag
  } catch {
    return tag
  }
}
