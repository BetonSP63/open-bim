# Releases

## 1.0.0 — выпуск 1.0 (8 декабря 2026)

Первый выпуск 1.0 для macOS ARM64. Пакет без подписи и нотаризации:
`scripts/package-macos.sh` → `dist/Open BIM.app`, `dist/Open-BIM-1.0.0-macos-arm64.zip`
и SHA-256. Охват 1.0 — строки `docs/parity.csv` с `release=1.0`.

По решению владельца от 8 декабря 2026 года публичный API (#115, #116) и
установщики Linux и Windows (#109, #110) перенесены в 1.1; совместная работа,
части 2–4 (#112, #113, #114), — в 1.1 по решению от 6 декабря 2026 года;
собственные форматы коммерческих программ — после 1.0 (#117).

Что вошло с 0.2.2: КЖ по ГОСТ (сборные элементы, общие данные, захватки,
опалубка, армирование), сверка сортамента и сталей, NC/DSTV с независимой
сверкой, опорные IFC-модели и замечания BCF 2.1/3.0, экспорт DWG, совместная
работа через общую папку (меню, локальная копия, ревизии), новая лента, контурные пиктограммы и поиск команд
(#135), проверка переносимой сборки Windows в CI (#134) и полноэкранная рабочая область по F11 (#136).

## 0.2.23 — development

Not a packaged GitHub Release. F11 разворачивает рабочую область на весь экран;
в полноэкранном 3D-виде доступны «Команды», «Свойства» и «Привязки», при выходе
возвращается прежняя компоновка панелей (#136).

## 0.2.22 — development

Not a packaged GitHub Release. Windows CI проверяет SHA-256 переносимого ZIP,
распаковывает его и запускает утилиту выпуска на комплектном примере (#134).
CI можно запустить вручную (`workflow_dispatch`).

## 0.2.21 — development

Не оформленный GitHub Release. Решение владельца от 8 декабря 2026 года:
публичный API (#115, #116) и установщики Linux и Windows (#109, #110)
переносятся в выпуск 1.1. Строки `api` и `windows-linux` в матрице паритета
получают `release=1.1`, статус остаётся `open`. Единственный оставшийся пункт
1.0 — ручная проверка DSTV в просмотрщике станка (`nc-dstv`).

## 0.2.20 — development

Not a packaged GitHub Release. Adds BCF 2.1/3.0 topic interchange, clash and
selection capture, comments, snapshots and camera restoration. Topics stay
in project format 3 and survive IFC link updates by GlobalId; removed
components are reported without deleting the topic. No BCF server sync.

## 0.2.19 — development

Не оформленный GitHub Release. Решение владельца от 6 декабря 2026 года:
совместная работа, части 2–4 (#112, #113, #114) — блокировки и «Кто что занял»,
окно конфликтов и журнал ревизий, нумерация и чертежи в общей модели —
переносятся в выпуск 1.1. Строка `collaboration` в матрице паритета получает
`release=1.1`, статус остаётся `open`. Уже сделанное по #111 (меню общей папки,
локальная копия, ревизии) остаётся в коде и в доказательствах строки. Сервер
с мгновенными уведомлениями по-прежнему относится к 1.1.

## 0.2.18 — development

Not a packaged GitHub Release. NC/DSTV (#105): a reference corpus in
`tests/fixtures/nc/corpus/` is read by two independent DSTV readers, the
`dstv` crate 0.8.0 (test-only dev-dependency) and the Python `dstvparser`
0.1.2 (`tests/nc_flow/verify.py`), and compared with values derived from the
model (`tests/nc_flow/VERIFICATION.md`). Slotted holes and rectangular
pockets in `BO` are now anchored at the first circle / first corner as in
DSTV 7 (p. 10) instead of the middle. Partial cuts in a flange above the web
no longer put a false step into the web contour. `KA` still has no
independent reader that follows DSTV 7, so `nc-dstv` stays open until a
machine viewer check.

## 0.2.17 — development

Not a packaged GitHub Release. Adds linked, read-only IFC reference models
with shared coordinates, GlobalId updates and clash checking. Project format
3 stores reference links; files of format 2 still open. BCF remains in #107.

## 0.2.16 — development

Not a packaged GitHub Release. NC/DSTV (#104): rectangular cuts through
part of a wall (box cuts and rectangular prism cuts normal to the face,
including notches at a flange edge) are written to `BO` as rectangular
holes with a depth (DSTV 7, pp. 10–11) instead of a warning. Other partial
cuts keep the warning and the `**` comment. `docs/help/nc-dstv.md` lists
every record with the DSTV clause it follows.

## 0.2.15 — development

Not a packaged GitHub Release. Adds КЖ formwork drawings with soffit
plans, developed views, panel and prop marks and schedules, and
PDF/DXF/CSV output.

## 0.2.14 — development

Not a packaged GitHub Release. Verifies every steel section and steel grade
table in `data/reference` against its primary source (#103): a row-by-row
test (`crates/model/tests/reference_tables.rs`), size lists per standard
(`data/reference/coverage/`), comparison scripts (`data/reference/tools/`)
and the «Сверка 1.0» record in `data/reference/sources.md`. Adds the
missing ГОСТ 26020 and СТО АСЧМ 20-93 beams, the 159×8 pipe and 28 СП 16
steel rows, and corrects 225 values to the printed standards.

## 0.2.13 — development

Not a packaged GitHub Release. Records the owner decision of 2026-11-19
(#117): native formats of commercial programs (Tekla, Revit and others)
are `post-1.0`. The 1.0 exchange path is IFC 4.3 (plus IFC2X3/IFC4 import),
DXF/DWG, DSTV, BVBS, CSV and PDF (`docs/native-formats.md`).

## 0.2.12 — development

Not a packaged GitHub Release. Adds the КЖ general data sheet and set
schedules, monolithic pour joints and zone marks, and КЖ PDF packages
with sheet numbering and info.xml.

## 0.2.11 — development

Not a packaged GitHub Release. Adds shared-folder collaboration to the
desktop app, including offline local copies and revision updates.

## 0.2.10 — development

Not a packaged GitHub Release. Adds DWG AutoCAD 2004 (AC1018) export from
the drawing editor, document manager and batch API.

## 0.2.9 — development

Not a packaged GitHub Release. Adds DSTV bend axes (KA block), blind round
holes with depth (BO) and flat-stock coordinates for through-holes on bent
plate legs.

## 0.2.8 — development

Not a packaged GitHub Release. Adds precast cast-unit marks, КЖ precast
arrangement sheets with form 7 and PDF/DXF export, and a release CSV.

## 0.2.7 — development

Not yet a packaged GitHub Release. Adds wall meshes on both faces, U-bars
at free edges and openings, and КЖ sheets of a beam, a column and a wall
on the same drawing engine as the slab sheet (`docs/rebar.md`) on top of
0.2.6. Packaging reads `workspace.package.version`, so a local archive is
named `dist/Open-BIM-0.2.7-macos-arm64.zip` or
`dist/Open-BIM-0.2.7-windows-x86_64.zip`. 1.0 remains the next major
milestone (pours, installers, and the remaining rows of `docs/parity.csv`).

## 0.2.6 — development

Not a packaged GitHub Release. Added beam and column cages, stirrups
tied to the longitudinal bars they enclose, and starter bars whose leg
length is the lap `l_l` (`docs/rebar.md`) on top of 0.2.5.

## 0.2.5 — development

Not a packaged GitHub Release. Added IFC4.3 reinforcement
(`IfcReinforcingBar` / `IfcReinforcingBarType`, swept-disk centrelines)
and a BVBS 3.1 BF2D file of the bar positions (`docs/rebar.md`,
`docs/ifc-support.md`) on top of 0.2.4.

## 0.2.4 — development

Not a packaged GitHub Release. Added a slab reinforcement sheet (КЖ):
bottom and top plans, a section, the detail schedule with shape sketches
and the steel-consumption schedule on the same GOST R 21.101 sheet
(`docs/rebar.md`, `docs/drawings.md`) on top of 0.2.3.

## 0.2.3 — development

Not a packaged GitHub Release. Added reinforcement positions, the bar
detail schedule with shape sketches and the steel-consumption schedule
on top of 0.2.2.

## 0.2.2 — macOS ARM64

Usability update for the existing modelling workflow:

- A wrapping active-command prompt and a visible cancel button below the ribbon.
- Numeric point preview in world coordinates, distance from the previous point,
  mouse confirmation and inline syntax errors; preview and submission share one resolver.
- Visible workplane origin/orientation and current snap feedback while picking.
- Updated navigation and numeric-input documentation.

Project format and launcher behaviour remain compatible with 0.2.1. The scope
is macOS ARM64; this does not complete the 1.0 roadmap. The package is unsigned
and not notarized. Validation and exact source revision accompany the release.

## 0.2.1 — macOS ARM64

Reliability release for the existing modelling workflow: guards for unsaved
changes, bounded property pane, popup Escape priority, precise workplanes,
stable plan rotation, exclusive ownership of picks after command changes,
and numeric coordinates for measurement, editing and paste.

The macOS launcher opens the existing `~/Open BIM проект.obim`; on first
launch it creates a complete independent copy of the example without replacing
a concurrently created file. Explicit arguments are preserved. Packaging refuses
to overwrite an existing bundle/archive and records source revision, tracked
source changes, build time and SHA-256. The app is unsigned and not notarized.

This release targets macOS ARM64. It does not close the 1.0 roadmap or claim
complete reinforced-concrete documentation or other platform releases.

## Local modelling preview — 2026-11-14

Build a separate macOS ARM64 test archive with
`scripts/package-preview-macos.sh [output-dir]`. Commit tracked changes first.
The package contains `Open BIM Preview.app` with bundle identifier
`org.openbim.preview`, the exact source revision in Info.plist and BUILD.txt,
and an adjacent SHA-256 checksum. It is unsigned and not notarized.
The script does not install the app. On default launch it copies the steel
example into a new system temporary directory and opens that copy; copy the
project to a permanent folder before keeping work. Explicit command-line
arguments are passed through unchanged. Test with copies of real projects.

Changes since installed 0.2.0: unsaved-change guards for close and project
replacement, bounded property pane, popup Escape priority, precise workplane
elevations and stable camera rotation from plan views. This is a local test
package, not a published release.

## 0.2.0 — development baseline and preview

The version of the tree on `main`. Not yet a packaged GitHub Release.
It reflects the functionality already on `main` after 0.1.0 (families,
IFC4.3, concrete and rebar foundations, ГОСТ welds, the object API and
plugins, Linux and Windows CI, and the rest of the 1.0 list below).
Packaging reads `workspace.package.version`, so a local archive is named
`dist/Open-BIM-0.2.0-macos-arm64.zip` or
`dist/Open-BIM-0.2.0-windows-x86_64.zip`. 1.0 remains the next major
milestone (КЖ drawings and the remaining rows of `docs/parity.csv`).

## 1.0 — in progress (plan of 2026-10-30)

Target: steel (КМ/КМД) and reinforced concrete (КЖ) design with ГОСТ documentation,
on macOS, Linux and Windows. Rows with `release=1.0` in `docs/parity.csv` are the
scope; the phase order is in `docs/backlog.md`.

Already on `main` since 0.1.0 (PRs #1–#72, not yet packaged as a release):
part position, ГОСТ section tables and steel grades, property files, full snapping,
copy special and selection filters, component catalogue with 8 connections and
auto-connections, custom components, bolts by circle/list and polyline welds,
ГОСТ welds with ГОСТ 2.312 signs, numbering series and control numbers, document
manager, drawing wizard and organizer, NC/DSTV `.nc1` export (subset), IFC import
from other programs, object API, batch mode and plugins, full reference-style
ribbon and panes, analysis model (no solver), concrete/rebar/formwork basics,
user and welded sections, parametric families.

Decisions (2026-10-30): collaboration in 1.0 was planned as a shared folder
with locks (a server in 1.1); DXF is the primary CAD exchange and DWG goes
through the unmodified open-source `acadrust` crate (MPL-2.0); macOS signing
and notarization are postponed. Owner decision (2026-12-06): locks, the
conflict window, the revision journal and numbering/drawings in a shared model
(#112, #113, #114) move to 1.1; the shared-folder menu, local copy and
revisions (#111) stay in 1.0.

Started on the КЖ critical path (not a 1.0 close-out): bar shape types and
automatic slab meshes, U-bars and frogs (`docs/rebar.md`). Still open for 1.0:
a manual DSTV machine-viewer check for `nc-dstv`. Owner decision (2026-12-08):
the public API (#115, #116) and the Linux/Windows installers (#109, #110) move
to 1.1. Collaboration parts 2–4 (#112, #113, #114) are in 1.1.

## 0.1.0 — first steel release (local, macOS ARM64)

Package: `scripts/package-macos.sh` → `dist/Open BIM.app` and
`dist/Open-BIM-0.1.0-macos-arm64.zip`. **Not code-signed and not notarized**
(no Developer ID certificate): on first launch use right-click → «Открыть».
Contents: `open-bim-desktop` (GUI), `open-bim-release` (CLI release set),
`open-bim-synthetic` (benchmark corpus), examples (steel release model, drawing
control model), README, LICENSE. Works offline: no network code; the final run
opened no sockets (`tests/final/run/network-sockets.txt` empty).

Included (verified, see `docs/parity.csv`): steel modelling (members, plates,
grids), cuts/holes, bolts/welds, three parametric connections, numbering, clash
check, drawings (GA/part/assembly, HLR, sections, associative dimensions,
status), drawing editor, PDF/SVG/DXF export, steel lists and CSV, IFC4 subset
exchange, keyboard/command palette UI, background jobs, 100k-object viewport.

Not included: concrete (phase 15) and rebar (phase 16) — deferred by the user's
decision of 2026-10-18; IFC4.3, DWG, NC/DSTV, proprietary native formats,
collaboration, API, Windows/Linux, full section catalogues, capacity design.
This release is **not** a full equivalent of commercial steel detailing software.

Final regression on the packaged app: `tests/final/VERIFICATION.md`.
