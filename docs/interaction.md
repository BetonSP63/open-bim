# Interaction

Reference: the 2026 user guides of a commercial steel detailing package (GEF, MOD and the shortcuts
flyer) and the annotated screenshot of its main window. Open BIM follows the
standard detailing workflow. It does not copy third-party artwork and does not claim parity. Differences
are listed in `docs/reference-docs-comparison.md`.

## Reinforcement of beams, columns and walls

The «Армирование» window (button «Ещё») keeps cage types, wall types and
starters next to the slab layout. A cage type sets longitudinal bars and
stirrups; the cover stays on the concrete host (`rebar_cover`). «Каркас в
выбранных балках и колоннах» lays the type into the selection and rebuilds
it when the section, the length or the cover changes. A stirrup stores the
longitudinal bars it encloses. If those bars move so the stirrup would
become an invalid shape, the previous stirrup is kept and «Проверка
армирования» reports it. «Поставить выпуски» spaces straight or L bars
along a host face, a slab edge or up from a column; each leg is the lap
length. A wall type sets vertical and horizontal bars on both faces;
«Разложить в выбранных стенах» uses the same area layout as a slab, including
U-bars at free edges and openings. «Чертёж КЖ» builds the sheet of the
selected slab, beam, column or wall.

«Общие данные» includes the КЖ set. The Drawing List shows reinforcement
sheets, precast arrangement and concrete general arrangement together as
КЖ; its PDF package follows that set's sheet order (see `docs/rebar.md`).

| Command | Ribbon tabs | Result |
| --- | --- | --- |
| Чертёж опалубки | ОПАЛУБКА, Чертежи | КЖ soffit plans and face elevations, panel and prop schedules. Also available in command search; see [formwork](concrete.md). |

## Saving and closing

The workspace ribbon keeps «Файл» visible while tabs scroll. Tabs use
icon-and-text buttons, expanded command groups have captions, and the active
tool uses the same highlight as the selected side pane. In «Поиск команд»,
use Up and Down to choose a result, Enter to run it and Escape to return to
the model without cancelling a tool already in progress.

F11 expands the workspace to full screen. In the 3D model it hides the
ribbon and side and bottom controls, while keeping the active command prompt
visible. «Команды» opens the command palette. «Свойства» and «Привязки»
open their panes for the current task. Starting a modeling tool also opens
its properties. F11 or «Вернуть панели» restores the previous panel layout.

Windows-specific controls and first-launch behaviour are documented in
`docs/windows-interface.md`: native file dialogs, Ctrl shortcuts without CAD
conflicts, bounded DPI layout and a user-owned default project in the Windows
Documents known folder. The default project is published without replacing an
existing file, including two simultaneous first launches. Regression tests:
`windows_interface`, `startup`, `scripts/test-windows-package.ps1`.

Manual macOS regression (a disposable project): Command+O must open a file
dialog, Command+S save, Command+Shift+S offer another destination, Command+Z /
Command+Shift+Z undo/redo. Control+C remains copy-by-picks; Command+C/V use the
model clipboard. Cancel a file dialog and verify that the current model/path
remain unchanged. The macOS launcher still uses its existing home-directory
project; the Windows Documents default is platform-specific.

A native window close request prompts before discarding unsaved model changes:
«Сохранить и выйти», «Не сохранять», «Отмена». Escape and clicking outside the
dialog cancel the exit. A failed save keeps the dialog, model and undo history
available; the error is shown in the dialog. A recovered autosave is unsaved
until explicitly saved. Undo back to the saved state needs no prompt; redo of
an edit does. The guard applies even when timer autosave is switched off.
An explicit «Не сохранять» does not remove an existing recovery snapshot.

Evidence: `crates/desktop/tests/unsaved_close.rs`.

Manual macOS check (use a disposable project): edit a part, close the window,
then cancel; the part and undo history must remain. Repeat and save: reopening
must show the edit. Repeat with «Не сохранять»: the project file must stay as
last saved. Point the project path inside a regular file (not a directory),
choose save on exit and verify that the error stays visible and the app stays
open. Escape returns to editing. Closing an unchanged project exits directly.

«Новый проект», «Контрольный каркас» and opening another file also ask before
replacing unsaved work. «Сохранить и продолжить» saves the outgoing document to
its accepted path, even if the file field contains the destination being opened.
Cancel preserves the document and undo history. A failed save blocks replacement;
a failed or cancelled load preserves the current document and save destination.
The destination of an opened file (including an autosave recovery) is accepted
only after successful loading. Timer autosave uses the accepted path too.

New projects and generated examples receive a free filename next to the current
project, avoiding existing files and recovery snapshots. They are unsaved until
explicitly saved, and their initial state can be autosaved even without edits.
Evidence: `crates/desktop/tests/project_change.rs`.

Manual replacement check: modify a disposable project A, enter the path of B,
then open. Cancel must keep A and its save path. Repeat, save and continue: A
must contain its edits, while B must be unchanged on disk. Opening a corrupt
file or cancelling a delayed open must retain A's model and save destination.
New/example must use a separate path; closing the generated project must ask
to save it. Automated capture/benchmark/script exit commands remain unchanged.

## Mouse and keyboard

### Visible command guidance (2026-11-15)

An active modelling command shows a wrapping step prompt below the ribbon,
using the same `Workbench::prompt()` as the status bar. Point commands also
explain mouse/numeric input and show a refused-pick error without hiding the
next step. The visible cancel button takes its caption/shortcut from the
command registry and dispatches `CancelTool`; it retains the keyboard's layered
numeric-input cancellation. No separate command state is stored by this panel.
Evidence: `crates/desktop/tests/command_guidance.rs` exercises a real button
click and checks that model and nonempty selection survive, and verifies
measurement-to-workplane prompt transitions. This is automated headless UI
coverage; the native-window check is recorded under Numeric preview below.

### Numeric preview (2026-11-15)

The coordinate window shows a world-coordinate preview and, after a previous
pick, the distance from that point. `Workbench::numeric_point` resolves grid
nodes and numeric modes for both preview and submission, without accepting a
pick during preview. Invalid input disables the visible confirmation button;
the text and earlier picks remain available for correction. Enter remains
supported. Detailed syntax is in an expandable section; units and Escape's
effect are visible without opening it.

Automated evidence: `numeric_preview` checks all coordinate modes on a rotated
plane, cursor distance, grid-node priority, error correction and an actual
confirmation-button click. Existing numeric, keyboard and modelling tests
remain applicable.

Native macOS ARM64 check, 2026-11-15: the development binary in an isolated
`Open BIM UX Check.app` opened a copy of the 16-part steel fixture. The active
beam step and cancel button were visible under the ribbon. The first numeric
input `1` displayed a missing-previous-point error and disabled confirmation.
Replacing it with `!9000,0,0` showed the world point; clicking confirmation
advanced to the beam endpoint. `R 6000,0,0` showed world X=15000, Y=0, Z=0
and distance 6000.000 mm. Enter created a beam; Escape and Select All showed
17 parts. Closing without saving left the fixture copy byte-for-byte unchanged.
This completes the initial native-window check for command guidance too;
small-window and multi-display visual checks remain separate follow-up work.

While picking, command guidance also shows the workplane origin in millimetres,
horizontal/tilted orientation (tilted normal is approximate display only), and
the current snap kind or «не найдена». Command changes clear stale snap feedback.
`command_guidance::point_context_tracks_plane_and_clears_snap_when_command_changes`
checks that this display is read-only and follows the actual workplane.

| Reference workflow | Open BIM | Evidence |
|---|---|---|
| Wheel zooms about the pointer; Page Up/Down zoom; Home zooms to the original view | wheel zooms about the cursor (`Camera::zoom_at`); PgUp/PgDn; Home fits the model and the grid (F is now measure) | wheel_zoom_keeps_the_point_under_the_cursor; `tests/ui/navigation/05-pageup-zoom.png`, `07-home-fit.png` |
| Middle drag pans | same | `tests/ui/navigation/06-middle-drag-pan.png` |
| Ctrl + middle drag rotates | Ctrl/⌘ + middle drag rotates (same orbit as Ctrl+arrows) | `tests/ui/navigation/03-ctrl-arrow-rotate-15.png` |
| Arrows move the view; Ctrl+arrows rotate 15°, Shift+arrows rotate 5° | same | `tests/ui/navigation/02…04-*.png` |
| Right button opens the context menu (Interrupt…) | context menu: Прервать, Завершить/повторить, Свойства, Переместить, Копировать, Удалить, Скрыть, Показать только выбранные, Показать все, Вписать выбранные, Чертёж детали | `tests/ui/navigation/08-context-menu.png`, context_menu_commands_all_act |
| Middle click / Enter finishes a polygon or a part selection | same | escape_leaves_model_unchanged_enter_finishes_polygon_and_repeats |
| Esc interrupts the command | Esc drops the picks; the model is unchanged | escape_leaves_model_unchanged_enter_finishes_polygon_and_repeats |
| Escape in an open popup closes the popup first | The material list closes without cancelling the group selection. A subsequent Escape, with no popup open, cancels selection as usual | `crates/desktop/tests/modeling_roundtrip.rs`: escape_closes_material_popup_before_cancelling_group_selection |
| Enter in idle repeats the last command | same | escape_leaves_model_unchanged_enter_finishes_polygon_and_repeats |
| A command runs until Esc or another command | beam, column, plate and weld commands re-arm after each object | beam_by_two_snapped_grid_picks_is_exact_and_each_beam_is_one_undo_step |
| Status bar prompt | a Russian prompt for each pick step. After a ribbon click the bar adds «Быстрее: …» when the command has a shortcut; the button tooltip and ⌘P already show the same key | every_tool_has_russian_prompts_per_step |
| Shift + click on a ribbon tool opens its properties | same (part properties; bolt/weld → «Болты, отверстия и швы») | `crates/desktop/src/ui/ribbon.rs`; every_ribbon_button_runs_its_registry_command_by_mouse |
| Numeric location input; the default mode is **relative** | typing a digit, `@ $ ! -` opens «Ввод координат». `x,y,z` is relative to the last pick, or from the work plane origin when there is none. `@` = relative, `$` = absolute in the work plane, `!` = global, `d<a<b` = polar, a single value `d` = distance along the pointer direction | numeric_location_forms_and_errors |
| Work plane | picks lie on the work plane (default XY, elevation field, plane by 3 points) | tilted_work_plane_projects_rays_exactly |

## Creating objects (MOD 2.1–2.2)

The combined modeling regression in `crates/desktop/tests/modeling_roundtrip.rs`
creates a level-bound column and beam using screen-space grid/reference snaps,
edits both in one transaction and copies the group to the next grid line.
It verifies undo/redo against complete project snapshots, saves to a Unicode
path, checks the previous-file backup and reopens through the guarded file
lifecycle. IDs, properties, level bindings and geometry must all survive;
the loaded model must be renderable and have a fresh undo history. Geometric
coordinate assertions use a 1e-6 mm tolerance for projection roundoff; file
round trips and undo/redo compare complete projects exactly.

Manual workflow: create a column and beam, select both, open the material
list and press Escape. The list must close with both parts still selected;
Ctrl+C must then start copying without requiring reselection. Copy to the next
grid line, undo, redo, save, create a new project and reopen the saved file.
The four parts and their edited properties must remain intact.

Native macOS ARM64 check, 2026-11-14, code commit `aeb8f40`: in a disposable
copy of the steel fixture, Escape closed the material list with all 16 parts
still selected. Ctrl+C immediately started point-based copying; Escape cancelled
that command while keeping the group, and the next Escape cleared selection.
The fixture file remained byte-for-byte unchanged.

| Reference workflow | Open BIM | Evidence |
|---|---|---|
| A new model comes with a rectangular grid | grid 1–5 × А–Г at 6000 mm, levels 0.000 and +3.600 | new_model_has_the_default_grid |
| Grid: X/Y relative («0 4*6000»), Z absolute, labels, line extension | ribbon «Сетка» dialog, one transaction; labels continue (А→Б, 1→2, letters per ГОСТ 21.101) | grid_coordinate_strings_relative_and_absolute, grid_labels_continue_and_map_to_lines |
| Column: one pick, Top/Bottom as global Z | «Низ»/«Верх» in the properties | column_uses_bottom_and_top_and_plate_contour_equals_picks |
| Beam: two picks; contour plate: polygon + middle click | same, one undo step per object; the first pick is the yellow start handle | column_uses_bottom_and_top_and_plate_contour_equals_picks |
| Bolt «by parts and points»: main part, secondary parts, middle click, origin, X direction | same; the bolt axis is the work plane normal, holes go through all selected parts | bolt_by_parts_and_points_drills_both_plates_as_allowed_holes |
| Weld between parts: the part to weld to, then the part to be welded | same; the weld path is the nearest edge of the secondary part | weld_between_main_and_secondary_part |
| Snap priority: highest class wins, then the nearest point | reference points and grid intersections share the highest class | nearer_grid_intersection_beats_a_reference_point_a_few_pixels_away |
| Part position: On plane, Rotation, At depth with offsets, end offsets Dx; handles on the reference line; changing the profile keeps the line | «Положение» in the create dialog and the property pane: «В плоскости» (Посередине/Слева/Справа), «Поворот» (Спереди/Сверху/Сзади/Снизу + угол), «По глубине» (Посередине/Спереди/Сзади), offsets in mm, Dx at both ends. «Слева» and «Спереди» are +x and +y of the member's local axes (for a beam: left looking from start to end, and up). The default keeps the old placement (centred) | crates/model/src/position.rs tests; crates/desktop/tests/part_position.rs |
| Property files: «Сохранить как» / «Загрузить» in the beam, column, plate and bolt dialogs; «standard» loaded when the command starts; load into the property pane and «Modify» | «Файл свойств» row at the top of the create dialog, the bolt dialog and the property pane of beams/columns. Files are JSON in `attributes/` next to the project file (`<имя>.beam.json`, `.column.json`, `.plate.json`, `.bolt.json`). Profiles, materials and levels are stored by name; a name missing in the project keeps the current value and is reported | crates/desktop/tests/property_files.rs |
| Column bottom and top from a level with an offset | «Низ»/«Верх»: level (or «Абс. отметка») plus offset in mm, in the create dialog and in the property pane after creation. `ReplaceLevel` moves bound ends and their nodes in that same undo step. Dragging a handle keeps the binding and writes a new offset. Grid dialog keeps level IDs from the bottom up | crates/commands/tests/level_ends.rs; crates/desktop/tests/property_files.rs |

## Selection and editing (MOD 1.6–1.8)

| Reference workflow | Open BIM | Evidence |
|---|---|---|
| Click selects; Shift adds; Ctrl toggles; Alt+click selects the assembly; Esc clears | same (⌘ also adds) | window_selects_inside_crossing_selects_touching_and_switches_filter |
| Area: left→right = objects fully inside, right→left = touching (dashed box) | same | window_selects_inside_crossing_selects_touching_and_switches_filter, `tests/ui/selection-editing/02-window-select.png` |
| Selection switches: parts, assemblies, bolt groups, welds, grid lines | toolbar toggles; Ctrl+A selects all allowed | window_selects_inside_crossing_selects_touching_and_switches_filter, `tests/ui/selection-editing/02-window-select.png` |
| Direct modification (D): blue handles; drag a handle with snapping | member ends and plate vertices; one undo step | dragging_a_beam_end_handle_to_a_snapped_node_moves_only_that_end, plate_vertex_handle_moves_the_vertex |
| Move Ctrl+M / Copy Ctrl+C by origin + destination; copy repeats | same; mirror by 2 points, rotate by centre + 2 directions | move_copy_mirror_and_rotate_by_picks |
| Copy special / move special: linear (N copies), rotate (N copies, dZ per copy), mirror, to another plane | dialog with picks for the vector, centre, mirror line and planes; N copies are one undo step; holes, cuts, bolts and welds come along (context menu, ⌘P) | linear_copy_makes_n_copies_in_one_undo_step, rotate_copy_turns_and_rises_each_copy, copy_to_another_plane_keeps_the_position_relative_to_the_planes |
| Select previous (Alt+P) | same; the contour plate moved to ⇧⌥P | alt_p_returns_to_the_previous_selection |
| Rollover highlight (H) | orange outline of the part under the cursor | drag_and_drop_moves_or_copies_the_selection |
| Selection filter (Ctrl+G) | name, profile, material, class; several values, `*` and `?` | selection_filter_limits_clicks_area_and_select_all |
| Drag and drop of the selection; Ctrl copies | snapped grab and drop points; Ctrl or ⌥ copies; toolbar switch | drag_and_drop_moves_or_copies_the_selection |
| Delete asks before removing dependants | confirmation dialog when holes/bolts/welds/nodes depend | delete_with_dependants_asks_first |
| Right-click menu | Прервать, Завершить, Свойства, Переместить, Копировать, Удалить, Скрыть, Показать только выбранные, Показать все, Вписать выбранные (⇧Пробел), Чертёж детали | context_menu_commands_all_act |
| Tab / Shift+Tab cycle snap points; Ctrl+pick sets a temporary reference point (black cross); snap tooltip; turquoise line of the snapped object | same | tab_cycles_snap_candidates_and_ctrl_pick_sets_a_reference |

## Properties and views (GEF 5, MOD 1.1)

The model property pane is bounded to 40% of the available width (at most
480 logical points), leaving space for the 3D view. Mixed profile values are
shown in the existing profile button; they do not add a third grid column.
Long profile/material names are truncated inside their controls. The profile
and material tooltips include their complete names. Vertical scrolling reaches
the remaining properties and «Изменить». Regression coverage:
`crates/desktop/tests/property_layout.rs` (repeated frames, selection changes,
1024/1280/1920-wide windows, long names and scrolling).

Manual macOS check: open `tests/fixtures/steel_release/source.obim`, select all
parts with Ctrl+A and leave the selection active. The property pane must stop
growing, with captions and fields visible and space left for the model. Select
one part, clear selection, resize the window and repeat. Scroll down to
«Изменить»; editing shared properties must still be one undoable transaction.

| Reference workflow | Open BIM | Evidence |
|---|---|---|
| Property pane: common properties of the selection, «Varies», «Modify» applies the edited fields | «— разные —»; «Изменить» = one transaction for all selected; «Получить» rereads. One selected part shows up to two temporary dimensions to the nearest grid axes (also while placing); clicking the number and Enter moves the part with `Transform`. Dimensions are not stored. A type in the header, «Выбрать все этого типа» and «Создать подобный» | mixed_profiles_show_varies_and_modify_is_one_undoable_transaction |
| Nothing selected: object type list starts a create command | «Тип объекта» list (beam, column, plate, bolt, weld, axis, grid) | `tests/ui/modeling-workflow/12-reopened.png` |
| Double click opens properties; contextual toolbar next to the pointer (Ctrl+K) | same; the contextual toolbar changes profile and material immediately | `tests/ui/property-views/01-…` |
| Class colours | classes 1–14 with an approximate industry-standard palette | `tests/ui/property-views/01-…` |
| Create views along grid lines: a plan per level, elevations per grid line, view depth | same (plan ±1000 mm, elevation ±500 mm); work plane kept per view; Ctrl+I views pane, Ctrl+P 3D/plane | grid_views_have_plan_per_level_and_elevation_per_grid_line, switching_views_keeps_the_work_plane_per_view |
| Model search toolbar | name / profile / material / #ID | search_selects_exactly_the_beams_with_the_profile |
| Linked reference IFC models | «Управление → Обмен → Опорные модели» or command search; shared coordinates, read-only properties, visibility by IFC class, snaps and updates by GlobalId. [Help](help/reference-models.md) | `crates/desktop/tests/reference_models.rs`; `crates/ifc/tests/reference.rs` |
| BCF coordination | Управление → Обмен → Замечания (BCF); Создать замечание in a reference clash row | Imports and exports BCF 2.1/3.0 and restores the saved viewpoint by IFC GlobalId; see [help](help/bcf.md). |
| Measure (F); Home zooms to the original view | F = measure with ΔX/ΔY/ΔZ; Home = fit | measure_two_points_reports_distance_and_components |
| Navigation axes clickable | click X/Y/Z on the gizmo → right / front / top view | gizmo_matches_the_camera_matrix_in_named_views (axis tips) |
| Main snap switches «Reference» and «Geometry»; grid at every level | both switches; grid nodes snap at every level | geometry_switch_and_grid_nodes_at_every_level |
| Snap switches «Centres», «Parallel», «Line extensions», «Lines» | «Центр» (bolt centres, hole centres and slot-end arcs, curved-member arc centres, construction circles; on by default); «Параллельно» and «Продолжение линии» use the line the pointer last passed over (the last four are kept), grid and construction lines extend without that; the extension meets other lines at exact intersections; «Линия» = any point on a grid, axis or construction line. Dashed guide line for extension and parallel. A point the cursor rests on becomes hot (at most three); axis lines through those points are snap candidates of the existing extension class. The rubber band is coloured by the work-plane axis it follows | centres_of_bolts_and_circles, line_extension_after_passing_over_the_beam_axis, parallel_to_the_line_passed_over, lines_snap_anywhere_on_grid_lines |
| Right-click snap override for the next pick | context menu «Переопределение привязки» while picking; the status bar shows «Только: …» until the pick; «Любая точка» = free | right_click_override_takes_only_one_kind |
| Shift locks the direction; X, Y, Z lock coordinates | hold Shift: points move along the direction from the previous pick (dashed guide); X/Y/Z lock that work plane coordinate at the point under the pointer, the same key releases; Russian layout works (Ч, Н, Я); locks end with the command; shown in the status bar | shift_and_coordinate_locks |
| Numeric input R / A / G | «R x,y,z» relative, «A x,y,z» absolute in the work plane, «G x,y,z» global; also К/Ф/П on the Russian layout; grid nodes («К/2», «Ф2») still win | numeric_modes_r_a_g_on_both_layouts |

The native run `tests/ui/create-by-picks/` uses only mouse clicks on snapped grid
nodes and column tops, plus Enter, Esc and ⌘S. It builds:
- 4 columns at the nodes В4, В5, Г4, Г5;
- 4 beams on the column tops;
- a plate on А1–А3–В3–В1;
- a bolt group at Б2 pointing towards Б3.

`check_model.py` checks the saved `.obim` against the grid values independently
(`check.txt`). Separate coordinates with commas; use a dot for decimals.

## Reference mechanics not implemented (open)

These come from the 2026 reference manuals and are not in Open BIM yet. None of them
is claimed. See `docs/reference-docs-comparison.md` for each row's status.

- **Snapping:**
  - snap depth Plane/Auto/3D and the plane type list.
- **Navigation:** view rotation point (V), rotate continuously (Shift+T), fly (Shift+F), Ctrl+R mouse rotate, F8.
- **Rendering:** wireframe/shaded/grayscale/rendered modes (Ctrl+1…4, Shift+1…4), «show only selected» rendering modes.
- **Columns:** binding the plan position to grid axes (the ends already follow levels).
- **Grids:** radial grids, picking the grid origin, editing a single grid line, grid lines drawn at every level as objects. Today they are drawn and snapped but stored once.
- **Bolts:** «by face» and «by parts and face»; slotted, oversized, tapped and blind holes; Auto bolt (circle and list shapes are done).
- **Welds:** weld preparation (polygon welds and welds on a part are done).
- **Selection:**
  - component-object switch (the component switch «Выбор узлов» and component symbols are done);
  - single-bolt, cuts, points and planes switches.
- **Editing:**
  - clipboard copy/paste between models;
  - Smart select;
  - swap handles.
- **Property pane:** UDA dialogs, copying properties from another object. Column levels are edited in place («Низ»/«Верх»). A member type in the header is optional; overridden fields are marked «своё».
- **Other reference features:**
  - Applications & components catalog;
  - custom components;
  - Organizer;
  - phase manager;
  - Document manager;
  - Master drawing catalog;
  - multi-user mode;
  - cloud model sharing.
- **Not part of this release:** concrete and rebar (their ribbon tabs are visible but disabled).

Shortcut deviations (macOS):
- ⌘ replaces Ctrl for the application commands: ⌘S, ⌘Z, ⌘N, ⌘O, ⌘P palette.
- The usual detailing Ctrl commands use the Control key: Ctrl+M, Ctrl+C, Ctrl+A, Ctrl+P, Ctrl+I, Ctrl+K.
- F2/F3/F4 switch the model, drawings and lists modes here. In the reference workflow they are selection and snap switches; here those are toolbar buttons.
- Redo is ⇧⌘Z instead of Ctrl+Y.

Organizer: the «Дерево модели» panel groups parts («Группировать»: по типу,
по марке, по профилю, по уровню, по сборке) with the count and mass of each
category; a category's «Выбрать все» selects its parts in the model (Shift or
⌘ adds to the selection). Categories are recomputed from the model on every
revision, so they never go stale (`crates/desktop/src/organizer.rs`).
## Проверка модели

- «Запросить объект» (поиск команд, контекстное меню): окно со сведениями о первом выбранном объекте. Для детали: тип, имя, позиция, сечение, длина, материал, масса нетто, площадь поверхности, начало, число отверстий, вырезов, групп болтов и швов, сборка, узлы, свойства. Для болтов, швов, узлов, сборок, осей и уровней — их основные данные.
- «Сравнить детали»: две выбранные детали сравниваются по тем же данным, что и при нумерации (материал, сечение, длина или контур, толщина, отверстия и вырезы, свойства). Пустая таблица — детали получат одну позицию.
- «Измерить угол»: вершина, точка на первой стороне, точка на второй стороне. Угол и дополнительный угол — в строке состояния, стороны и значение — в 3D-виде. Esc завершает.
- «Секущая плоскость по точке»: укажите точку, плоскость проходит через неё перпендикулярно направлению взгляда, модель перед ней скрыта. «Убрать секущую плоскость» возвращает вид. Включённое «Сечение» по высоте имеет приоритет.

## Группы объектов и представление

«Представление объектов…» (поиск команд) открывает окно с двумя частями.

- Группы объектов: имя и условия. Условие — поле («Имя», «Профиль», «Материал», «Класс», «Тип детали», «Длина» или любое свойство детали по имени), сравнение («равно», «не равно», «содержит», «начинается с», «больше», «меньше») и значение. В «равно» работают шаблоны `*` и `?`, регистр не важен, дефис совпадает с «—» в толщине пластины. Условия связываются «И» и «ИЛИ», «И» сильнее: `a И b ИЛИ c` = `(a И b) ИЛИ c`. Пустая группа — все детали. Окно показывает, сколько деталей в группе. Для начала есть группы «Колонны», «Балки», «Пластины».
- Строки представления: группа, цвет (или «свой» — цвет детали или класса) и видимость («Видимый», «Прозрачный 50/70/90 %», «Скрытый»). Деталь получает вид первой подходящей строки, остальные детали не меняются. Скрытые представлением детали не выбираются щелчком.
- «Фильтр выбора» получил поле «Группа объектов»: выбираются только детали группы (вместе с полями имени, профиля, материала и класса).

Группы и строки живут в сеансе программы и пока не сохраняются в файл проекта.


## Точность рабочих плоскостей и навигации (2026-11-14)

Дробная отметка рабочей плоскости сохраняется в поле высоты без округления
при переключении вида и восстановлении сохранённых видов. Плоскость по трём
точкам сразу обновляет это поле. Горизонтальная плоскость допускает изменение
высоты при обоих направлениях нормали; наклонная показывает высоту начала
координат в недоступном поле с подсказкой. Некорректный ввод не двигает плоскость.

Начало вращения из вида сверху сохраняет ориентацию экранных осей.
Вращение вокруг точки сохраняет её положение на экране также при больших
мировых координатах. Нулевое перемещение не меняет камеру.
Автотесты проверяют масштабирование к курсору во всех четырёх именованных
видах, охват углов выбранной детали и числовое построение балки в наклонной
плоскости, включая её начало и локальные оси.

Ручная проверка macOS: задать дробную высоту, переключить виды и вернуться;
задать горизонтальную плоскость тремя точками и проверить поле; для наклонной
проверить недоступность поля; выйти вращением из вида сверху и проверить
отсутствие поворота изображения на 90°. Для проверки использовать копию проекта.

Проверено 2026-11-14: 42 теста прошли (desktop: `workplane_precision`,
`view_tools`, `property_pane`, `node_views`, `snapping`, `create_by_picks`;
renderer: `navigation_precision`, `viewport`); один нагрузочный тест штатно
пропущен. `cargo fmt --all --check`, `git diff --check` и Clippy обоих пакетов
с `--all-targets -- -D warnings` прошли. В отдельной Development-сборке macOS
проверены ввод `3600.123456789`, сохранение значения при смене ориентации
камеры и выход из вида сверху через Ctrl+Up без поворота изображения на 90°.
Тестовый `.obim` после закрытия побайтно совпадает с исходной фикстурой.
Переключение сохранённых видов и недоступность поля наклонной плоскости
проверены автотестами; ручная проверка этих двух сценариев ещё не выполнена.
Установленная `/Applications/Open BIM.app` этой итерацией не заменялась.


## Числовое задание рабочей плоскости (2026-11-14)

При вводе точки числа и обозначения узлов сетки получают приоритет перед
одноклавишными командами вида. Клавиша, запускающая команду (например, F для
измерения), не становится первым символом координаты. Это также проверено
для русской раскладки.

В команде «Рабочая плоскость по трём точкам» набор координат открывает окно
«Ввод координат». Enter принимает очередную точку. Доступны общие режимы:
`!x,y,z` / `G` — глобальные координаты, `$x,y,z` / `A` — от начала текущей
плоскости, `R x,y,z` — от предыдущей принятой точки. Без префикса используется
относительный ввод (для первой точки — от начала текущей плоскости).
Некорректное число оставляет принятые точки и позволяет исправить ввод.
Escape закрывает окно ввода; повторный Escape отменяет задание плоскости.

Проверки: `workplane_numeric` (3 теста, до исправления все воспроизводили
ошибку), `workplane_precision`, `keyboard_only`, `snapping`, `construction_trim`,
`detailing` — 33 теста прошли, один нагрузочный штатно пропущен. Clippy всего
workspace с `--all-targets -- -D warnings`, rustfmt и diff-check прошли.
Тесты и Development-сборка использовали release-оптимизацию без LTO.

На macOS в отдельной Development-сборке проверена последовательность
`!100,200,300.125` → `R 6000,0,1200` → `R -6000,4000,-1200` через настоящее
окно координат. После третьей точки команда завершилась, система координат
показывает рабочую плоскость, поле высоты недоступно и содержит `300.125`.
Тестовая копия `.obim` после закрытия побайтно совпадает с исходной фикстурой.


## Переключение основных команд моделирования (2026-11-14)

При запуске балки/колонны/пластины/оси, команд подрезки и построений,
болтов/швов, измерения расстояния или угла, задания рабочей плоскости,
секущей плоскости или центра вращения предыдущие незавершённые вводы
сбрасываются. Новые точки получает новая команда. Сбрасываются также
числовой ввод, его ошибка, временная опорная точка, клавиатурный курсор,
блокировки направлений и разовое переопределение привязки. Выделение,
параметры инструментов и текущая рабочая плоскость сохраняются.

До исправления тест воспроизводил перехват двух точек балки старым измерением.
`command_transitions` проверяет 49 переходов между семью основными режимами,
создание балки после незавершённого измерения с undo и сохранение выделения,
параметров балки и отметки плоскости при смене команд. Вместе с
`workplane_numeric`, `modeling_roundtrip`, `construction_trim`, `keyboard_only`,
`view_tools`, `create_by_picks`, `property_files` прошли 46 тестов.
Clippy всего workspace (`--all-targets -- -D warnings`), rustfmt и diff-check прошли.
Тесты и отдельная Development-сборка использовали release без LTO.

В окне macOS проверено: F (измерение) → «Балка» → ввод `!0,0,0` → подсказка
«Укажите конечную точку балки» → Escape. Тестовая копия `.obim` после закрытия
не изменилась. Установленное приложение и опубликованный Preview не заменялись.

«Схема сборных элементов» доступна на вкладке «Чертежи», через поиск команд и Shift+⌘+J (на Windows и Linux — Ctrl+Shift+J).
«Экспорт DWG» доступен на вкладке чертежей, в поиске команд и диспетчере документов.
«Совместная работа» доступна на вкладке «Управление». Shift+⌘+M на Mac и Ctrl+Shift+M на Windows и Linux публикуют текущую копию.
