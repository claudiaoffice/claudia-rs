// A chart as an SVG picture for the page (E6.19, D1008): the layout library draws charts on a printed sheet from an
// image, and the chart library (Plotly, D33) is the one that can make it — in the browser, the same figure the screen
// shows, with no interface around it. Only this module loads Plotly for printing; where it cannot be had (or a figure
// cannot be drawn) the chart is left out and the preview says so.
import { marginOf } from '../charts'
import type { Session } from '../session'
import type { ChartPictures } from './sheet-document'

/** The SVG text of a data URL as Plotly's `toImage` makes it (`data:image/svg+xml,<percent-encoded markup>`). */
export function svgOfDataUrl(url: string): string | null {
  const head = 'data:image/svg+xml'
  if (!url.startsWith(head)) return null
  const at = url.indexOf(',')
  if (at < 0) return null
  const body = url.slice(at + 1)
  try {
    return url.slice(head.length, at).includes('base64') ? new TextDecoder().decode(Uint8Array.from(atob(body), (c) => c.charCodeAt(0))) : decodeURIComponent(body)
  } catch {
    return null
  }
}

/** How long an export waits for the picture of one chart before it leaves the chart out and says so (D1944, R14). */
export const PICTURE_WAIT_MS = 10_000

/** A chart as the PNG an export carries for a format that has no chart of its kind (E6.33 #607, D1942): drawn off
 * screen as the screen draws it, at twice its size so it stays sharp in print, as base64 without its data URL head;
 * `null` when it cannot be drawn within `PICTURE_WAIT_MS`. The figure is the server's, which has the light colours. */
export async function chartPng(session: Session, spec: string, w: number, h: number): Promise<string | null> {
  const drawn = (async () => {
    try {
      await session.ensureFigure(spec)
      const figure = session.figureOf(spec)
      if (!figure) return null
      const plotly = await import('plotly.js-dist-min')
      const layout = { ...figure.layout, width: w, height: h, margin: marginOf(figure), autosize: false }
      const chart = { data: figure.data, layout } as unknown as Parameters<typeof plotly.default.toImage>[0]
      const url = await plotly.default.toImage(chart, { format: 'png', width: w, height: h, scale: 2 })
      return url.startsWith('data:image/png;base64,') ? url.slice('data:image/png;base64,'.length) : null
    } catch {
      return null
    }
  })()
  const late = new Promise<null>((resolve) => setTimeout(() => resolve(null), PICTURE_WAIT_MS))
  return await Promise.race([drawn, late])
}

/** The pictures of a session's charts: its figure asked for if it is not here yet, then drawn by Plotly off screen. */
export function plotlyPictures(session: Session): ChartPictures {
  return async (spec, w, h) => {
    try {
      await session.ensureFigure(spec)
      const figure = session.figureOf(spec)
      if (!figure) return null
      const plotly = await import('plotly.js-dist-min')
      // Plotly's `toImage` takes a figure as well as a drawn chart; the layout is the one the screen draws (`ChartView.vue`)
      const layout = { ...figure.layout, width: w, height: h, margin: marginOf(figure), autosize: false }
      const drawn = { data: figure.data, layout } as unknown as Parameters<typeof plotly.default.toImage>[0]
      return svgOfDataUrl(await plotly.default.toImage(drawn, { format: 'svg', width: w, height: h }))
    } catch {
      return null
    }
  }
}
