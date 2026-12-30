---
id: D3324
title: "A window of a desktop client belongs to one app"
status: current
applies-to: all
date: 2026-12-30
round: "E18.12 The Linux desktop client (Taiga #997)"
supersedes: []
superseded-by: []
---

# D3324 · A window of a desktop client belongs to one app

1. A window belongs to composes, computes or creates for as long as it is open, and has that app's icon and colour.
2. It shows the app's front page or one document. Its front page lists the documents of its app only.
3. A document of another app opens in a window of that app; the window it was opened from stays as it was.
4. Starting an app again opens another window.

**Notes.**

*Why.* The desktop shows three programs, each with its icon, though one claudia runs behind them (D3321). A window that changed its app would jump from one icon to another.

*Rejected.* One front page for all three kinds in the desktop client, as the browser has: it would belong to no icon.

*Follows.* The browser goes on listing all three kinds. The app comes from the document's cover (D3301). On Wayland each window tells GNOME its app; on X11 all three share one
icon.

The design is in `doc/notes/e18-12-architecture.md`. Agreed by the owner on 2026-12-30.
