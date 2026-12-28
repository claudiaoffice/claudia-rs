---
id: D3257
title: "A file claudia has forgotten is sent again when Import is pressed, not before"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: slice F (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3257 · A file claudia has forgotten is sent again when Import is pressed, not before

claudia holds what it read of a picked file for 30 minutes, and four files at a time (D3254). After that the window still has the
file and sends it again by itself.

**What a person sees.** Ana picks `Report.docx`, goes to lunch, comes back and presses Import. The document opens, and she never
learns that claudia had forgotten the file. If the file was changed over lunch and other things won't come along now, the dialog
shows the new report, says that the file has changed, and makes nothing until she presses Import once more.

**When.** Only as she presses Import, whatever ended the answer: the time, a newer file, or claudia started again. The window
doesn't read why it ended, since it does the same each time.

**Notes.** *Rejected:* sending the file again as soon as claudia forgets it. Five windows with a picked file would then take the four
places from each other without end, and a dialog left open would hold its file for good, which the 30 minutes are there to
prevent. *Rejected:* asking the person. There is nothing for them to decide, unless the report has changed.

The report is compared by its losses and the app, which is what the person agreed to.

Agreed by the owner on 2026-12-27.
