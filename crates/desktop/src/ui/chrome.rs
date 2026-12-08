//! Window chrome: title row with quick access and quick launch,
//! side pane strip with panels (the ribbon is in `ribbon.rs`), two bottom
//! toolbars (work plane, model search, snap and selection switches) and the
//! status bar with the current prompt.
use super::icons::{self, Icon};
use super::{Cmd, FocusArea, Mode, Request, Workbench, commands, theme};
use crate::interaction::snap::SnapKind;
use crate::tools::ui::{Action, ToolsPanel, select};
use eframe::egui;
use open_bim_model::ObjectId;
use std::collections::BTreeSet;
use std::sync::Arc;

pub use super::ribbon::{Item, RibbonTab, UNAVAILABLE, groups};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePanel {
    Properties,
    Edit,
    Detailing,
    Connections,
    Clash,
    Tree,
    Views,
}

impl SidePanel {
    pub fn title(self) -> &'static str {
        match self {
            Self::Properties => "Свойства",
            Self::Edit => "Правка выбранных",
            Self::Detailing => "Болты, отверстия и швы",
            Self::Connections => "Узлы",
            Self::Clash => "Нумерация и коллизии",
            Self::Tree => "Дерево модели",
            Self::Views => "Виды модели",
        }
    }
}

pub(super) fn tooltip(cmd: Cmd) -> String {
    let shortcut = commands::shortcut_text(cmd);
    let label = commands::spec(cmd).label;
    if shortcut.is_empty() {
        label.to_string()
    } else {
        format!("{label} · {shortcut}")
    }
}

fn joint_preview(
    project: &open_bim_model::Project,
    idea: &open_bim_connections::suggest::Suggestion,
) -> Vec<(open_bim_renderer::DVec3, open_bim_renderer::DVec3)> {
    use open_bim_model::ElementShape;
    use open_bim_renderer::DVec3;
    let line = |id| {
        let element = project.elements.get(&id)?;
        let ElementShape::Member { length, frame, .. } = &element.shape else {
            return None;
        };
        Some((
            DVec3::from_array(frame.origin.0),
            DVec3::from_array(
                frame
                    .world(open_bim_model::Point3([0., 0., length.value()]))
                    .0,
            ),
        ))
    };
    let (Some((a, b)), Some((c, d))) = (line(idea.primary), line(idea.secondary)) else {
        return Vec::new();
    };
    let end = if idea.at_end { d } else { c };
    let dir = b - a;
    let t = ((end - a).dot(dir) / dir.dot(dir).max(1e-9)).clamp(0., 1.);
    vec![(end, a + dir * t)]
}

impl Workbench {
    pub(super) fn run(&mut self, cmd: Cmd, requests: &mut Vec<Request>) {
        if let Some(r) = self.execute(cmd) {
            requests.push(r);
        }
    }

    /// Whether viewport clicks go to a pick command.
    pub fn picking(&self) -> bool {
        self.engine.active()
            || self.workplane_picks.is_some()
            || self.detail.picks_points()
            || self.edit_pick.op.is_some()
            || self.special.picking.is_some()
            || self.measure.is_some()
            || self.angle_picks.is_some()
            || self.clip_pick
            || self.paste_pick
            || self.view_tools.centre_pick
            || matches!(
                self.trim.need(),
                Some(
                    crate::interaction::trim::Need::Point | crate::interaction::trim::Need::Polygon
                )
            )
    }

    /// A command is collecting input: points, parts, or a creation dialog.
    /// Part picks (a bolt's main part) are a command even though the cursor
    /// is not yet choosing a point.
    pub fn in_command(&self) -> bool {
        self.swept_dialog.is_some()
            || self.engine.active()
            || self.workplane_picks.is_some()
            || self.trim.prompt().is_some()
            || self.detail.prompt().is_some()
            || self.components.prompt().is_some()
            || self.management.prompt().is_some()
            || self.edit_pick.prompt().is_some()
            || self.special.prompt().is_some()
            || self.view_tools.centre_pick
            || self.paste_pick
            || self.clip_pick
            || self.angle_picks.is_some()
            || self.measure.is_some()
    }

    /// What the status bar says. A running command keeps its own step and
    /// the way back to selection; otherwise the line follows the frame.
    pub fn prompt(&self) -> String {
        let step = self.step_prompt();
        if self.in_command() {
            crate::interaction::workflow::with_escape(&step)
        } else {
            crate::interaction::workflow::idle(
                self.editor.document.project(),
                self.editor.selected.len(),
            )
        }
    }

    fn step_prompt(&self) -> String {
        if self.swept_dialog.is_some() {
            return "Гнутая деталь: размеры в окне, затем «Создать»".into();
        }
        if self.workplane_picks.is_some() {
            self.workplane_prompt()
        } else if let Some(p) = self.trim.prompt() {
            p
        } else if let Some(p) = self.detail.prompt() {
            p
        } else if let Some(p) = self.components.prompt() {
            p
        } else if let Some(p) = self.management.prompt() {
            p
        } else if let Some(p) = self.edit_pick.prompt() {
            p
        } else if let Some(p) = self.special.prompt() {
            p.into()
        } else if self.view_tools.centre_pick {
            "Центр вращения: укажите точку, вокруг которой вращать вид".into()
        } else if self.paste_pick {
            "Вставить: укажите точку вставки (базовая точка — начало первого объекта)".into()
        } else if self.clip_pick {
            "Секущая плоскость: укажите точку, через которую она пройдёт".into()
        } else if let Some(m) = &self.angle_picks {
            match m.len() {
                0 => "Измерение угла: укажите вершину угла".into(),
                1 => "Укажите точку на первой стороне угла".into(),
                _ => "Укажите точку на второй стороне угла".into(),
            }
        } else if let Some(m) = &self.measure {
            if m.is_empty() {
                "Укажите первую точку измерения".into()
            } else {
                "Укажите вторую точку измерения".into()
            }
        } else {
            self.engine.prompt()
        }
    }

    /// Viewport click selection honouring the selection switches: the part,
    /// its whole assembly, or nothing; `mode` is replace / Shift add / Ctrl toggle.
    pub fn select_picked(
        &mut self,
        id: Option<ObjectId>,
        mode: crate::interaction::selection::Click,
    ) {
        use crate::interaction::selection::{Click, apply, expand_assemblies};
        let project = self.editor.document.project();
        let mut ids: BTreeSet<ObjectId> = id
            .filter(|id| project.elements.contains_key(id))
            .filter(|_| self.select.parts || self.select.assemblies)
            .filter(|id| self.filter.allows(project, *id))
            .into_iter()
            .collect();
        if self.select.assemblies {
            expand_assemblies(project, &mut ids);
        }
        if ids.is_empty() && mode != Click::Replace {
            return;
        }
        apply(&mut self.editor.selected, &ids, mode);
        self.sync_selection();
    }

    /// Give keyboard focus to a field when its area was chosen by F6/⌘F.
    fn take_focus(&mut self, ui: &egui::Ui, area: FocusArea, id: egui::Id) {
        if self.focus_target == Some(area) {
            self.focus_target = None;
            ui.memory_mut(|m| m.request_focus(id));
        }
    }

    /// Alt+arrow: move the keyboard cursor to the next snap point (while a
    /// command picks points) or the next part (otherwise) in that direction.
    pub fn keyboard_step(
        &mut self,
        p: &open_bim_renderer::overlay::Projector,
        arrow: crate::interaction::keyboard_cursor::Arrow,
    ) {
        use crate::interaction::keyboard_cursor::{object_points, snap_points, step};
        let project = self.editor.document.project();
        if self.picking() {
            let points = snap_points(project);
            let from = self
                .kb_cursor
                .or(self.engine.picks.last().copied())
                .unwrap_or(self.engine.workplane.origin);
            match step(p, &points, from, arrow) {
                Some(i) => {
                    let q = points[i];
                    self.kb_cursor = Some(q);
                    self.message(format!(
                        "Курсор: {:.0}, {:.0}, {:.0} — Пробел указывает точку",
                        q.x, q.y, q.z
                    ));
                }
                None => self.message("В этом направлении нет точек привязки"),
            }
        } else {
            let objects = object_points(project);
            let from = self.kb_cursor.unwrap_or_default();
            let points: Vec<_> = objects.iter().map(|o| o.1).collect();
            // The first press lands on the first part; later ones step.
            let found = if self.kb_object.is_none() {
                (!objects.is_empty()).then_some(0)
            } else {
                step(p, &points, from, arrow)
            };
            match found {
                Some(i) => {
                    let (id, q) = objects[i];
                    self.kb_cursor = Some(q);
                    self.kb_object = Some(id);
                    let name = &project.elements[&id].name;
                    self.message(format!(
                        "Объект: {name} #{} — Пробел выбирает, Alt+Пробел добавляет/убирает",
                        id.0
                    ));
                }
                None => self.message("В этом направлении нет объектов"),
            }
        }
    }

    /// Space: pick the keyboard cursor point, or select the object under it.
    pub fn keyboard_space(
        &mut self,
        mode: crate::interaction::selection::Click,
    ) -> Option<Request> {
        if self.picking() {
            let point = self.kb_cursor?;
            return self.pick(point);
        }
        let id = self.kb_object?;
        self.select_picked(Some(id), mode);
        self.message(format!("Выбрано объектов: {}", self.editor.selected.len()));
        None
    }

    /// Plate contour preview for the overlay: the picked points plus the
    /// cursor (or the rectangle corners) and whether the cursor point would be
    /// accepted.
    pub fn plate_preview(
        &self,
        cursor: Option<open_bim_renderer::DVec3>,
    ) -> Option<(Vec<open_bim_renderer::DVec3>, bool)> {
        use crate::interaction::polygon::{self, PlateMode};
        self.engine.tool.filter(|k| k.is_plate())?;
        let wp = &self.engine.workplane;
        let local = |p: open_bim_renderer::DVec3| {
            let l = wp.to_local(p);
            [l.x, l.y]
        };
        let picks = &self.engine.picks;
        let level = picks.first().map_or(0., |p| wp.to_local(*p).z);
        let world = |c: [f64; 2]| wp.to_world(open_bim_renderer::DVec3::new(c[0], c[1], level));
        match (self.editor.draft.plate_mode, picks.as_slice(), cursor) {
            (PlateMode::Polygon, _, _) => {
                let mut points = picks.clone();
                let valid = match cursor {
                    Some(c) => {
                        let ok = polygon::check_next(
                            &picks.iter().map(|p| local(*p)).collect::<Vec<_>>(),
                            local(c),
                        )
                        .is_ok();
                        points.push(c);
                        ok
                    }
                    None => self.engine.error.is_none(),
                };
                (!points.is_empty()).then_some((points, valid))
            }
            (PlateMode::Rectangle, [a], Some(c)) => match polygon::rectangle(local(*a), local(c)) {
                Ok(r) => Some((r.into_iter().map(world).collect(), true)),
                Err(_) => Some((vec![*a, c], false)),
            },
            (PlateMode::RotatedRectangle, [a, b], Some(c)) => {
                match polygon::rotated_rectangle(local(*a), local(*b), local(c)) {
                    Ok(r) => Some((r.into_iter().map(world).collect(), true)),
                    Err(_) => Some((vec![*a, *b, c], false)),
                }
            }
            (PlateMode::RotatedRectangle, [a], Some(c)) => Some((vec![*a, c], true)),
            _ => None,
        }
    }

    /// Viewport click: the part under the cursor, otherwise the grid line
    /// near it (when the «Выбор осей» switch is on).
    pub fn select_clicked(
        &mut self,
        part: Option<ObjectId>,
        axis: Option<ObjectId>,
        mode: crate::interaction::selection::Click,
    ) {
        if let Some(key) = part
            .and_then(|id| self.references.viewport_key(id))
            .cloned()
            && axis.is_none()
        {
            self.editor.selected.clear();
            self.references.selected = Some(key);
            self.side_panel = Some(SidePanel::Properties);
            return;
        }
        self.references.selected = None;
        let project = self.editor.document.project();
        let allowed = |id: &ObjectId| {
            (self.select.grids && project.axes.contains_key(id))
                || (self.select.levels && project.levels.contains_key(id))
                || (self.select.components && project.connections.contains_key(id))
                || project.construction.contains_key(id)
                || project.dimensions.contains_key(id)
        };
        match (part, axis.filter(allowed)) {
            (None, Some(axis)) => {
                let name = match (project.axes.get(&axis), project.levels.get(&axis)) {
                    (Some(a), _) => format!("Выбрана ось {}", a.name),
                    (_, Some(l)) => format!("Выбран уровень {}", l.name),
                    _ if project.dimensions.contains_key(&axis) => "Выбран размер".into(),
                    _ if project.connections.contains_key(&axis) => {
                        let c = &project.connections[&axis];
                        format!(
                            "Выбран узел «{}»: {} (двойной щелчок — свойства, Delete — удалить)",
                            c.template.name,
                            crate::interaction::component_symbols::status(c).label()
                        )
                    }
                    _ => "Выбран вспомогательный объект (Delete — удалить)".into(),
                };
                crate::interaction::selection::apply(
                    &mut self.editor.selected,
                    &BTreeSet::from([axis]),
                    mode,
                );
                self.sync_selection();
                self.message(name);
            }
            _ => self.select_picked(part, mode),
        }
    }

    /// A click on a handle of a selected object picks that handle (Shift
    /// adds, Ctrl toggles); «Переместить» then moves only the picked handles.
    pub fn select_handle(
        &mut self,
        object: ObjectId,
        kind: open_bim_renderer::overlay::HandleKind,
        mode: crate::interaction::selection::Click,
    ) {
        use crate::interaction::selection::Click;
        let key = (object, kind);
        let had = self.editor.handles.contains(&key);
        match mode {
            Click::Replace => self.editor.handles = vec![key],
            Click::Add if !had => self.editor.handles.push(key),
            Click::Add => {}
            Click::Toggle if had => self.editor.handles.retain(|h| *h != key),
            Click::Toggle => self.editor.handles.push(key),
        }
        let n = self.editor.selected_handles().len();
        self.message(format!(
            "Ручек выбрано: {n}. «Переместить» сдвигает только выбранные ручки"
        ));
    }

    /// Area selection (left→right window, right→left crossing).
    pub fn select_area(
        &mut self,
        projector: &open_bim_renderer::overlay::Projector,
        from: [f64; 2],
        to: [f64; 2],
        mode: crate::interaction::selection::Click,
    ) {
        let ids = crate::interaction::selection::area(
            self.editor.document.project(),
            projector,
            &self.hidden,
            from,
            to,
            self.select,
        );
        let project = self.editor.document.project();
        let ids = ids
            .into_iter()
            .filter(|id| self.filter.allows(project, *id))
            .collect();
        crate::interaction::selection::apply(&mut self.editor.selected, &ids, mode);
        self.sync_selection();
        self.message(format!("Выбрано объектов: {}", self.editor.selected.len()));
    }

    /// Select parts whose name, profile, material or ID contains the text.
    pub fn search_model(&mut self) -> usize {
        let query = self.search.trim().to_lowercase();
        if query.is_empty() {
            return 0;
        }
        let project = self.editor.document.project();
        let found: std::collections::BTreeSet<ObjectId> = project
            .elements
            .values()
            .filter(|e| {
                let profile = match &e.shape {
                    open_bim_model::ElementShape::Member { profile, .. } => project
                        .profiles
                        .get(profile)
                        .map(|p| p.name.as_str())
                        .unwrap_or(""),
                    open_bim_model::ElementShape::Plate { .. } => "пластина",
                };
                let material = project
                    .materials
                    .get(&e.material)
                    .map(|m| m.name.as_str())
                    .unwrap_or("");
                format!("{} {} {} #{}", e.name, profile, material, e.id.0)
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|e| e.id)
            .collect();
        let n = found.len();
        self.editor.selected = found;
        self.message(format!("Найдено и выбрано: {n}"));
        n
    }

    pub(super) fn chrome(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        if self.theme_applied != Some(self.light_theme) {
            theme::set_theme(ui.ctx(), self.light_theme);
            self.theme_applied = Some(self.light_theme);
        }
        if self.expanded_workspace {
            egui::Panel::top("expanded workspace").show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Вернуть панели · F11").clicked() {
                        self.run(Cmd::ToggleExpandedWorkspace, requests);
                    }
                    if ui
                        .selectable_label(self.expanded_snap_toolbar, "Привязки")
                        .on_hover_text("Привязки, рабочая плоскость и поиск в модели")
                        .clicked()
                    {
                        self.expanded_snap_toolbar = !self.expanded_snap_toolbar;
                    }
                    if ui
                        .selectable_label(
                            self.mode == Mode::Model
                                && self.side_panel == Some(SidePanel::Properties),
                            "Свойства",
                        )
                        .clicked()
                    {
                        self.run(Cmd::PanelProperties, requests);
                    }
                    if ui
                        .button("Команды")
                        .on_hover_text(tooltip(Cmd::Palette))
                        .clicked()
                    {
                        self.run(Cmd::Palette, requests);
                    }
                });
            });
            self.command_guidance(ui, requests);
            if self.expanded_snap_toolbar {
                self.status_bar(ui);
                self.snap_toolbar(ui, requests);
            }
            if self.side_panel.is_some() || self.mode != Mode::Model {
                self.side(ui, requests);
            }
            self.contextual_toolbar(ui.ctx(), requests);
            return;
        }
        self.title_row(ui, requests);
        self.ribbon(ui, requests);
        self.command_guidance(ui, requests);
        self.status_bar(ui);
        self.selection_toolbar(ui, requests);
        self.snap_toolbar(ui, requests);
        self.side(ui, requests);
        self.contextual_toolbar(ui.ctx(), requests);
    }

    fn title_row(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        egui::Panel::top("title").show(ui, |ui| {
            ui.horizontal(|ui| {
                let (badge, _) = ui.allocate_exact_size(egui::vec2(22., 22.), egui::Sense::hover());
                ui.painter().rect_filled(badge, 6., theme::BRAND);
                icons::paint(
                    ui.painter(),
                    badge.shrink(3.),
                    Icon::Layers,
                    egui::Color32::WHITE,
                    true,
                );
                for (cmd, icon) in [
                    (Cmd::SaveProject, Icon::Save),
                    (Cmd::Undo, Icon::Undo),
                    (Cmd::Redo, Icon::Redo),
                ] {
                    let enabled = match cmd {
                        Cmd::Undo => self.editor.document.history_depth().0 > 0,
                        Cmd::Redo => self.editor.document.history_depth().1 > 0,
                        _ => true,
                    } && !self.busy();
                    if icons::button(
                        ui,
                        icon,
                        16.,
                        None,
                        commands::spec(cmd).label,
                        &tooltip(cmd),
                        enabled,
                        false,
                    )
                    .clicked()
                    {
                        self.run(cmd, requests);
                    }
                }
                self.history_button(ui, requests);
                // Reserve a bounded document area instead of painting a full
                // path across the quick access buttons and command search.
                let document_width = (ui.available_width() - 310.).max(40.);
                let document = format!(
                    "{}{} · {}",
                    if self.modified() { "* " } else { "" },
                    super::platform::document_name(&self.tools.path),
                    self.view_title
                );
                ui.add_sized(
                    [document_width, 22.],
                    egui::Label::new(egui::RichText::new(document).strong()).truncate(),
                )
                .on_hover_text(&self.tools.path);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(
                        ui,
                        Icon::Help,
                        18.,
                        None,
                        "Горячие клавиши",
                        &tooltip(Cmd::Help),
                        true,
                        self.help,
                    )
                    .clicked()
                    {
                        self.run(Cmd::Help, requests);
                    }
                    if icons::button(
                        ui,
                        Icon::WorkArea,
                        18.,
                        None,
                        commands::spec(Cmd::ToggleExpandedWorkspace).label,
                        &tooltip(Cmd::ToggleExpandedWorkspace),
                        true,
                        false,
                    )
                    .clicked()
                    {
                        self.run(Cmd::ToggleExpandedWorkspace, requests);
                    }
                    self.command_search(ui, requests);
                });
            });
        });
    }

    pub(super) fn dismiss_command_search(&mut self, ctx: &egui::Context) {
        let field_id = egui::Id::new("quick launch");
        if ctx.memory(|memory| memory.has_focus(field_id))
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.quick_launch.clear();
            ctx.data_mut(|d| d.remove::<usize>(field_id.with("selected result")));
            ctx.memory_mut(|memory| memory.surrender_focus(field_id));
        }
    }

    fn command_search(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let field_id = egui::Id::new("quick launch");
        let row_id = field_id.with("selected result");
        let results_id = field_id.with("results");
        let had_focus = ui.memory(|memory| memory.has_focus(field_id));
        let (up, down) = if had_focus {
            ui.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                )
            })
        } else {
            (false, false)
        };
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.quick_launch)
                .id(field_id)
                .event_filter(egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                    ..Default::default()
                })
                .hint_text("Поиск команд")
                .desired_width(200.),
        );
        let (search, _) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
        icons::paint(
            ui.painter(),
            search,
            Icon::Search,
            ui.visuals().weak_text_color(),
            true,
        );
        edit.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Быстрый запуск")
        });
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        // The text field can lose focus when a result receives a mouse click.
        let pointer_over_results =
            ui.input(|input| input.pointer.interact_pos())
                .is_some_and(|position| {
                    ui.ctx().layer_id_at(position)
                        == Some(egui::LayerId::new(egui::Order::Foreground, results_id))
                });
        let show_results = edit.has_focus() || pointer_over_results;
        if (!show_results && !enter) || self.quick_launch.trim().is_empty() {
            ui.data_mut(|d| d.remove::<usize>(row_id));
            return;
        }
        let mut results = commands::search(&self.quick_launch);
        results.truncate(8);
        let mut row = if edit.changed() {
            0
        } else {
            ui.data(|d| d.get_temp::<usize>(row_id)).unwrap_or_default()
        };
        row = (row + usize::from(down))
            .saturating_sub(usize::from(up))
            .min(results.len().saturating_sub(1));
        ui.data_mut(|d| d.insert_temp(row_id, row));

        let mut chosen = if enter {
            results.get(row).copied()
        } else {
            None
        };
        if show_results {
            egui::Area::new(results_id)
                .fixed_pos(edit.rect.left_bottom() + egui::vec2(0., 4.))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(edit.rect.width());
                        if results.is_empty() {
                            ui.weak("Команды не найдены");
                        }
                        for (index, cmd) in results.into_iter().enumerate() {
                            if ui
                                .selectable_label(index == row, commands::caption(cmd))
                                .clicked()
                            {
                                chosen = Some(cmd);
                            }
                        }
                    });
                });
        }
        if let Some(cmd) = chosen {
            self.quick_launch.clear();
            edit.surrender_focus();
            ui.data_mut(|d| d.remove::<usize>(row_id));
            self.run(cmd, requests);
        }
    }

    /// Undo history: the steps newest first, then the undone ones; a pick
    /// undoes or redoes everything up to that step.
    fn history_button(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let (undo, redo) = self.editor.document.history_labels();
        let (undo, redo): (Vec<String>, Vec<String>) = (
            undo.iter().map(|l| l.to_string()).collect(),
            redo.iter().map(|l| l.to_string()).collect(),
        );
        let response = icons::button(
            ui,
            Icon::History,
            16.,
            None,
            "Журнал отмен",
            "Журнал отмен: отменить или повторить сразу несколько шагов",
            !(undo.is_empty() && redo.is_empty()) && !self.busy(),
            false,
        );
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(220.);
            ui.label(egui::RichText::new("Журнал отмен").strong());
            egui::ScrollArea::vertical()
                .max_height(320.)
                .show(ui, |ui| {
                    // Redo steps on top, greyed: the next redo is nearest the line.
                    for (i, label) in redo.iter().enumerate() {
                        let steps = redo.len() - i;
                        let text = egui::RichText::new(label).weak();
                        if ui
                            .selectable_label(false, text)
                            .on_hover_text(format!("Повторить шагов: {steps}"))
                            .clicked()
                        {
                            requests.push(Request::Action(Action::History(true, steps)));
                        }
                    }
                    if !redo.is_empty() {
                        ui.separator();
                    }
                    for (i, label) in undo.iter().rev().enumerate() {
                        let steps = i + 1;
                        if ui
                            .selectable_label(i == 0, label)
                            .on_hover_text(format!("Отменить шагов: {steps}"))
                            .clicked()
                        {
                            requests.push(Request::Action(Action::History(false, steps)));
                        }
                    }
                });
        });
    }

    /// Keep the next step readable even when the status bar is crowded.
    /// Both this panel and the keyboard use the command registry and dispatcher.
    fn command_guidance(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        if self.mode != Mode::Model || !self.in_command() {
            return;
        }
        egui::Panel::top("command guidance")
            .frame(egui::Frame::side_top_panel(ui.style()).fill(theme::selected_fill(ui.visuals())))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        theme::accent(ui.visuals()),
                        egui::RichText::new(self.prompt()).strong(),
                    );
                    if ui
                        .button(super::commands::caption(Cmd::CancelTool))
                        .clicked()
                    {
                        self.run(Cmd::CancelTool, requests);
                    }
                });
                // Cancellation can end the command in this frame.
                if !self.in_command() {
                    return;
                }
                if self.picking() {
                    ui.label(
                        "Точка: щёлкните в модели или начните вводить координаты. Размеры — в мм.",
                    );
                    ui.label(self.point_context());
                    if let Some(error) = &self.engine.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                }
            });
    }

    /// Read-only feedback: never changes the plane, picks or snap settings.
    pub fn point_context(&self) -> String {
        let plane = self.engine.workplane;
        let origin = plane.origin;
        let normal = plane.axes[2];
        let orientation = if plane.is_horizontal() {
            "горизонтальная".to_string()
        } else {
            format!(
                "наклонная, нормаль ≈ ({:.3}; {:.3}; {:.3})",
                normal.x, normal.y, normal.z
            )
        };
        let snap = self.last_snap.map_or("не найдена", |kind| kind.label());
        format!(
            "Рабочая плоскость: {orientation} · начало ({}, {}, {}) мм · Привязка: {snap}",
            origin.x, origin.y, origin.z
        )
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .frame(egui::Frame::side_top_panel(ui.style()).fill(theme::ribbon_bg(ui.visuals())))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let secondary = |text: String| egui::RichText::new(text).weak();
                    let prompt = self.prompt();
                    let text =
                        if let Some(error) = self.engine.error.clone().filter(|_| self.picking()) {
                            // A refused pick says why; the step stays on the same line.
                            format!("⚠ {error}  ·  {prompt}")
                        } else if self.in_command() {
                            prompt.clone()
                        } else {
                            crate::interaction::workflow::join_feedback(
                                self.tools.message.as_deref().unwrap_or(""),
                                &prompt,
                            )
                        };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Graphics and model size only on hover, as the reference
                        // status bar shows just the selection.
                        ui.label(secondary(format!(
                            "{} объектов и {} ручек выбрано",
                            self.editor.selected.len(),
                            self.editor.selected_handles().len()
                        )))
                        .on_hover_text(format!(
                            "{} · {} объектов · рев. {}",
                            self.gpu,
                            self.objects,
                            self.editor.document.project().revision
                        ));

                        if let Some(status) = self.sharing.status() {
                            ui.label(secondary(status));
                        }
                        if let Some(at) = self.tools.autosave.last_snapshot {
                            let minutes = at.elapsed().as_secs() / 60;
                            ui.label(secondary(if minutes == 0 {
                                "Автосохранено только что".to_string()
                            } else {
                                format!("Автосохранено {minutes} мин назад")
                            }));
                        }
                        if let Some(hint) = &self.shortcut_hint {
                            ui.label(egui::RichText::new(hint).weak());
                        }
                        if let Some(kind) = self.last_snap.filter(|_| self.picking()) {
                            ui.label(secondary(kind.label().to_string()));
                        }
                        if let Some(kind) = self.snap_override.filter(|_| self.picking()) {
                            ui.label(secondary(format!(
                                "Только: {}",
                                kind.label().to_lowercase()
                            )));
                        }
                        if let Some(locks) = self.locks.describe().filter(|_| self.picking()) {
                            ui.label(secondary(locks));
                        }
                        // The prompt takes the remaining width and is cut, never
                        // overlapping the counters on the right.
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let prompt = self.prompt();
                            let prompt_color = if self.engine.error.is_some() && self.picking() {
                                ui.visuals().error_fg_color
                            } else if self.in_command() {
                                theme::accent(ui.visuals())
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.add(
                                egui::Label::new(egui::RichText::new(&text).color(prompt_color))
                                    .truncate(),
                            )
                            .on_hover_text(format!("{text}\n{prompt}"));
                        });
                    });
                });
            });
    }

    fn selection_toolbar(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        egui::Panel::bottom("selection toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Выбор:");
                let f = &mut self.select;
                for (icon, name, tip, flag) in [
                    (
                        Icon::SelectParts,
                        "Выбор деталей",
                        "Выбирать детали",
                        &mut f.parts,
                    ),
                    (
                        Icon::SelectAssemblies,
                        "Выбор сборок",
                        "Выбирать сборку целиком (Alt+щелчок — сборка один раз)",
                        &mut f.assemblies,
                    ),
                    (
                        Icon::SelectComponents,
                        "Выбор узлов",
                        "Выбирать узлы по их символам",
                        &mut f.components,
                    ),
                    (
                        Icon::SelectBolts,
                        "Выбор болтов",
                        "Выбирать болтовые группы",
                        &mut f.bolts,
                    ),
                    (
                        Icon::SelectWelds,
                        "Выбор швов",
                        "Выбирать сварные швы",
                        &mut f.welds,
                    ),
                    (
                        Icon::SelectGrid,
                        "Выбор осей",
                        "Выбирать линии сетки",
                        &mut f.grids,
                    ),
                    (
                        Icon::SelectLevels,
                        "Выбор уровней",
                        "Выбирать уровни (отметки)",
                        &mut f.levels,
                    ),
                ] {
                    if icons::button(ui, icon, 18., None, name, tip, true, *flag).clicked() {
                        *flag = !*flag;
                    }
                }
                // Selection filter: «standard» or a saved object group.
                let current = if !self.filter.active() {
                    "standard".to_string()
                } else {
                    match &self.filter.group {
                        Some(g)
                            if [
                                &self.filter.name,
                                &self.filter.profile,
                                &self.filter.material,
                                &self.filter.class,
                            ]
                            .iter()
                            .all(|f| f.trim().is_empty()) =>
                        {
                            g.name.clone()
                        }
                        _ => "свой фильтр".into(),
                    }
                };
                let mut choice: Option<Option<usize>> = None;
                egui::ComboBox::new("selection filter", "")
                    .selected_text(current.clone())
                    .width(110.)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current == "standard", "standard")
                            .clicked()
                        {
                            choice = Some(None);
                        }
                        for (i, g) in self.groups.iter().enumerate() {
                            if ui.selectable_label(current == g.name, &g.name).clicked() {
                                choice = Some(Some(i));
                            }
                        }
                    })
                    .response
                    .widget_info_named("Фильтр выбора")
                    .on_hover_text(
                        "Фильтр выбора: «standard» — все объекты, иначе группа объектов",
                    );
                match choice {
                    Some(None) => self.filter = Default::default(),
                    Some(Some(i)) => {
                        self.filter = crate::interaction::selection::PropertyFilter {
                            enabled: true,
                            group: self.groups.get(i).cloned(),
                            ..Default::default()
                        }
                    }
                    None => {}
                }
                let dm = self.direct_modification;
                if icons::button(
                    ui,
                    Icon::Move,
                    18.,
                    None,
                    "Прямое изменение",
                    &tooltip(Cmd::ToggleDirectModification),
                    true,
                    dm,
                )
                .clicked()
                {
                    self.run(Cmd::ToggleDirectModification, requests);
                }
                // Switches as small icons, like the snap switches.
                for (cmd, icon, name, on) in [
                    (
                        Cmd::ToggleDragDrop,
                        Icon::Copy,
                        "Перетаскивание",
                        self.drag_drop,
                    ),
                    (Cmd::ToggleRollover, Icon::Show, "Подсветка", self.rollover),
                    (
                        Cmd::ToggleComponentSymbols,
                        Icon::Component,
                        "Символы узлов",
                        self.show_components,
                    ),
                    (
                        Cmd::SelectionFilter,
                        Icon::Catalog,
                        "Фильтр",
                        self.filter.active(),
                    ),
                ] {
                    if icons::button(ui, icon, 18., None, name, &tooltip(cmd), true, on).clicked() {
                        self.run(cmd, requests);
                    }
                }
                ui.checkbox(&mut self.extend_selection, "Добавлять к выбору");
                ui.separator();
                for mode in [Mode::Model, Mode::Drawings, Mode::Reports] {
                    let (label, cmd) = match mode {
                        Mode::Model => ("3D модель", Cmd::ModeModel),
                        Mode::Drawings => ("Чертежи", Cmd::ModeDrawings),
                        Mode::Reports => ("Ведомости", Cmd::ModeReports),
                    };
                    if ui
                        .selectable_label(
                            self.mode == mode,
                            format!("{label} · {}", commands::shortcut_text(cmd)),
                        )
                        .clicked()
                    {
                        self.mode = mode;
                    }
                }
            });
        });
    }

    fn snap_toolbar(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        egui::Panel::bottom("snap toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.take_focus(ui, FocusArea::QuickLaunch, egui::Id::new("quick launch"));
                self.take_focus(ui, FocusArea::Search, egui::Id::new("model search"));
                let custom = self.engine.workplane != crate::interaction::Workplane::default()
                    && self.engine.workplane.axes[2] != open_bim_renderer::DVec3::Z;
                let mut choice = custom;
                let coordinate = egui::ComboBox::new("coordinate system", "Система координат")
                    .selected_text(if custom {
                        "Рабочая плоскость"
                    } else {
                        "Начало координат модели"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut choice, false, "Начало координат модели");
                        ui.selectable_value(&mut choice, true, "Рабочая плоскость по 3 точкам…");
                    });
                if self.focus_target == Some(FocusArea::Toolbar) {
                    self.focus_target = None;
                    coordinate.response.request_focus();
                }
                if choice != custom {
                    self.run(
                        if choice {
                            Cmd::WorkPlaneThreePoints
                        } else {
                            Cmd::WorkPlaneReset
                        },
                        requests,
                    );
                }
                ui.separator();
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(egui::Id::new("model search"))
                        .hint_text("Поиск в модели")
                        .desired_width(150.),
                );
                edit.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Поиск в модели")
                });
                let go = icons::button(
                    ui,
                    Icon::Search,
                    16.,
                    None,
                    "Найти в модели",
                    "Выбрать найденные объекты",
                    true,
                    false,
                );
                if go.clicked()
                    || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.search_model();
                }
                ui.separator();
                let sw = &mut self.switches;
                let geometry: (Icon, &str, &mut bool) =
                    (Icon::SnapNearest, "Геометрия", &mut sw.geometry);
                let mut kinds = vec![geometry];
                for (kind, flag) in [
                    (SnapKind::Reference, &mut sw.reference),
                    (SnapKind::EndPoint, &mut sw.end),
                    (SnapKind::Center, &mut sw.center),
                    (SnapKind::MidPoint, &mut sw.mid),
                    (SnapKind::Intersection, &mut sw.intersection),
                    (SnapKind::Perpendicular, &mut sw.perpendicular),
                    (SnapKind::Parallel, &mut sw.parallel),
                    (SnapKind::Extension, &mut sw.extension),
                    (SnapKind::Line, &mut sw.line),
                    (SnapKind::Nearest, &mut sw.nearest),
                ] {
                    kinds.push((icons::snap(kind), kind.label(), flag));
                }
                // The two main switches first.
                kinds.swap(0, 1);
                for (icon, name, flag) in kinds {
                    if icons::button(
                        ui,
                        icon,
                        16.,
                        None,
                        name,
                        &format!("Привязка: {}", name.to_lowercase()),
                        true,
                        *flag,
                    )
                    .clicked()
                    {
                        *flag = !*flag;
                    }
                }
                let ortho = self.switches.ortho;
                if icons::button(
                    ui,
                    Icon::Ortho,
                    16.,
                    None,
                    "Ортогонально",
                    &tooltip(Cmd::ToggleOrtho),
                    true,
                    ortho,
                )
                .clicked()
                {
                    self.run(Cmd::ToggleOrtho, requests);
                }
                let sw = &mut self.switches;
                egui::ComboBox::new("snap depth", "")
                    .selected_text(if sw.depth_plane {
                        "Плоскость"
                    } else {
                        "Авто"
                    })
                    .width(90.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut sw.depth_plane, false, "Авто");
                        ui.selectable_value(&mut sw.depth_plane, true, "Плоскость");
                    })
                    .response
                    .widget_info_named("Глубина привязки")
                    .on_hover_text(
                        "Глубина привязки: «Авто» — точка там, где она есть; \
                         «Плоскость» — точка переносится на плоскость привязки",
                    );
                egui::ComboBox::new("snap plane", "")
                    .selected_text(if sw.view_plane {
                        "Плоскость вида"
                    } else {
                        "Рабочая плоскость"
                    })
                    .width(140.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut sw.view_plane, true, "Плоскость вида");
                        ui.selectable_value(&mut sw.view_plane, false, "Рабочая плоскость");
                    })
                    .response
                    .widget_info_named("Плоскость привязки")
                    .on_hover_text("Плоскость, на которую попадают свободные точки");
                ui.add(
                    egui::DragValue::new(&mut self.snap_tolerance_px)
                        .range(4.0..=40.0)
                        .suffix(" px")
                        .prefix("Допуск "),
                );
                ui.separator();
                let z = ui.label("Высота плоскости, мм");
                let height = ui
                    .add_enabled(
                        self.engine.workplane.is_horizontal(),
                        egui::TextEdit::singleline(&mut self.tools.workplane).desired_width(60.),
                    )
                    .labelled_by(z.id)
                    .on_disabled_hover_text("Наклонную плоскость задайте по трём точкам");
                if height.changed() {
                    self.sync_workplane_elevation();
                }
            });
        });
    }

    fn side(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        egui::Panel::right("side strip")
            .exact_size(40.)
            .resizable(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("side strip scroll")
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            for (panel, icon, cmd) in [
                                (
                                    SidePanel::Properties,
                                    Icon::Properties,
                                    Cmd::PanelProperties,
                                ),
                                (SidePanel::Edit, Icon::Move, Cmd::PanelEdit),
                                (SidePanel::Detailing, Icon::Bolt, Cmd::PanelDetailing),
                                (
                                    SidePanel::Connections,
                                    Icon::Component,
                                    Cmd::PanelConnections,
                                ),
                                (SidePanel::Clash, Icon::Clash, Cmd::PanelClash),
                                (SidePanel::Tree, Icon::Layers, Cmd::PanelModelTree),
                                (SidePanel::Views, Icon::View3d, Cmd::PanelViews),
                            ] {
                                let open =
                                    self.mode == Mode::Model && self.side_panel == Some(panel);
                                let response = icons::button(
                                    ui,
                                    icon,
                                    20.,
                                    None,
                                    panel.title(),
                                    &tooltip(cmd),
                                    true,
                                    open,
                                );
                                // F6: an open pane takes the focus on its first field
                                // (below); a closed one leaves it on its strip button.
                                if panel == SidePanel::Properties
                                    && self.focus_target == Some(FocusArea::SidePane)
                                    && !(self.mode == Mode::Model && self.side_panel.is_some())
                                {
                                    self.focus_target = None;
                                    response.request_focus();
                                }
                                if response.clicked() {
                                    self.run(cmd, requests);
                                }
                            }
                            ui.separator();
                            for (mode, icon, cmd) in [
                                (Mode::Drawings, Icon::Drawing, Cmd::ModeDrawings),
                                (Mode::Reports, Icon::Report, Cmd::ModeReports),
                            ] {
                                if icons::button(
                                    ui,
                                    icon,
                                    20.,
                                    None,
                                    commands::spec(cmd).label,
                                    &tooltip(cmd),
                                    true,
                                    self.mode == mode,
                                )
                                .clicked()
                                {
                                    self.mode = if self.mode == mode { Mode::Model } else { mode };
                                }
                            }
                        });
                    });
            });
        let open = match self.mode {
            Mode::Model => self.side_panel.is_some(),
            _ => true,
        };
        if !open {
            return;
        }
        let max_width =
            if self.mode == Mode::Model && self.side_panel == Some(SidePanel::Properties) {
                (ui.available_width() * 0.4).clamp(280., 480.)
            } else {
                f32::INFINITY
            };
        egui::Panel::right("model tools")
            .default_size(330.0)
            .min_size(280.)
            .max_size(max_width)
            .frame(egui::Frame::side_top_panel(ui.style()).fill(ui.visuals().window_fill))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let has_selection = self.selection_common().is_some();
                        let has_axes = {
                            let project = self.editor.document.project();
                            self.editor
                                .selected
                                .iter()
                                .any(|id| project.axes.contains_key(id))
                        };
                        let has_levels = {
                            let project = self.editor.document.project();
                            self.editor
                                .selected
                                .iter()
                                .any(|id| project.levels.contains_key(id))
                        };
                        let has_welds = {
                            let project = self.editor.document.project();
                            self.editor.selected.iter().any(|id| {
                                matches!(
                                    project.details.get(id).map(|d| &d.kind),
                                    Some(open_bim_model::DetailKind::Weld { .. })
                                )
                            })
                        };
                        ui.add_enabled_ui(!self.busy(), |ui| match self.mode {
                            Mode::Drawings => self.drawings.show(ui, &mut self.editor),
                            Mode::Reports => {
                                if let Some(cmd) = self.reports.show_panel(ui, &mut self.editor) {
                                    self.run(cmd, requests);
                                }
                            }
                            Mode::Model => match self.side_panel {
                                Some(SidePanel::Properties) if self.tool_pane_active() => {
                                    self.tool_pane(ui)
                                }
                                Some(SidePanel::Tree) => self.tree_panel(ui),
                                Some(SidePanel::Views) => self.views_panel(ui, requests),
                                Some(SidePanel::Properties) if self.editor.active => {
                                    self.draft_pane(ui, requests)
                                }
                                Some(SidePanel::Properties)
                                    if self.references.selected.is_some() =>
                                {
                                    self.references.properties(ui);
                                }
                                Some(SidePanel::Properties) if has_selection => {
                                    self.selection_pane(ui, requests)
                                }
                                Some(SidePanel::Properties) if has_welds => {
                                    self.weld_pane(ui, requests)
                                }
                                Some(SidePanel::Properties) if has_axes => {
                                    self.axis_pane(ui, requests)
                                }
                                Some(SidePanel::Properties) if has_levels => {
                                    self.level_pane(ui, requests)
                                }
                                Some(panel) => {
                                    if panel == SidePanel::Properties {
                                        self.object_type(ui, requests);
                                    }
                                    self.tools.panel = match panel {
                                        SidePanel::Edit => ToolsPanel::Edit,
                                        SidePanel::Detailing => ToolsPanel::Detailing,
                                        SidePanel::Connections => ToolsPanel::Connections,
                                        SidePanel::Clash => ToolsPanel::Clash,
                                        _ => ToolsPanel::Properties,
                                    };
                                    if let Some(a) = self.tools.show(ui, &mut self.editor) {
                                        requests.push(Request::Action(a));
                                    }
                                }
                                None => {}
                            },
                        });
                    });
                if self.focus_target == Some(FocusArea::SidePane) {
                    self.focus_target = None;
                    let (layer, area) = (ui.layer_id(), ui.max_rect());
                    let first = ui.ctx().viewport(|v| {
                        v.this_pass
                            .widgets
                            .get_layer(layer)
                            .find(|w| {
                                w.enabled && w.sense.is_focusable() && area.contains_rect(w.rect)
                            })
                            .map(|w| w.id)
                    });
                    if let Some(id) = first {
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                }
            });
    }

    /// Property pane of selected grid lines: name (ГОСТ letters), end points,
    /// the whole grid dialog and delete.
    fn axis_pane(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let project = self.editor.document.project();
        let axes: Vec<&open_bim_model::GridAxis> = self
            .editor
            .selected
            .iter()
            .filter_map(|id| project.axes.get(id))
            .collect();
        if pane_header(ui, "Прямоугольная сетка", axes.len()) {
            self.side_panel = None;
        }
        // The whole grid, read again whenever the model changes.
        let revision = project.revision;
        if self.grid_pane.as_ref().is_none_or(|(r, _)| *r != revision)
            && let Some(spec) = crate::interaction::grid_edit::spec_from_project(project)
        {
            self.grid_pane = Some((revision, spec));
            self.grid_settings = project.grid.clone();
        }
        if let Some((_, spec)) = &mut self.grid_pane {
            super::grid_pane::sections(ui, spec, &mut self.grid_settings);
            if ui.button("Изменить").clicked() {
                match super::grid_change(project, spec, &self.grid_settings) {
                    Ok(commands) => requests.push(Request::Action(Action::Commit(
                        "Изменить: сетка".into(),
                        commands,
                    ))),
                    Err(e) => self.tools.message = Some(e),
                }
            }
        }
        if axes.len() == 1 {
            let axis = axes[0].clone();
            if self.axis_buffer.as_ref().is_none_or(|b| b.id != axis.id) {
                self.axis_buffer = Some(axis.clone());
            }
            let buffer = self.axis_buffer.as_mut().expect("filled above");
            egui::Grid::new("axis fields")
                .num_columns(4)
                .show(ui, |ui| {
                    let l = ui.label("Обозначение");
                    ui.text_edit_singleline(&mut buffer.name).labelled_by(l.id);
                    ui.end_row();
                    for (label, p) in [
                        ("Начало, мм", &mut buffer.start),
                        ("Конец, мм", &mut buffer.end),
                    ] {
                        ui.label(label);
                        for (k, axis_name) in ["X", "Y", "Z"].iter().enumerate() {
                            ui.add(
                                egui::DragValue::new(&mut p.0[k])
                                    .speed(10.)
                                    .prefix(format!("{axis_name} ")),
                            );
                        }
                        ui.end_row();
                    }
                });
            if ui.button("Изменить линию").clicked() {
                let edited = buffer.clone();
                match crate::interaction::grid_edit::validate_axis_name(&edited.name) {
                    Ok(()) if edited != axis => requests.push(Request::Action(Action::Commit(
                        format!("Изменить ось {}", edited.name),
                        vec![open_bim_commands::Command::ReplaceAxis { axis: edited }],
                    ))),
                    Ok(()) => self.tools.message = Some("Нет изменений".into()),
                    Err(e) => self.tools.message = Some(e),
                }
            }
        } else {
            ui.label(
                axes.iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        ui.horizontal(|ui| {
            if ui.button(commands::caption(Cmd::GridDialog)).clicked() {
                self.run(Cmd::GridDialog, requests);
            }
            if ui.button(commands::caption(Cmd::DeleteSelected)).clicked() {
                self.run(Cmd::DeleteSelected, requests);
            }
        });
        if let Some(m) = &self.tools.message {
            ui.label(m.clone());
        }
    }

    /// «Фаски углов» fields; true when «Срезать углы» is pressed.
    fn corner_editor(&mut self, ui: &mut egui::Ui) -> bool {
        use crate::interaction::corners::CornerKind;
        let f = &mut self.corners;
        egui::Grid::new("corner grid")
            .num_columns(2)
            .show(ui, |ui| {
                let l = ui.label("Тип");
                egui::ComboBox::new("corner kind", "")
                    .selected_text(f.kind.label())
                    .show_ui(ui, |ui| {
                        for k in CornerKind::ALL {
                            ui.selectable_value(&mut f.kind, k, k.label());
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                let l = ui.label("Углы");
                ui.add(egui::TextEdit::singleline(&mut f.corners).desired_width(90.))
                    .labelled_by(l.id)
                    .on_hover_text("«все» или номера точек контура: 1 3");
                ui.end_row();
                if f.kind == CornerKind::Line {
                    let l = ui.label("Катет X, мм");
                    ui.add(egui::TextEdit::singleline(&mut f.x).desired_width(60.))
                        .labelled_by(l.id)
                        .on_hover_text("Вдоль стороны к предыдущей точке");
                    ui.end_row();
                    let l = ui.label("Катет Y, мм");
                    ui.add(egui::TextEdit::singleline(&mut f.y).desired_width(60.))
                        .labelled_by(l.id)
                        .on_hover_text("Вдоль стороны к следующей точке");
                } else {
                    let l = ui.label("Радиус, мм");
                    ui.add(egui::TextEdit::singleline(&mut f.x).desired_width(60.))
                        .labelled_by(l.id);
                }
                ui.end_row();
            });
        ui.button("Срезать углы").clicked()
    }

    fn tool_pane_active(&self) -> bool {
        use crate::interaction::trim::TrimTool;
        self.detail.tool.is_some()
            || matches!(
                self.trim.tool,
                Some(
                    TrimTool::Gusset
                        | TrimTool::Stiffener
                        | TrimTool::PointsOnLine
                        | TrimTool::EdgeChamfer
                        | TrimTool::Opening
                        | TrimTool::Recess
                )
            )
    }

    /// Properties of the running bolt, weld, gusset or stiffener command
    /// (like opening the command's dialog) with its steps.
    fn tool_pane(&mut self, ui: &mut egui::Ui) {
        use crate::interaction::tools::DetailTool;
        use crate::interaction::trim::TrimTool;
        let (title, steps): (&str, &[&str]) = match (self.detail.tool, self.trim.tool) {
            (Some(DetailTool::Bolt), _) => (
                "Свойства болтов",
                &[
                    "1. Щёлкните основную деталь, затем присоединяемые",
                    "2. Enter или средняя кнопка — детали выбраны",
                    "3. Укажите начало группы (первый болт)",
                    "4. Укажите направление ряда X — болты видны заранее",
                ],
            ),
            (Some(DetailTool::WeldPolygon), _) => (
                "Свойства шва",
                &[
                    "1. Щёлкните деталь, к которой приваривают",
                    "2. Щёлкните привариваемую деталь",
                    "3. Укажите точки шва по кромке",
                    "4. Enter или средняя кнопка — шов создан",
                ],
            ),
            (Some(DetailTool::WeldOnPart), _) => (
                "Свойства шва",
                &[
                    "1. Щёлкните деталь, на которой делается шов",
                    "2. Укажите точки шва",
                    "3. Enter или средняя кнопка — шов создан",
                ],
            ),
            (Some(DetailTool::Weld), _) => (
                "Свойства шва",
                &[
                    "1. Щёлкните деталь, к которой приваривают",
                    "2. Щёлкните привариваемую деталь — шов создан",
                    "Заводской шов объединяет детали в сборку",
                ],
            ),
            (_, Some(TrimTool::EdgeChamfer)) => (
                "Фаска кромки",
                &[
                    "Скос вдоль всей кромки: у угла сечения — по двум граням,",
                    "у торца — катет a по торцу и b вдоль детали.",
                    "1. Щёлкните деталь, 2. начало кромки, 3. её конец",
                ],
            ),
            (_, Some(TrimTool::Opening)) => (
                "Проём",
                &[
                    "Сквозной проём в перекрытии, плите или стене",
                    "поперёк её толщины по контуру на грани.",
                    "1. Щёлкните деталь, 2. укажите вершины контура,",
                    "3. Enter или средняя кнопка — проём готов",
                ],
            ),
            (_, Some(TrimTool::Recess)) => (
                "Ниша",
                &[
                    "Углубление на заданную глубину с той грани,",
                    "у которой указан контур.",
                    "1. Щёлкните деталь, 2. укажите вершины контура,",
                    "3. Enter или средняя кнопка — ниша готова",
                ],
            ),
            (_, Some(TrimTool::PointsOnLine)) => (
                "Точки на линии",
                &[
                    "Точки в концах отрезка и делящие его на равные части.",
                    "1. Укажите начало, 2. конец отрезка",
                ],
            ),
            (_, Some(TrimTool::Gusset)) => (
                "Косынка",
                &[
                    "Пластина в углу между двумя деталями: края на их гранях,",
                    "катеты вдоль деталей, угол срезан фаской.",
                    "1. Щёлкните первую деталь угла, 2. вторую",
                ],
            ),
            _ => (
                "Ребро жёсткости",
                &[
                    "Пластина поперёк двутавра между полками,",
                    "со срезами углов у стенки.",
                    "1. Щёлкните балку, 2. укажите место со стороны стенки",
                ],
            ),
        };
        ui.heading(title);
        for s in steps {
            ui.label(*s);
        }
        ui.separator();
        if self.detail.tool == Some(DetailTool::Bolt) {
            use crate::tools::property_files::{self as files, FileKind, FileRequest};
            let dir = files::folder(&self.tools.path);
            if let Some(request) = self.tools.files.row(ui, &dir, FileKind::Bolt) {
                self.tools.message = Some(match request {
                    FileRequest::Load(name) => match files::load(&dir, FileKind::Bolt, &name) {
                        Ok(values) => {
                            files::apply_to_bolts(&mut self.tools.detailing, &values);
                            files::loaded_message(&name, &[])
                        }
                        Err(e) => e,
                    },
                    FileRequest::Save(name) => {
                        match files::save(&dir, &name, &files::from_bolts(&self.tools.detailing)) {
                            Ok(path) => format!("Свойства сохранены: {}", path.display()),
                            Err(e) => e,
                        }
                    }
                });
            }
            ui.separator();
        }
        let d = &mut self.tools.detailing;
        match (self.detail.tool, self.trim.tool) {
            (Some(DetailTool::Bolt), _) => d.bolt_fields(ui),
            (Some(DetailTool::Weld | DetailTool::WeldPolygon | DetailTool::WeldOnPart), _) => {
                d.weld_fields(ui)
            }
            (_, Some(TrimTool::EdgeChamfer)) => {
                egui::Grid::new("edge chamfer fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (caption, k) in [("Катет a, мм", 0), ("Катет b, мм (пусто = a)", 1)]
                        {
                            let l = ui.label(caption);
                            ui.text_edit_singleline(&mut d.edge_chamfer[k])
                                .labelled_by(l.id);
                            ui.end_row();
                        }
                    });
            }
            (_, Some(TrimTool::Recess)) => {
                ui.horizontal(|ui| {
                    let l = ui.label("Глубина ниши, мм");
                    ui.text_edit_singleline(&mut d.recess_depth)
                        .labelled_by(l.id);
                });
            }
            (_, Some(TrimTool::Opening)) => {}
            (_, Some(TrimTool::PointsOnLine)) => {
                ui.horizontal(|ui| {
                    let l = ui.label("Число частей");
                    ui.text_edit_singleline(&mut d.point_divisions)
                        .labelled_by(l.id);
                });
            }
            (_, Some(TrimTool::Gusset)) => {
                egui::Grid::new("gusset fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (caption, value) in [
                            ("Толщина, мм", &mut self.editor.draft.thickness),
                            ("Катет, мм", &mut d.gusset_leg),
                            ("Фаска угла, мм", &mut d.gusset_chamfer),
                        ] {
                            let l = ui.label(caption);
                            ui.text_edit_singleline(value).labelled_by(l.id);
                            ui.end_row();
                        }
                    });
            }
            _ => {
                egui::Grid::new("stiffener fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (caption, value) in [
                            ("Толщина, мм", &mut self.editor.draft.thickness),
                            ("Срез угла у стенки, мм", &mut d.stiffener_snip),
                        ] {
                            let l = ui.label(caption);
                            ui.text_edit_singleline(value).labelled_by(l.id);
                            ui.end_row();
                        }
                    });
            }
        }
        if let Some(m) = &self.tools.message {
            ui.separator();
            ui.label(m.clone());
        }
    }

    /// Property pane of selected welds: the fields of the weld command filled
    /// from the first weld; «Изменить» gives all of them these properties.
    fn weld_pane(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let project = self.editor.document.project();
        let welds: Vec<open_bim_model::Detail> = self
            .editor
            .selected
            .iter()
            .filter_map(|id| project.details.get(id))
            .filter(|d| matches!(d.kind, open_bim_model::DetailKind::Weld { .. }))
            .cloned()
            .collect();
        pane_header(ui, "Сварной шов", welds.len());
        let Some(first) = welds.first() else {
            return;
        };
        if self.weld_buffer != Some(first.id) {
            self.tools.detailing.load_weld(&first.kind);
            self.weld_buffer = Some(first.id);
        }
        if welds.len() == 1 {
            if let Some(n) = project.numbering.get(&first.id) {
                ui.label(format!("Шов № {n}"));
            }
            if let Some((length, welded)) = first.kind.weld_lengths() {
                ui.label(if (length - welded).abs() > 0.05 {
                    format!("Длина {length:.0} мм, проварено {welded:.0} мм")
                } else {
                    format!("Длина {length:.0} мм")
                });
            }
        }
        ui.separator();
        self.tools.detailing.weld_fields(ui);
        ui.separator();
        if ui.button("Изменить").clicked() {
            let commands: Result<Vec<_>, String> = welds
                .iter()
                .filter_map(|w| match self.tools.detailing.apply_weld(&w.kind) {
                    Ok(kind) if kind == w.kind => None,
                    Ok(kind) => Some(Ok(open_bim_commands::Command::ReplaceDetail {
                        detail: open_bim_model::Detail { id: w.id, kind },
                    })),
                    Err(e) => Some(Err(e)),
                })
                .collect();
            match commands {
                Ok(c) if c.is_empty() => self.tools.message = Some("Нет изменений".into()),
                Ok(c) => {
                    let n = c.len();
                    requests.push(Request::Action(Action::Commit(
                        format!("Изменить швы ({n})"),
                        c,
                    )));
                    self.weld_buffer = None;
                }
                Err(e) => self.tools.message = Some(e),
            }
        }
        if let Some(m) = &self.tools.message {
            ui.label(m.clone());
        }
    }

    /// Property pane of a selected level: name and elevation mark; a new mark
    /// renames a level that was named by its mark (ГОСТ Р 21.101, 5.4.3).
    fn level_pane(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        use open_bim_model::numbering_rules::{level_mark, parse_level_mark};
        let project = self.editor.document.project();
        let levels: Vec<&open_bim_model::Level> = self
            .editor
            .selected
            .iter()
            .filter_map(|id| project.levels.get(id))
            .collect();
        if pane_header(ui, "Уровень", levels.len()) {
            self.side_panel = None;
        }
        if levels.len() == 1 {
            let level = levels[0].clone();
            if self.level_buffer.as_ref().is_none_or(|b| b.0 != level.id) {
                self.level_buffer =
                    Some((level.id, level.name.clone(), level_mark(level.elevation_mm)));
            }
            let (_, name, mark) = self.level_buffer.as_mut().expect("filled above");
            egui::Grid::new("level fields")
                .num_columns(2)
                .show(ui, |ui| {
                    let l = ui.label("Имя");
                    ui.text_edit_singleline(name).labelled_by(l.id);
                    ui.end_row();
                    let l = ui.label("Отметка, м");
                    ui.add(egui::TextEdit::singleline(mark).id(egui::Id::new("level mark")))
                        .labelled_by(l.id)
                        .on_hover_text("Например «+4,200» или «-2,800»");
                    ui.end_row();
                });
            if ui.button("Изменить").clicked() {
                match parse_level_mark(mark) {
                    Some(z) => {
                        let mut edited = level.clone();
                        edited.elevation_mm = z;
                        edited.name = if name.trim() == level_mark(level.elevation_mm) {
                            level_mark(z)
                        } else {
                            name.trim().to_string()
                        };
                        if edited.name.is_empty() {
                            self.tools.message = Some("Имя уровня не может быть пустым".into());
                        } else if edited == level {
                            self.tools.message = Some("Нет изменений".into());
                        } else {
                            // ReplaceLevel moves the bound column ends in the same step.
                            requests.push(Request::Action(Action::Commit(
                                format!("Изменить уровень {}", edited.name),
                                vec![open_bim_commands::Command::ReplaceLevel {
                                    level: edited.clone(),
                                }],
                            )));
                            self.level_buffer = None;
                        }
                    }
                    None => self.tools.message = Some(format!("Отметка «{mark}»: число в метрах")),
                }
            }
        } else {
            ui.label(
                levels
                    .iter()
                    .map(|l| l.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        ui.horizontal(|ui| {
            if ui.button(commands::caption(Cmd::GridDialog)).clicked() {
                self.run(Cmd::GridDialog, requests);
            }
            if ui.button(commands::caption(Cmd::DeleteSelected)).clicked() {
                self.run(Cmd::DeleteSelected, requests);
            }
        });
        if let Some(m) = &self.tools.message {
            ui.label(m.clone());
        }
    }

    /// Contextual toolbar next to the pointer after a selecting click:
    /// profile and material apply at once; «Свойства…» opens the pane.
    fn contextual_toolbar(&mut self, ctx: &egui::Context, requests: &mut Vec<Request>) {
        use super::property_pane::{Changes, VARIES, modify};
        let Some(at) = self.context_at.filter(|_| {
            self.contextual
                && self.mode == Mode::Model
                && !self.picking()
                && self.delete_confirm.is_none()
        }) else {
            return;
        };
        let Some(c) = self.selection_common() else {
            return;
        };
        let project = self.editor.document.project();
        let mut change = Changes::default();
        let mut open_pane = false;
        egui::Area::new(egui::Id::new("contextual toolbar"))
            .fixed_pos(at + egui::vec2(18., 18.))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!(
                            "{} ({})",
                            c.kind.value().map(String::as_str).unwrap_or("Детали"),
                            c.parts.len()
                        ));
                        if let Some(profile) = &c.profile {
                            let shown = profile
                                .value()
                                .and_then(|id| project.profiles.get(id))
                                .map_or(VARIES, |p| p.name.as_str());
                            match super::profile_dialog::profile_field(
                                ui,
                                "ctx",
                                project,
                                profile.value().copied(),
                                shown,
                                "Профиль выбранных",
                                120.,
                            ) {
                                Some(super::catalog_picker::Pick::Project(id)) => {
                                    change.profile = Some(id)
                                }
                                Some(super::catalog_picker::Pick::New(p)) => {
                                    change.profile = Some(p.id);
                                    change.new_profile = Some(p);
                                }
                                None => {}
                            }
                        }
                        let shown = c
                            .material
                            .value()
                            .and_then(|id| project.materials.get(id))
                            .map_or(VARIES, |m| m.name.as_str());
                        egui::ComboBox::new("ctx material", "")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                match super::catalog_picker::material_menu(
                                    ui,
                                    project,
                                    c.material.value().copied(),
                                ) {
                                    Some(super::catalog_picker::Pick::Project(id)) => {
                                        change.material = Some(id)
                                    }
                                    Some(super::catalog_picker::Pick::New(m)) => {
                                        change.material = Some(m.id);
                                        change.new_material = Some(m);
                                    }
                                    None => {}
                                }
                            })
                            .response
                            .widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::ComboBox,
                                    true,
                                    "Материал выбранных",
                                )
                            });
                        open_pane = ui.button("Свойства…").clicked();
                    });
                });
            });
        if change != Changes::default() {
            match modify(project, &c.parts, &change) {
                Ok(commands) => requests.push(Request::Action(Action::Commit(
                    "Изменить свойства".into(),
                    commands,
                ))),
                Err(e) => self.tools.message = Some(e),
            }
            self.pane.source.clear();
        }
        if open_pane {
            self.side_panel = Some(SidePanel::Properties);
            self.context_at = None;
        }
    }

    /// Pane of the running create command: the part's properties in the
    /// same sections as the pane of a selected part.
    fn draft_pane(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let kind = self.editor.draft.kind;
        let help = crate::interaction::workflow::create_help(kind);
        if pane_title(ui, &object_title(kind.label()), Some(help)) {
            self.side_panel = None;
        }
        if let Some(action) = self.tools.draft(ui, &mut self.editor) {
            requests.push(Request::Action(action));
        }
    }

    /// Property pane with nothing selected: the object type list starts
    /// a create command; the tool's default properties follow.
    fn object_type(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let tools = [
            (Cmd::GridDialog, "Сетка"),
            (Cmd::ToolAxis, "Ось"),
            (Cmd::ToolColumn, "Колонна"),
            (Cmd::ToolBeam, "Балка"),
            (Cmd::ToolTwin, "Сдвоенный профиль"),
            (Cmd::ToolPlate, "Контурная пластина"),
            (Cmd::ToolGusset, "Косынка"),
            (Cmd::ToolStiffener, "Ребро жёсткости"),
            (Cmd::ToolBolt, "Болт"),
            (Cmd::ToolWeld, "Сварной шов"),
            (Cmd::ToolWeldPolygon, "Шов по ломаной"),
            (Cmd::ToolWeldOnPart, "Шов на детали"),
            (Cmd::ConcreteColumn, "Колонна ЖБ"),
            (Cmd::ConcreteBeam, "Балка ЖБ"),
            (Cmd::ConcretePanel, "Панель"),
            (Cmd::ConcreteSlab, "Перекрытие"),
            (Cmd::ConcreteFooting, "Фундамент"),
            (Cmd::ConcreteStripFooting, "Ленточный фундамент"),
            (Cmd::ConcreteRaft, "Фундаментная плита"),
        ];
        let current = self
            .engine
            .tool
            .map(|k| k.label())
            .unwrap_or("Выберите тип объекта");
        let mut chosen = None;
        let title = match self.editor.selected.len() {
            0 => "Нет выбранных объектов".to_string(),
            n => format!("Объекты ({n} выбрано)"),
        };
        let help = "Выберите объект в модели или тип объекта для создания";
        if pane_title(ui, &title, Some(help)) {
            self.side_panel = None;
        }
        let guide = crate::interaction::workflow::stage(self.editor.document.project()).guide();
        ui.label(egui::RichText::new(guide.heading).strong());
        ui.small(guide.detail);
        let go = ui
            .button(guide.action)
            .on_hover_text("Та же команда, что на ленте «МЕТАЛЛ», по порядку каркаса")
            .clicked();
        if go {
            self.run(next_cmd(guide.next), requests);
        }
        ui.separator();
        egui::ComboBox::new("object type", "Тип объекта")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (cmd, label) in tools {
                    if ui.selectable_label(false, label).clicked() {
                        chosen = Some(cmd);
                    }
                }
            })
            .response
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Тип объекта")
            });
        if let Some(cmd) = chosen {
            self.run(cmd, requests);
        }
    }

    /// Common properties of the selection, recomputed only when the model
    /// revision or the selection changes.
    pub fn selection_common(&mut self) -> Option<Arc<super::property_pane::Common>> {
        use super::property_pane::{cache_key, common};
        let project = self.editor.document.project();
        let key = cache_key(project, &self.editor.selected);
        match &self.pane.cache {
            Some((k, c)) if *k == key => c.clone(),
            _ => {
                let c = common(project, &self.editor.selected).map(Arc::new);
                self.pane.cache = Some((key, c.clone()));
                c
            }
        }
    }

    /// Property file row of the selection pane: «Загрузить» fills the fields
    /// (applied by «Изменить»), «Сохранить как» stores one selected part.
    /// A column bound to levels shows them.
    fn selection_files(
        &mut self,
        ui: &mut egui::Ui,
        kind: crate::tools::property_files::FileKind,
        parts: &[open_bim_model::ObjectId],
    ) {
        use crate::tools::property_files::{self as files, FileRequest};
        let dir = files::folder(&self.tools.path);
        if let Some(request) = self.tools.files.row(ui, &dir, kind) {
            let project = self.editor.document.project();
            let saved = match parts {
                [id] => project
                    .elements
                    .get(id)
                    .and_then(|e| files::from_element(project, e)),
                _ => None,
            };
            self.tools.message = Some(match request {
                FileRequest::Load(name) => match files::load(&dir, kind, &name)
                    .and_then(|v| files::import_catalogue(&mut self.editor, &v).map(|()| v))
                {
                    Ok(values) => {
                        let project = self.editor.document.project();
                        let warnings = self.pane.apply_file(project, &values);
                        format!(
                            "{} — нажмите «Изменить»",
                            files::loaded_message(&name, &warnings)
                        )
                    }
                    Err(e) => e,
                },
                FileRequest::Save(name) => match (parts, saved) {
                    (_, Some(values)) => match files::save(&dir, &name, &values) {
                        Ok(path) => format!("Свойства сохранены: {}", path.display()),
                        Err(e) => e,
                    },
                    ([_], None) => "Сохраняются свойства балки или колонны".into(),
                    _ => "Для «Сохранить как» выберите одну деталь".into(),
                },
            });
        }
        ui.separator();
    }

    fn apply_type_action(
        &mut self,
        action: super::property_pane::TypeAction,
        c: &super::property_pane::Common,
        requests: &mut Vec<Request>,
    ) {
        use super::property_pane::TypeAction;
        use open_bim_commands::Command;
        use open_bim_model::{
            ElementShape, MemberType, PropertyValue, member_type::NUMBERING_PREFIX,
        };
        let project = self.editor.document.project();
        match action {
            TypeAction::Assign(type_id) => {
                let commands: Vec<_> = c
                    .parts
                    .iter()
                    .map(|part| Command::SetMemberUse {
                        part: *part,
                        type_id,
                        overrides: Default::default(),
                        apply: type_id.is_some(),
                    })
                    .collect();
                requests.push(Request::Action(Action::Commit(
                    "Типоразмер".into(),
                    commands,
                )));
            }
            TypeAction::Create => {
                let Some(part) = c.parts.first().copied() else {
                    return;
                };
                let Some(element) = project.elements.get(&part) else {
                    return;
                };
                let ElementShape::Member {
                    member_kind,
                    profile,
                    position,
                    ..
                } = &element.shape
                else {
                    return;
                };
                let profile_name = project
                    .profiles
                    .get(profile)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Тип".into());
                let mut name = profile_name.clone();
                let mut n = 2;
                while project.member_types.types.values().any(|t| t.name == name) {
                    name = format!("{profile_name} {n}");
                    n += 1;
                }
                let class = match element.properties.get("class") {
                    Some(PropertyValue::Text(t)) => t.clone(),
                    _ => String::new(),
                };
                let prefix = match element.properties.get(NUMBERING_PREFIX) {
                    Some(PropertyValue::Text(t)) => t.clone(),
                    _ => String::new(),
                };
                let id = open_bim_model::ObjectId(project.next_id);
                let member_type = MemberType {
                    id,
                    name,
                    kind: *member_kind,
                    profile: *profile,
                    material: element.material,
                    class,
                    prefix,
                    position: *position,
                };
                requests.push(Request::Action(Action::Commit(
                    format!("Типоразмер {}", member_type.name),
                    vec![
                        Command::DefineMemberType { member_type },
                        Command::SetMemberUse {
                            part,
                            type_id: Some(id),
                            overrides: Default::default(),
                            apply: false,
                        },
                    ],
                )));
            }
            TypeAction::SelectAll => {
                let Some(super::property_pane::Shared::Same(Some(id))) =
                    c.member_type.as_ref().map(|t| &t.type_id)
                else {
                    return;
                };
                let id = *id;
                self.editor.selected = project
                    .member_types
                    .uses
                    .iter()
                    .filter(|u| u.type_id == id)
                    .map(|u| u.part)
                    .collect();
            }
            TypeAction::Similar => self.create_similar(),
        }
        self.pane.source.clear();
    }

    /// Arm the same tool as the selected part, with its type and overrides.
    fn create_similar(&mut self) {
        use open_bim_model::{
            ElementShape, MemberKind, PropertyValue, member_type::NUMBERING_PREFIX,
        };
        let Some(id) = self.editor.selected.iter().next().copied() else {
            return;
        };
        let project = self.editor.document.project().clone();
        let Some(element) = project.elements.get(&id).cloned() else {
            return;
        };
        let ElementShape::Member {
            member_kind,
            profile,
            position,
            ..
        } = &element.shape
        else {
            self.tools.message = Some("Создать подобный — для балки или колонны".into());
            return;
        };
        let cmd = if *member_kind == MemberKind::Column {
            Cmd::ToolColumn
        } else {
            Cmd::ToolBeam
        };
        self.execute(cmd);
        self.editor.draft.profile = *profile;
        self.editor.draft.material = element.material;
        self.editor.draft.position = *position;
        self.editor.draft.name = element.name.clone();
        self.editor.draft.class = match element.properties.get("class") {
            Some(PropertyValue::Text(t)) => t.clone(),
            _ => String::new(),
        };
        self.editor.draft.numbering_prefix = match element.properties.get(NUMBERING_PREFIX) {
            Some(PropertyValue::Text(t)) => t.clone(),
            _ => String::new(),
        };
        if let Some(usage) = project.member_types.use_of(id) {
            self.editor.draft.member_type = Some(usage.type_id);
            self.editor.draft.type_overrides = usage.overrides.clone();
        } else {
            self.editor.draft.member_type = None;
            self.editor.draft.type_overrides.clear();
        }
        if *member_kind == MemberKind::Column {
            let end = |which| {
                project
                    .level_ends
                    .get(id, which)
                    .map(|b| (b.level, super::property_pane::number_text(b.offset_mm)))
            };
            if let Some((level, offset)) = end(open_bim_model::MemberEnd::Bottom) {
                self.editor.draft.bottom_level = Some(level);
                self.editor.draft.bottom = offset;
            }
            if let Some((level, offset)) = end(open_bim_model::MemberEnd::Top) {
                self.editor.draft.top_level = Some(level);
                self.editor.draft.top = offset;
            }
        }
        self.tools.message = Some(format!("Создать подобный: {}", element.name));
    }

    /// Up to three recipes for the selected pair. A click inserts one.
    fn pair_suggestions(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let ids: Vec<_> = self.editor.selected.iter().copied().collect();
        if ids.len() != 2 {
            self.suggest_preview.clear();
            return;
        }
        let project = self.editor.document.project();
        let ideas = open_bim_connections::suggest::suggest(project, ids[0], ids[1]);
        if ideas.is_empty() {
            self.suggest_preview.clear();
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new("Узлы для пары").strong());
        let mut chosen = None;
        let mut hovered = None;
        for (i, idea) in ideas.iter().enumerate() {
            let response = ui.button(&idea.name);
            if response.hovered() {
                hovered = Some(i);
            }
            if response.clicked() {
                chosen = Some(i);
            }
        }
        if let Some(i) = hovered.or(chosen) {
            self.suggest_preview = joint_preview(project, &ideas[i]);
        }
        let Some(i) = chosen else {
            return;
        };
        let idea = &ideas[i];
        let catalog = super::components::catalog();
        let Some(component) = catalog.iter().find(|c| c.name == idea.name) else {
            self.tools.message = Some(format!("В каталоге нет «{}»", idea.name));
            return;
        };
        match super::components::connection(
            project,
            component,
            &self.tools.connection.template,
            idea.primary,
            Some(idea.secondary),
        ) {
            Ok(mut commands) => {
                if let open_bim_commands::Command::CreateConnection { connection } =
                    commands.first_mut().unwrap()
                    && let Some(fitted) =
                        open_bim_connections::by_profile::fit_to_profile(project, connection)
                {
                    connection.template = fitted;
                }
                requests.push(Request::Action(Action::Commit(
                    format!("Узел: {}", idea.name),
                    commands,
                )));
            }
            Err(e) => self.tools.message = Some(e),
        }
    }

    /// Common properties of the selected parts; «Изменить» applies the edits.
    fn selection_pane(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        use super::property_pane::{VARIES, modify};
        let Some(c) = self.selection_common() else {
            return;
        };
        self.pane.sync(&c);
        let kind = c.kind.value().cloned().unwrap_or_else(|| "Детали".into());
        if pane_header(ui, &object_title(&kind), c.parts.len()) {
            self.side_panel = None;
        }
        if let Some(shared) = &c.member_type {
            let project = self.editor.document.project();
            if let Some(action) = super::property_pane::type_header(ui, project, shared) {
                self.apply_type_action(action, &c, requests);
                return;
            }
        }
        self.pair_suggestions(ui, requests);
        ui.small(crate::interaction::workflow::selection_note(c.parts.len()));
        // Search narrows the sections to those holding a matching property;
        // «Показать меньше свойств» keeps the main ones only.
        let search = ui
            .add(
                egui::TextEdit::singleline(&mut self.property_search)
                    .hint_text("Поиск свойства")
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("Показывать только разделы со свойством, имя которого содержит текст");
        search.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Поиск свойства")
        });
        let query = self.property_search.trim().to_lowercase();
        let fewer = self.fewer_properties;
        let shows = |main: bool, fields: &[&str]| {
            (main || !fewer)
                && (query.is_empty() || fields.iter().any(|f| f.to_lowercase().contains(&query)))
        };
        let file_kind = match kind.as_str() {
            "Балка" => Some(crate::tools::property_files::FileKind::Beam),
            "Колонна" => Some(crate::tools::property_files::FileKind::Column),
            _ => None,
        };
        if let Some(file_kind) = file_kind {
            self.selection_files(ui, file_kind, &c.parts);
        }
        if c.levels.is_some() {
            let project = self.editor.document.project();
            super::property_pane::column_level_grid(ui, project, &mut self.pane);
        }
        let project = self.editor.document.project();
        let mut apply_length = false;
        let general = [
            "Общие",
            "Имя",
            "Профиль",
            "Материал",
            "Класс",
            "Длина",
            "Изменять",
            "Размер",
        ];
        if shows(true, &general) {
            super::property_pane::section("Общие")
                .default_open(true)
                .show(ui, |ui| {
                    super::property_pane::rows(ui, "selection properties", |ui| {
                        let l = ui.label("Имя");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.pane.name)
                                .desired_width(super::property_pane::field_width(ui)),
                        )
                        .labelled_by(l.id);
                        ui.end_row();
                        if c.profile.is_some() {
                            ui.label(format!(
                                "Профиль{}",
                                super::property_pane::type_mark(
                                    c.member_type.as_ref(),
                                    open_bim_model::TypeField::Profile
                                )
                            ));
                            let shown = super::catalog_picker::profile_name(
                                project,
                                self.pane.pending_profile.as_ref(),
                                self.pane.profile,
                            )
                            .unwrap_or(VARIES)
                            .to_string();
                            let width = super::property_pane::field_width(ui);
                            match super::profile_dialog::profile_field(
                                ui,
                                "pane",
                                project,
                                self.pane.profile,
                                &shown,
                                "Профиль",
                                width,
                            ) {
                                Some(super::catalog_picker::Pick::Project(id)) => {
                                    self.pane.profile = Some(id)
                                }
                                Some(super::catalog_picker::Pick::New(p)) => {
                                    self.pane.profile = Some(p.id);
                                    self.pane.pending_profile = Some(p);
                                }
                                None => {}
                            }
                            // The profile button already displays VARIES. A
                            // third cell makes this two-column grid grow on
                            // every frame as the panel follows its contents.
                            ui.end_row();
                        }
                        ui.label(format!(
                            "Материал{}",
                            super::property_pane::type_mark(
                                c.member_type.as_ref(),
                                open_bim_model::TypeField::Material
                            )
                        ));
                        let shown = super::catalog_picker::material_name(
                            project,
                            self.pane.pending_material.as_ref(),
                            self.pane.material,
                        )
                        .unwrap_or(VARIES)
                        .to_string();
                        let width = super::property_pane::field_width(ui);
                        ui.allocate_ui(egui::vec2(width, ui.spacing().interact_size.y), |ui| {
                            egui::ComboBox::new("pane material", "")
                                .selected_text(shown.clone())
                                .truncate()
                                .width(width)
                                .show_ui(ui, |ui| {
                                    match super::catalog_picker::material_menu(
                                        ui,
                                        project,
                                        self.pane.material,
                                    ) {
                                        Some(super::catalog_picker::Pick::Project(id)) => {
                                            self.pane.material = Some(id)
                                        }
                                        Some(super::catalog_picker::Pick::New(m)) => {
                                            self.pane.material = Some(m.id);
                                            self.pane.pending_material = Some(m);
                                        }
                                        None => {}
                                    }
                                })
                                .response
                                .on_hover_text(shown)
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::ComboBox,
                                        true,
                                        "Материал",
                                    )
                                });
                        });
                        ui.end_row();
                        let l = ui.label(format!(
                            "Класс{}",
                            super::property_pane::type_mark(
                                c.member_type.as_ref(),
                                open_bim_model::TypeField::Class
                            )
                        ));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.pane.class)
                                    .desired_width(super::property_pane::field_width(ui) - 22.),
                            )
                            .labelled_by(l.id);
                            if let Some(rgb) = open_bim_renderer::class_color(&self.pane.class) {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(14., 14.),
                                    egui::Sense::hover(),
                                );
                                let c = |v: f32| (v * 255.) as u8;
                                ui.painter().rect_filled(
                                    r,
                                    2.,
                                    egui::Color32::from_rgb(c(rgb[0]), c(rgb[1]), c(rgb[2])),
                                );
                            }
                        });
                        ui.end_row();
                        if c.length.is_some() {
                            let l = ui.label("Длина, мм");
                            let field = ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.pane.length)
                                        .id(egui::Id::new("pane length"))
                                        .desired_width(super::property_pane::field_width(ui)),
                                )
                                .labelled_by(l.id);
                            // Enter in the field applies at once, like «Изменить».
                            apply_length =
                                field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.end_row();
                            let l = ui.label("Изменять");
                            egui::ComboBox::new("pane length mode", "")
                        .selected_text(self.pane.length_mode.label())
                        .width(super::property_pane::field_width(ui))
                        .show_ui(ui, |ui| {
                            for mode in crate::interaction::member_edit::LengthMode::ALL {
                                ui.selectable_value(&mut self.pane.length_mode, mode, mode.label());
                            }
                        })
                        .response
                        .on_hover_text(
                            "Какой конец переносится при новой длине и при перетаскивании ручки",
                        )
                        .labelled_by(l.id);
                            ui.end_row();
                        } else {
                            ui.label("Размер");
                            ui.label(c.size.value().cloned().unwrap_or_else(|| VARIES.into()));
                            ui.end_row();
                        }
                    });
                });
        }
        if c.position.is_some()
            && shows(
                true,
                &[
                    "Положение",
                    "В плоскости",
                    "Поворот",
                    "По глубине",
                    "Смещение",
                    "Dx",
                ],
            )
        {
            super::property_pane::section("Положение")
                .default_open(true)
                .show(ui, |ui| {
                    super::property_pane::position_grid(ui, "pane", &mut self.pane.position);
                    ui.small(
                        "Ручки — на опорной линии; профиль и положение меняются относительно неё",
                    );
                });
        }
        for (section, main) in [
            (super::property_fields::SERIES, true),
            (super::property_fields::DEFORMATION, false),
            (super::property_fields::IFC, false),
        ] {
            if !shows(main, &super::property_fields::labels(section)) {
                continue;
            }
            super::property_pane::section(section)
                .default_open(main)
                .show(ui, |ui| {
                    self.pane.fields.section(ui, section);
                    if section == super::property_fields::SERIES {
                        // Marks of the last numbering run; «(?)» = not numbered yet.
                        let project = self.editor.document.project();
                        let mark = |id: &ObjectId| {
                            project
                                .numbering
                                .get(id)
                                .cloned()
                                .unwrap_or_else(|| "(?)".into())
                        };
                        if let [id] = c.parts.as_slice() {
                            let assembly = project
                                .assemblies
                                .values()
                                .find(|a| a.members.contains(id))
                                .map_or("—".to_string(), |a| mark(&a.id));
                            ui.small(format!(
                                "Марка детали: {}, марка сборки: {assembly}",
                                mark(id)
                            ));
                        }
                    }
                });
        }
        if shows(false, &["Обработка поверхности", "Покрытие"]) {
            super::property_pane::section("Обработка поверхности")
                .default_open(false)
                .show(ui, |ui| {
                    let key = open_bim_reports::SURFACE_TREATMENT;
                    let project = self.editor.document.project();
                    let current: BTreeSet<String> = c
                        .parts
                        .iter()
                        .filter_map(|id| project.elements.get(id))
                        .map(|e| match e.properties.get(key) {
                            Some(open_bim_model::PropertyValue::Text(t)) => t.clone(),
                            _ => "Без покрытия".into(),
                        })
                        .collect();
                    ui.label(match current.len() {
                        1 => format!("Сейчас: {}", current.first().unwrap()),
                        _ => format!("Сейчас: {VARIES}"),
                    });
                    egui::ComboBox::new("treatment", "Покрытие")
                        .selected_text(self.treatment.clone())
                        .width(220.)
                        .show_ui(ui, |ui| {
                            for t in super::TREATMENTS {
                                ui.selectable_value(&mut self.treatment, t.to_string(), t);
                            }
                        });
                    let l = ui.label("Своё покрытие");
                    ui.text_edit_singleline(&mut self.treatment)
                        .labelled_by(l.id);
                    if ui.button("Назначить выбранным").clicked() {
                        let value = self.treatment.trim();
                        let value = (!value.is_empty() && value != super::TREATMENTS[0])
                            .then(|| open_bim_model::PropertyValue::Text(value.to_string()));
                        let commands = c
                            .parts
                            .iter()
                            .filter(|id| project.elements.contains_key(id))
                            .map(|id| open_bim_commands::Command::ChangeProperty {
                                id: *id,
                                key: key.into(),
                                value: value.clone(),
                            })
                            .collect();
                        requests.push(Request::Action(Action::Commit(
                            "Обработка поверхности".into(),
                            commands,
                        )));
                    }
                    ui.small("Площадь покрытия — в ведомостях, вкладка «Покрытия»");
                });
        }
        let plates = {
            let project = self.editor.document.project();
            c.parts.iter().all(|id| {
                matches!(
                    project.elements.get(id).map(|e| &e.shape),
                    Some(open_bim_model::ElementShape::Plate { .. })
                )
            })
        };
        if plates && !c.parts.is_empty() && shows(false, &["Фаски углов", "Фаска"]) {
            super::property_pane::section("Фаски углов")
                .default_open(false)
                .show(ui, |ui| {
                    if self.corner_editor(ui) {
                        match self
                            .corners
                            .commands(self.editor.document.project(), &c.parts)
                        {
                            Ok(commands) => requests.push(Request::Action(Action::Commit(
                                "Фаски углов".into(),
                                commands,
                            ))),
                            Err(e) => self.message(e),
                        }
                    }
                });
        }
        if shows(
            false,
            &["Ещё", "Пользовательские атрибуты", "Свойство", "Значение"],
        ) {
            super::property_pane::section("Ещё")
                .default_open(true)
                .show(ui, |ui| {
                    if let Some(a) = self.tools.user_property(ui, &mut self.editor) {
                        requests.push(Request::Action(a));
                    }
                });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let label = if self.fewer_properties {
                "Показать больше свойств"
            } else {
                "Показать меньше свойств"
            };
            if ui.link(label).clicked() {
                self.fewer_properties = !self.fewer_properties;
            }
        });
        ui.separator();
        let project = self.editor.document.project();
        ui.horizontal(|ui| {
            if ui.button("Изменить").clicked() || apply_length {
                let main = self
                    .pane
                    .changes(&c)
                    .and_then(|changes| modify(project, &c.parts, &changes));
                let fields = self.pane.fields.commands(project, &c.fields, &c.parts);
                let levels = c.levels.as_ref().map(|shown| {
                    super::property_pane::level_commands(
                        project,
                        &c.parts,
                        shown,
                        self.pane.bottom_level,
                        &self.pane.bottom_offset,
                        self.pane.top_level,
                        &self.pane.top_offset,
                    )
                });
                // Fields kept as properties go in the same transaction.
                let all = match (main, fields, levels) {
                    (Err(e), _, _) if e != "Нет изменений" => Err(e),
                    (_, Err(e), _) => Err(e),
                    (_, _, Some(Err(e))) => Err(e),
                    (main, Ok(fields), levels) => {
                        let mut all = main.unwrap_or_default();
                        all.extend(fields);
                        if let Some(Ok(levels)) = levels {
                            all.extend(levels);
                        }
                        if all.is_empty() {
                            Err("Нет изменений".to_string())
                        } else {
                            Ok(all)
                        }
                    }
                };
                match all {
                    Ok(commands) => requests.push(Request::Action(Action::Commit(
                        format!("Изменить свойства ({})", c.parts.len()),
                        commands,
                    ))),
                    Err(e) => self.tools.message = Some(e),
                }
                self.pane.source.clear();
            }
            if ui
                .button("Получить")
                .on_hover_text("Заново прочитать свойства выбранных")
                .clicked()
            {
                self.pane.source.clear();
            }
        });
    }

    fn views_panel(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        ui.heading(SidePanel::Views.title());
        // Display mode and transparency (Ctrl+1 / Ctrl+2 / Ctrl+4).
        ui.horizontal(|ui| {
            for mode in open_bim_renderer::RenderMode::ALL {
                ui.selectable_value(&mut self.display.mode, mode, mode.label());
            }
        });
        let mut percent = self.display.transparency * 100.;
        let l = ui.label("Прозрачность, %");
        if ui
            .add(egui::Slider::new(&mut percent, 0.0..=90.0).step_by(5.))
            .labelled_by(l.id)
            .changed()
        {
            self.display.transparency = percent / 100.;
            self.display.mode = open_bim_renderer::RenderMode::Transparent;
        }
        let l = ui.label("Прозрачными делать");
        egui::ComboBox::from_id_salt("transparency scope")
            .selected_text(self.display.scope.label())
            .show_ui(ui, |ui| {
                for scope in open_bim_renderer::TransparencyScope::ALL {
                    ui.selectable_value(&mut self.display.scope, scope, scope.label());
                }
            })
            .response
            .labelled_by(l.id);
        ui.separator();
        if ui.button(commands::caption(Cmd::GridViews)).clicked() {
            self.run(Cmd::GridViews, requests);
        }
        ui.separator();
        if ui.button("Создать вид узла по выбранным").clicked() {
            match self.create_node_view() {
                Ok(request) => requests.push(request),
                Err(error) => self.message(error),
            }
        }
        if ui.button("Редактировать текущий вид").clicked() {
            self.view_tools.properties_open = true;
        }
        let mut chosen = None;
        for (i, view) in self.views.iter().enumerate() {
            if ui
                .selectable_label(self.active_view == i, &view.name)
                .clicked()
            {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen
            && let Some(r) = self.apply_view(i)
        {
            requests.push(r);
        }
        ui.separator();
        ui.small("Ctrl+P — 3D / плоский вид · глубина плана ±1000 мм, фасада ±500 мм");
    }

    /// Categories with count and mass; a header selects the whole category.
    fn organizer_tree(&mut self, ui: &mut egui::Ui) {
        let categories = self.organizer.categories(self.editor.document.project());
        let total: f64 = categories.iter().map(|c| c.mass_kg).sum();
        let count: usize = categories.iter().map(|c| c.parts.len()).sum();
        ui.label(format!(
            "Всего: {count} дет., {} кг",
            crate::organizer::kg(total)
        ));
        egui::ScrollArea::vertical()
            .id_salt("organizer rows")
            .max_height(ui.available_height().max(120.))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for category in categories.iter() {
                    let header = format!(
                        "{} — {} шт., {} кг",
                        category.name,
                        category.parts.len(),
                        crate::organizer::kg(category.mass_kg)
                    );
                    egui::CollapsingHeader::new(header)
                        .id_salt(("organizer", &category.name))
                        .show(ui, |ui| {
                            if ui.button("Выбрать все").clicked() {
                                let extend = self.extend_selection
                                    || ui.input(|i| i.modifiers.shift || i.modifiers.command);
                                if !extend {
                                    self.editor.selected.clear();
                                }
                                self.editor.selected.extend(category.parts.iter().copied());
                            }
                            let project = self.editor.document.project();
                            let rows: Vec<(ObjectId, String)> = category
                                .parts
                                .iter()
                                .map(|id| {
                                    let name =
                                        project.elements.get(id).map_or("", |e| e.name.as_str());
                                    (*id, format!("{name} · #{}", id.0))
                                })
                                .collect();
                            for (id, label) in rows {
                                let row = ui.add(egui::Button::selectable(
                                    self.editor.selected.contains(&id),
                                    label,
                                ));
                                if row.clicked() {
                                    let extend = self.extend_selection
                                        || ui.input(|i| i.modifiers.shift || i.modifiers.command);
                                    select(&mut self.editor.selected, Some(id), extend);
                                }
                            }
                        });
                }
            });
    }

    fn tree_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(SidePanel::Tree.title());
        let project = self.editor.document.project();
        if project.elements.is_empty() && project.axes.is_empty() {
            ui.label(
                super::platform::text(
                    "Модель пуста: Alt+B — балка, ⌘O — открыть, ⌘P — все команды",
                )
                .as_ref(),
            );
        }
        let grouping_label = ui.label("Группировать");
        egui::ComboBox::from_id_salt("organizer grouping")
            .selected_text(self.organizer.grouping.label())
            .show_ui(ui, |ui| {
                for g in crate::organizer::Grouping::ALL {
                    ui.selectable_value(&mut self.organizer.grouping, g, g.label());
                }
            })
            .response
            .labelled_by(grouping_label.id);
        if self.organizer.grouping != crate::organizer::Grouping::None {
            self.organizer_tree(ui);
            return;
        }
        let project = self.editor.document.project();
        let key = (self.editor.events.len(), project.revision);
        if self.tree.0 != key {
            let rows: Vec<(ObjectId, String)> = project
                .elements
                .values()
                .map(|e| (e.id, format!("{} · #{}", e.name, e.id.0)))
                .chain(
                    project
                        .axes
                        .values()
                        .map(|a| (a.id, format!("{} · #{}", a.name, a.id.0))),
                )
                .collect();
            self.tree = (key, Arc::new(rows));
        }
        let rows = self.tree.1.clone();
        let row_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical()
            .id_salt("model tree rows")
            .max_height(ui.available_height().max(120.))
            .auto_shrink([false, true])
            .show_rows(ui, row_height, rows.len(), |ui, range| {
                for (id, label) in &rows[range] {
                    let id = *id;
                    ui.push_id(id.0, |ui| {
                        ui.horizontal(|ui| {
                            let mut visible = !self.hidden.contains(&id);
                            let toggle = ui
                                .add(egui::Checkbox::without_text(&mut visible))
                                .on_hover_text("Видимость");
                            toggle.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Checkbox,
                                    true,
                                    visible,
                                    format!("Видимость: {label}"),
                                )
                            });
                            if toggle.changed() {
                                if visible {
                                    self.hidden.remove(&id);
                                } else {
                                    self.hidden.insert(id);
                                }
                            }
                            let row = ui.add(egui::Button::selectable(
                                self.editor.selected.contains(&id),
                                label.as_str(),
                            ));
                            if row.clicked() {
                                let extend = self.extend_selection
                                    || ui.input(|i| i.modifiers.shift || i.modifiers.command);
                                select(&mut self.editor.selected, Some(id), extend);
                            }
                        });
                    });
                }
            });
        ui.separator();
        ui.checkbox(&mut self.section_enabled, "Сечение Z ≥ высота");
        ui.add_enabled(
            self.section_enabled,
            egui::Slider::new(&mut self.section_height, 0.0..=50000.0)
                .suffix(" мм")
                .text("Высота сечения"),
        );
    }
}

/// Pane title: object type and how many objects are selected, bold, as
/// «Стальная колонна (1 выбрано)». True when its × was pressed.
fn pane_header(ui: &mut egui::Ui, kind: &str, count: usize) -> bool {
    pane_title(ui, &format!("{kind} ({count} выбрано)"), None)
}

/// Header band of the property pane: gear, bold title, and at the right
/// edge help (hover) and × that closes the pane. True when × was pressed.
fn next_cmd(next: crate::interaction::workflow::Next) -> Cmd {
    use crate::interaction::workflow::Next;
    match next {
        Next::Grid => Cmd::GridDialog,
        Next::Column => Cmd::ToolColumn,
        Next::Beam => Cmd::ToolBeam,
        Next::Plate => Cmd::ToolPlate,
        Next::Connections => Cmd::ComponentCatalog,
        Next::Drawings => Cmd::ModeDrawings,
    }
}

fn pane_title(ui: &mut egui::Ui, title: &str, help: Option<&str>) -> bool {
    let mut closed = false;
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::symmetric(4, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                let ink = ui.visuals().text_color();
                icons::paint(ui.painter(), rect, Icon::Properties, ink, true);
                ui.add_sized(
                    [(ui.available_width() - 52.).max(40.), 20.],
                    egui::Label::new(egui::RichText::new(title).strong()).truncate(),
                )
                .on_hover_text(title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (rect, close) =
                        ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::click());
                    let close = close.on_hover_text("Закрыть панель свойств");
                    let stroke = egui::Stroke::new(
                        1.5,
                        if close.hovered() {
                            ui.visuals().strong_text_color()
                        } else {
                            ink
                        },
                    );
                    let r = rect.shrink(4.);
                    ui.painter()
                        .line_segment([r.left_top(), r.right_bottom()], stroke);
                    ui.painter()
                        .line_segment([r.right_top(), r.left_bottom()], stroke);
                    close.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Закрыть панель свойств",
                        )
                    });
                    closed = close.clicked();
                    if let Some(help) = help {
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                        icons::paint(ui.painter(), rect, Icon::Help, ink, true);
                        response.on_hover_text(help);
                    }
                });
            });
        });
    ui.add_space(2.);
    closed
}

/// Object type as named in the pane title.
fn object_title(kind: &str) -> String {
    match kind {
        "Балка" => "Стальная балка".into(),
        "Колонна" => "Стальная колонна".into(),
        "Пластина" | "Контурная плита" => "Контурная пластина".into(),
        other => other.into(),
    }
}

/// Accessible name for a combo box shown without a caption.
trait Named {
    fn widget_info_named(self, name: &str) -> Self;
}

impl Named for egui::Response {
    fn widget_info_named(self, name: &str) -> Self {
        self.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, self.enabled(), name)
        });
        self
    }
}
