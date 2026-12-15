"""Render the boards of a .penpot file as SVG (and PNG), without Penpot.

    python3 penpot/generator/tools/render.py penpot/claudia.penpot OUT [--page NAME]... [--png] [--fonts DIR]

Writes one SVG per board at the top of each page (or of the pages named with ``--page``) into ``OUT/<page>/``, and
with ``--png`` a PNG of each next to it, drawn by Playwright's Chromium (the one the end-to-end tests use). The fonts
are the @fontsource packages of the web app (``web/node_modules/@fontsource``) unless ``--fonts`` names another folder
of them; a font that is not there falls back to the browser's.

What it reads is the export format of Penpot 2 (``penpot/export-files`` version 1: a zip of one JSON per shape, with
page coordinates). It draws what the generator (``build.mjs``) and hand corrections in this file use: frames with
fills, strokes, corner radii, shadows and clipping; rects, circles and paths; texts from their laid out lines
(``positionData``, drawn the way Penpot draws them), or, for a text that has none, from its paragraphs in HTML.
Rotations, images, blend modes, blurs and inner shadows are not drawn; the script says how many shapes it skipped.
"""

from __future__ import annotations

import argparse
import html
import json
import re
import sys
import zipfile
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

ROOT_ID = "00000000-0000-0000-0000-000000000000"
REPO = Path(__file__).resolve().parents[3]
FONTSOURCE = REPO / "web" / "node_modules" / "@fontsource"
FAMILIES = {"Inter": "inter", "Fraunces": "fraunces", "JetBrains Mono": "jetbrains-mono", "Sacramento": "sacramento"}


@dataclass
class Page:
    name: str
    shapes: dict[str, dict]


@dataclass
class Canvas:
    """The SVG being written for one board: its definitions and its body, and what could not be drawn."""

    defs: list[str] = field(default_factory=list)
    body: list[str] = field(default_factory=list)
    skipped: Counter = field(default_factory=Counter)
    _ids: int = 0

    def new_id(self, kind: str) -> str:
        self._ids += 1
        return f"{kind}{self._ids}"


# --- reading -------------------------------------------------------------------------------------------------------


def read_pages(path: Path) -> list[Page]:
    """The pages of the (first) file of a .penpot export, in their order, each with all its shapes by id."""
    with zipfile.ZipFile(path) as z:
        manifest = json.loads(z.read("manifest.json"))
        if manifest.get("type") != "penpot/export-files":
            raise SystemExit(f"{path}: not a Penpot export ({manifest.get('type')})")
        file_id = manifest["files"][0]["id"]
        prefix = f"files/{file_id}/pages/"
        pages: dict[str, dict] = {}
        shapes: dict[str, dict[str, dict]] = {}
        for name in z.namelist():
            if not name.startswith(prefix) or not name.endswith(".json"):
                continue
            rest = name[len(prefix) :]
            if "/" in rest:
                shapes.setdefault(rest.split("/")[0], {})
                shape = json.loads(z.read(name))
                shapes[rest.split("/")[0]][shape["id"]] = shape
            else:
                page = json.loads(z.read(name))
                pages[page["id"]] = page
    ordered = sorted(pages.values(), key=lambda p: p.get("index", 0))
    return [Page(p["name"], shapes.get(p["id"], {})) for p in ordered]


def boards(page: Page) -> list[dict]:
    """The boards at the top of a page, in the order they are stacked."""
    root = page.shapes.get(ROOT_ID)
    if root is None:
        return []
    tops = [page.shapes[i] for i in root.get("shapes", []) if i in page.shapes]
    return [s for s in tops if s["type"] == "frame" and not s.get("hidden") and s["width"] > 1 and s["height"] > 1]


# --- drawing ---------------------------------------------------------------------------------------------------------


def n(value: float) -> str:
    return f"{value:.3f}".rstrip("0").rstrip(".")


def colour(c: str | None, opacity: float | None) -> tuple[str, str]:
    return (c or "#000000"), n(1 if opacity is None else opacity)


def radii(s: dict) -> tuple[float, float, float, float]:
    return (s.get("r1") or 0, s.get("r2") or 0, s.get("r3") or 0, s.get("r4") or 0)


def outline(s: dict, inset: float = 0) -> str:
    """The SVG of a rect or frame's outline, moved inward by ``inset`` (outward if negative)."""
    x, y, w, h = s["x"] + inset, s["y"] + inset, s["width"] - 2 * inset, s["height"] - 2 * inset
    if w <= 0 or h <= 0:
        return ""
    r = [max(0.0, min(v - inset, w / 2, h / 2)) for v in radii(s)]
    if len(set(r)) == 1:
        rx = f' rx="{n(r[0])}"' if r[0] else ""
        return f'<rect x="{n(x)}" y="{n(y)}" width="{n(w)}" height="{n(h)}"{rx}'
    tl, tr, br, bl = r
    d = (
        f"M{n(x + tl)} {n(y)} H{n(x + w - tr)} A{n(tr)} {n(tr)} 0 0 1 {n(x + w)} {n(y + tr)} "
        f"V{n(y + h - br)} A{n(br)} {n(br)} 0 0 1 {n(x + w - br)} {n(y + h)} H{n(x + bl)} "
        f"A{n(bl)} {n(bl)} 0 0 1 {n(x)} {n(y + h - bl)} V{n(y + tl)} A{n(tl)} {n(tl)} 0 0 1 {n(x + tl)} {n(y)} Z"
    )
    return f'<path d="{d}"'


def ellipse(s: dict, inset: float = 0) -> str:
    rx, ry = s["width"] / 2 - inset, s["height"] / 2 - inset
    if rx <= 0 or ry <= 0:
        return ""
    return f'<ellipse cx="{n(s["x"] + s["width"] / 2)}" cy="{n(s["y"] + s["height"] / 2)}" rx="{n(rx)}" ry="{n(ry)}"'


def path_data(content) -> str:
    if isinstance(content, str):
        return content
    out = []
    for seg in content or []:
        p = seg.get("params", {})
        cmd = seg["command"]
        if cmd == "move-to":
            out.append(f"M{n(p['x'])} {n(p['y'])}")
        elif cmd == "line-to":
            out.append(f"L{n(p['x'])} {n(p['y'])}")
        elif cmd == "curve-to":
            out.append(f"C{n(p['c1x'])} {n(p['c1y'])} {n(p['c2x'])} {n(p['c2y'])} {n(p['x'])} {n(p['y'])}")
        elif cmd == "close-path":
            out.append("Z")
    return " ".join(out)


def gradient(canvas: Canvas, g: dict) -> str:
    gid = canvas.new_id("g")
    stops = "".join(
        f'<stop offset="{n(st.get("offset", 0))}" stop-color="{st.get("color", "#000")}" '
        f'stop-opacity="{n(st.get("opacity", 1))}"/>'
        for st in g.get("stops", [])
    )
    if g.get("type") == "radial":
        canvas.defs.append(
            f'<radialGradient id="{gid}" cx="{n(g.get("startX", 0.5))}" cy="{n(g.get("startY", 0.5))}" r="0.5">{stops}'
            "</radialGradient>"
        )
    else:
        canvas.defs.append(
            f'<linearGradient id="{gid}" x1="{n(g.get("startX", 0))}" y1="{n(g.get("startY", 0))}" '
            f'x2="{n(g.get("endX", 1))}" y2="{n(g.get("endY", 1))}">{stops}</linearGradient>'
        )
    return f"url(#{gid})"


def paint_fills(canvas: Canvas, s: dict, shape: str) -> None:
    """``shape`` (an open SVG element) once per fill, the last fill of the list at the bottom."""
    if not shape:
        return
    for fill in reversed(s.get("fills") or []):
        if fill.get("hidden"):
            continue
        if "fillColorGradient" in fill:
            canvas.body.append(f'{shape} fill="{gradient(canvas, fill["fillColorGradient"])}"/>')
        elif "fillColor" in fill:
            c, o = colour(fill["fillColor"], fill.get("fillOpacity"))
            canvas.body.append(f'{shape} fill="{c}" fill-opacity="{o}"/>')
        else:
            canvas.skipped["image fill"] += 1


def paint_strokes(canvas: Canvas, s: dict, kind: str) -> None:
    for stroke in reversed(s.get("strokes") or []):
        if stroke.get("hidden"):
            continue
        width = stroke.get("strokeWidth") or 0
        if not width:
            continue
        align = stroke.get("strokeAlignment", "center")
        inset = {"inner": width / 2, "outer": -width / 2}.get(align, 0) if kind != "path" else 0
        if kind == "path":
            shape = f'<path d="{path_data(s.get("content"))}"'
        elif kind == "circle":
            shape = ellipse(s, inset)
        else:
            shape = outline(s, inset)
        if not shape:
            continue
        c, o = colour(stroke.get("strokeColor"), stroke.get("strokeOpacity"))
        extra = ""
        style = stroke.get("strokeStyle", "solid")
        if style == "dashed":
            dash, gap = stroke.get("strokeDash") or width * 3, stroke.get("strokeGap") or width * 3
            extra += f' stroke-dasharray="{n(dash)} {n(gap)}"'
        elif style == "dotted":
            extra += f' stroke-dasharray="0 {n(width * 2)}" stroke-linecap="round"'
        caps = {stroke.get("strokeCapStart"), stroke.get("strokeCapEnd")}
        if "round" in caps:
            extra += ' stroke-linecap="round" stroke-linejoin="round"'
        elif "square" in caps:
            extra += ' stroke-linecap="square"'
        canvas.body.append(f'{shape} fill="none" stroke="{c}" stroke-opacity="{o}" stroke-width="{n(width)}"{extra}/>')


def shadow_filter(canvas: Canvas, shadows: list[dict]) -> str | None:
    drops = [sh for sh in shadows or [] if not sh.get("hidden") and sh.get("style", "drop-shadow") == "drop-shadow"]
    canvas.skipped["inner shadow"] += sum(1 for sh in shadows or [] if sh.get("style") == "inner-shadow")
    if not drops:
        return None
    fid = canvas.new_id("f")
    parts, names = [], []
    for i, sh in enumerate(drops):
        c, o = colour(sh["color"].get("color"), sh["color"].get("opacity"))
        src = "SourceAlpha"
        if sh.get("spread"):
            parts.append(f'<feMorphology in="SourceAlpha" operator="dilate" radius="{n(sh["spread"])}" result="m{i}"/>')
            src = f"m{i}"
        parts.append(
            f'<feGaussianBlur in="{src}" stdDeviation="{n(sh.get("blur", 0) / 2)}" result="b{i}"/>'
            f'<feOffset in="b{i}" dx="{n(sh.get("offsetX", 0))}" dy="{n(sh.get("offsetY", 0))}" result="o{i}"/>'
            f'<feFlood flood-color="{c}" flood-opacity="{o}"/><feComposite in2="o{i}" operator="in" result="s{i}"/>'
        )
        names.append(f"s{i}")
    merge = "".join(f'<feMergeNode in="{k}"/>' for k in names) + '<feMergeNode in="SourceGraphic"/>'
    canvas.defs.append(
        f'<filter id="{fid}" x="-50%" y="-50%" width="200%" height="200%">'
        f"{''.join(parts)}<feMerge>{merge}</feMerge></filter>"
    )
    return fid


def text_style(run: dict) -> str:
    fills = run.get("fills") or [{}]
    c, o = colour(fills[0].get("fillColor"), fills[0].get("fillOpacity"))
    size = run.get("fontSize", "14")
    size = size if str(size).endswith("px") else f"{size}px"
    style = (
        f"font-family:'{run.get('fontFamily', 'Inter')}',sans-serif;font-size:{size};"
        f"font-weight:{run.get('fontWeight', '400')};font-style:{run.get('fontStyle', 'normal')};"
        f"fill:{c};fill-opacity:{o};color:{c};"
    )
    ls = str(run.get("letterSpacing", "normal"))
    if ls not in ("normal", "0", "0px"):
        style += f"letter-spacing:{ls if ls.endswith('px') else ls + 'px'};"
    if run.get("textDecoration") not in (None, "none"):
        style += f"text-decoration:{run['textDecoration']};"
    if run.get("textTransform") not in (None, "none"):
        style += f"text-transform:{run['textTransform']};"
    return style


def draw_text(canvas: Canvas, s: dict) -> None:
    lines = s.get("positionData")
    if lines:
        for run in lines:
            canvas.body.append(
                f'<text x="{n(run["x"])}" y="{n(run["y"])}" dominant-baseline="ideographic" xml:space="preserve" '
                f'style="{html.escape(text_style(run))}">{html.escape(run.get("text", ""))}</text>'
            )
        return
    # No laid out lines (a text corrected by hand and not opened in Penpot since): its paragraphs, laid out in HTML.
    paras = []
    for pset in (s.get("content") or {}).get("children", []):
        for para in pset.get("children", []):
            spans = "".join(
                f'<span style="{html.escape(text_style(leaf))}">{html.escape(leaf.get("text", ""))}</span>'
                for leaf in para.get("children", [])
            )
            lh = para.get("lineHeight", "1.2")
            size = str(para.get("fontSize", "14")).removesuffix("px")  # the line box is the paragraph's, not 16 px
            paras.append(
                f'<div style="text-align:{para.get("textAlign", "left")};line-height:{lh};font-size:{size}px">'
                f"{spans or '&#8203;'}</div>"
            )
    wrap = "nowrap" if s.get("growType") == "auto-width" else "pre-wrap"
    width = max(s["width"], 1) if wrap != "nowrap" else max(s["width"], 1) * 3
    inner = f"{n(s['width'])}px" if wrap != "nowrap" else "auto"
    canvas.body.append(
        f'<foreignObject x="{n(s["x"])}" y="{n(s["y"])}" width="{n(width)}" height="{n(max(s["height"], 1) * 2)}">'
        f'<div xmlns="http://www.w3.org/1999/xhtml" style="white-space:{wrap};width:{inner};margin:0">'
        f"{''.join(paras)}</div></foreignObject>"
    )


def draw(canvas: Canvas, page: Page, s: dict) -> None:
    if s.get("hidden"):
        return
    if s.get("rotation"):
        canvas.skipped["rotation"] += 1
    kind = s["type"]
    opacity = s.get("opacity")
    group = opacity is not None and opacity < 1
    if group:
        canvas.body.append(f'<g opacity="{n(opacity)}">')
    if kind in ("frame", "group", "bool"):
        draw_frame(canvas, page, s)
    elif kind == "rect":
        with_shadow(canvas, s, lambda: (paint_fills(canvas, s, outline(s)), paint_strokes(canvas, s, "rect")))
    elif kind == "circle":
        with_shadow(canvas, s, lambda: (paint_fills(canvas, s, ellipse(s)), paint_strokes(canvas, s, "circle")))
    elif kind == "path":
        d = path_data(s.get("content"))
        with_shadow(canvas, s, lambda: (paint_fills(canvas, s, f'<path d="{d}"'), paint_strokes(canvas, s, "path")))
    elif kind == "text":
        draw_text(canvas, s)
    else:
        canvas.skipped[kind] += 1
    if group:
        canvas.body.append("</g>")


def with_shadow(canvas: Canvas, s: dict, paint) -> None:
    fid = shadow_filter(canvas, s.get("shadow"))
    if fid:
        canvas.body.append(f'<g filter="url(#{fid})">')
    paint()
    if fid:
        canvas.body.append("</g>")


def draw_frame(canvas: Canvas, page: Page, s: dict) -> None:
    if s["type"] == "frame":
        with_shadow(canvas, s, lambda: paint_fills(canvas, s, outline(s)))
    clip = s["type"] == "frame" and not s.get("showContent")
    if clip and outline(s):
        cid = canvas.new_id("c")
        canvas.defs.append(f'<clipPath id="{cid}">{outline(s)}/></clipPath>')
        canvas.body.append(f'<g clip-path="url(#{cid})">')
    for child in s.get("shapes", []):
        if child in page.shapes:
            draw(canvas, page, page.shapes[child])
    if clip and outline(s):
        canvas.body.append("</g>")
    if s["type"] == "frame":
        paint_strokes(canvas, s, "frame")


def board_svg(page: Page, board: dict) -> tuple[str, Counter]:
    canvas = Canvas()
    draw(canvas, page, board)
    x, y, w, h = board["x"], board["y"], board["width"], board["height"]
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{n(x)} {n(y)} {n(w)} {n(h)}" '
        f'width="{n(w)}" height="{n(h)}"><title>{html.escape(board["name"])}</title>'
        f"<defs>{''.join(canvas.defs)}</defs>{''.join(canvas.body)}</svg>"
    )
    return svg, canvas.skipped


# --- writing ---------------------------------------------------------------------------------------------------------


def font_faces(folder: Path) -> str:
    """@font-face rules for the fonts of the file, from a folder of @fontsource packages."""
    rules = []
    for family, package in FAMILIES.items():
        files = folder / package / "files"
        for woff in sorted(files.glob(f"{package}-latin-*.woff2")) if files.is_dir() else []:
            m = re.fullmatch(rf"{re.escape(package)}-latin-(\d+)-(normal|italic)\.woff2", woff.name)
            if m:
                rules.append(
                    f"@font-face{{font-family:'{family}';font-weight:{m[1]};font-style:{m[2]};"
                    f"src:url('{woff.resolve().as_uri()}') format('woff2')}}"
                )
    return "".join(rules)


def slug(name: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "-", name).strip("-").lower() or "board"


def write_pngs(svgs: list[Path], faces: str) -> None:
    from playwright.sync_api import sync_playwright

    with sync_playwright() as play:
        browser = play.chromium.launch()
        try:
            for svg in svgs:
                text = svg.read_text(encoding="utf-8")
                w, h = (float(v) for v in re.search(r'width="([\d.]+)" height="([\d.]+)"', text).groups())
                size = {"width": int(w + 0.999), "height": int(h + 0.999)}
                page = browser.new_page(viewport=size, device_scale_factor=1)
                page.set_content(f"<!doctype html><style>{faces}html,body{{margin:0;background:#fff}}</style>{text}")
                page.evaluate("document.fonts.ready")
                page.wait_for_timeout(200)
                page.screenshot(path=str(svg.with_suffix(".png")), clip={"x": 0, "y": 0, "width": w, "height": h})
                page.close()
        finally:
            browser.close()


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("penpot", type=Path, help="the .penpot file")
    ap.add_argument("out", type=Path, help="the folder to write into (a folder per page)")
    ap.add_argument("--page", action="append", help="only this page (repeatable); default: every page")
    ap.add_argument("--png", action="store_true", help="also write a PNG of each board (needs Playwright's Chromium)")
    ap.add_argument("--fonts", type=Path, default=FONTSOURCE, help="a folder of @fontsource packages")
    args = ap.parse_args(argv)

    pages = read_pages(args.penpot)
    if args.page:
        unknown = set(args.page) - {p.name for p in pages}
        if unknown:
            there = ", ".join(p.name for p in pages)
            print(f"no such page: {', '.join(sorted(unknown))}; there are: {there}", file=sys.stderr)
            return 2
        pages = [p for p in pages if p.name in args.page]
    faces = font_faces(args.fonts)
    written: list[Path] = []
    skipped: Counter = Counter()
    for page in pages:
        folder = args.out / slug(page.name)
        folder.mkdir(parents=True, exist_ok=True)
        for number, board in enumerate(boards(page), start=1):
            svg, missed = board_svg(page, board)
            skipped += missed
            target = folder / f"{number:02d}-{slug(board['name'])}.svg"
            # the SVG on its own uses the fonts installed where it is opened; the PNG uses the @fontsource ones
            target.write_text(svg, encoding="utf-8")
            written.append(target)
    if args.png and written:
        write_pngs(written, faces)
    print(f"{len(written)} boards from {len(pages)} pages into {args.out}" + (" (with PNGs)" if args.png else ""))
    if skipped:
        print("not drawn: " + ", ".join(f"{k} ×{v}" for k, v in sorted(skipped.items())))
    if not faces:
        print(f"no fonts found in {args.fonts}: the browser's own fonts were used", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
