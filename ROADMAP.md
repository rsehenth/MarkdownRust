# Roadmap

Reference: Markdown Core 1.3.0. Estimates, gates and parity criteria are in [docs/PLAN.md](docs/PLAN.md).

| Stage | Delivers | State |
| ----- | -------- | ----- |
| 0. Proof | Open, edit and save in a native window | Approved 2026-12-26 |
| **1. Native architecture** | Screen readers, printing and PDF, editor compared with Muya | **Done, waiting for the owner**: [results](docs/STAGE-01.md) |
| 2. Safe documents | Encodings, tabs, session, recovery, external changes, import of 1.x data | Waiting for approval |
| 3. Editor parity | Editing, HTML subset, images, diagrams, highlighting, input methods | Waiting |
| 4. Complete interface | Settings, native themes, layouts, shortcuts, languages, search, folders, Log Analysis | Waiting |
| 5. Output | Print, PDF, HTML, Pandoc, spelling | Waiting |
| 6. Windows package | Installer, portable, associations, own updater | Waiting |
| 7. Preview | Use beside 1.3.0 and corrections | Waiting |

## Not finished, although something is shown

| Feature | Today | Missing | Stage |
| ------- | ----- | ------- | ----- |
| Vega, Vega-Lite, flowchart.js, js-sequence, PlantUML | Source; the PDF adds a notice | Drawing | 3 |
| Raw HTML | Source | A safe subset | 3 |
| Emphasis inside table cells | Markers are visible | Formatting | 3 |
| Links and task state for screen readers | Read as text | Real elements | 3 |
| Large documents with a screen reader | Slow: 51 ms a key at 919 KB | Report only what is near the screen | 3 |
| Table navigation for screen readers | Cells are read in order | UI Automation table patterns | 3 |
| User CSS themes | Not supported | Evaluate an import tool | 4 |
| PDF and print options | A4 or the paper of the printer, one style | Margins, headers, footers, themes, table of contents | 5 |
| Changed files | Never overwritten | Watching, comparing, reloading | 2 |
