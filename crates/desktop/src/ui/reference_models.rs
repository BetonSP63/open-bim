//! Reference link transactions and a viewport cache separate from native parts.
use super::Workbench;
use eframe::egui;
use open_bim_commands::Command;
use open_bim_ifc::reference::{self, ReferenceScene};
use open_bim_model::{
    ObjectId, Project, ReferenceCrs, ReferenceModel, ReferenceObjectId, ReferencePlacement,
};
use open_bim_renderer::{DVec3, DisplayMesh, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Cached {
    scene: ReferenceScene,
    placement: ReferencePlacement,
    meshes: BTreeMap<String, (Arc<DisplayMesh>, DVec3)>,
}

impl Cached {
    fn new(scene: ReferenceScene, placement: ReferencePlacement) -> Self {
        let meshes = scene
            .objects
            .iter()
            .filter(|(_, o)| !o.mesh.triangles.is_empty())
            .map(|(guid, o)| {
                let origin = DVec3::from_array(o.mesh.positions[0]);
                let mesh = Arc::new(DisplayMesh {
                    positions: o
                        .mesh
                        .positions
                        .iter()
                        .map(|p| DVec3::from_array(*p) - origin)
                        .collect(),
                    triangles: o.mesh.triangles.clone(),
                });
                (guid.clone(), (mesh, origin))
            })
            .collect();
        Self {
            scene,
            placement,
            meshes,
        }
    }
}

#[derive(Default)]
pub struct ReferencesUi {
    pub open: bool,
    pub selected: Option<ReferenceObjectId>,
    pub message: String,
    path: String,
    choice: Option<(PathBuf, [f64; 3])>,
    document_path: PathBuf,
    links: Vec<ReferenceModel>,
    crs: Option<ReferenceCrs>,
    cache: BTreeMap<ObjectId, Cached>,
    missing: BTreeSet<ObjectId>,
    keys: BTreeMap<ObjectId, ReferenceObjectId>,
    viewport: Option<(Arc<Scene>, Arc<Scene>)>,
    dirty: bool,
    coordinate_file: String,
    clash_report: Vec<open_bim_coordination::ReferenceConflict>,
}

impl ReferencesUi {
    pub fn viewport_key(&self, id: ObjectId) -> Option<&ReferenceObjectId> {
        self.keys.get(&id)
    }

    pub fn selected_viewport(&self) -> Option<ObjectId> {
        self.keys
            .iter()
            .find_map(|(id, key)| (Some(key) == self.selected.as_ref()).then_some(*id))
    }

    pub fn properties(&self, ui: &mut egui::Ui) {
        let Some(key) = &self.selected else { return };
        let Some(o) = self
            .cache
            .get(&key.reference)
            .and_then(|c| c.scene.objects.get(&key.global_id))
        else {
            return;
        };
        ui.heading("Опорный объект · Только чтение");
        ui.label(&o.name);
        ui.label(format!("Класс IFC: {}", o.class));
        ui.label(format!("GlobalId: {}", key.global_id));
        if let Some(level) = &o.storey {
            ui.label(format!("Этаж: {level}"));
        }
        for (k, v) in &o.properties {
            ui.label(format!("{k}: {v}"));
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub(super) fn known_global_ids(&self) -> impl Iterator<Item = &String> {
        self.cache
            .values()
            .flat_map(|cached| cached.scene.objects.keys())
    }

    pub(super) fn displayed(&self) -> impl Iterator<Item = (ObjectId, &str)> {
        self.keys
            .iter()
            .map(|(id, key)| (*id, key.global_id.as_str()))
    }

    pub fn loaded(&self, id: ObjectId) -> Option<&ReferenceScene> {
        self.cache.get(&id).map(|c| &c.scene)
    }
}

enum Action {
    Add(PathBuf, Option<bool>),
    Update(ObjectId),
    Remove(ObjectId),
    Edit(ReferenceModel),
    AdoptCrs(PathBuf),
    ClearCrs,
    Clashes,
}

impl Workbench {
    pub fn reset_reference_view(&mut self) {
        self.references = ReferencesUi::default();
    }

    pub fn reference_scene(&mut self, current: Arc<Scene>) -> Arc<Scene> {
        let project_path = self.project_path().to_path_buf();
        let project = self.editor.document.project();
        let ui = &mut self.references;
        if project.references.is_empty() && ui.links.is_empty() {
            return current;
        }
        let crs_changed = project.reference_crs != ui.crs;
        if crs_changed {
            ui.cache.clear();
            ui.missing.clear();
        }
        let path_changed = project_path != ui.document_path;
        if path_changed {
            ui.missing.clear();
        }
        if project.references != ui.links || crs_changed || path_changed {
            if path_changed {
                ui.cache.retain(|id, _| {
                    ui.links
                        .iter()
                        .find(|l| l.id == *id)
                        .zip(project.references.iter().find(|l| l.id == *id))
                        .is_some_and(|(old, new)| {
                            old.resolve(&ui.document_path) == new.resolve(&project_path)
                        })
                });
            }
            ui.missing
                .retain(|id| project.references.iter().any(|r| r.id == *id));
            ui.cache
                .retain(|id, _| project.references.iter().any(|r| r.id == *id));
            for link in &project.references {
                if ui
                    .cache
                    .get(&link.id)
                    .is_some_and(|x| x.placement == link.placement)
                    || ui.missing.contains(&link.id)
                {
                    continue;
                }
                match reference::reopen(&project_path, project, link) {
                    Ok(scene) => {
                        if scene.sha256 != link.sha256 {
                            ui.message = format!(
                                "Файл «{}» изменился на диске. Проверьте обновление опорной модели.",
                                link.name
                            );
                        }
                        ui.cache.insert(link.id, Cached::new(scene, link.placement));
                    }
                    Err(e) => {
                        self.tools.message = Some(e.clone());
                        ui.message = e;
                        ui.missing.insert(link.id);
                    }
                }
            }
            ui.links.clone_from(&project.references);
            ui.crs.clone_from(&project.reference_crs);
            ui.document_path = project_path;
            ui.dirty = true;
        }
        let old = ui.viewport.take();
        let base = match old {
            Some((base, composed)) if Arc::ptr_eq(&current, &composed) => {
                if !ui.dirty {
                    ui.viewport = Some((base, composed.clone()));
                    return composed;
                }
                base
            }
            _ => current,
        };
        ui.keys.clear();
        ui.dirty = false;
        if ui.links.is_empty() {
            ui.selected = None;
            return base;
        }
        let mut next = u64::MAX;
        let mut list = Vec::new();
        let visibility = self.bcf.active.as_ref().and_then(|v| v.visibility.as_ref());
        for link in &ui.links {
            let Some(c) = ui.cache.get(&link.id) else {
                continue;
            };
            for (guid, (mesh, origin)) in &c.meshes {
                let visible = visibility.map_or_else(
                    || {
                        link.visible
                            && link.transparency < 1.
                            && !link.hidden_classes.contains(&c.scene.objects[guid].class)
                    },
                    |v| v.is_visible(guid),
                );
                if !visible {
                    continue;
                }
                while project.contains_id(ObjectId(next)) {
                    next -= 1;
                }
                let id = ObjectId(next);
                next -= 1;
                ui.keys.insert(
                    id,
                    ReferenceObjectId {
                        reference: link.id,
                        global_id: guid.clone(),
                    },
                );
                list.push((
                    id,
                    mesh.clone(),
                    *origin,
                    [
                        0.29,
                        0.72,
                        0.63,
                        if link.transparency == 1. {
                            1.
                        } else {
                            1. - link.transparency
                        },
                    ],
                ));
            }
        }
        let scene = if list.is_empty() {
            base.clone()
        } else {
            Arc::new(base.with_external_meshes(list))
        };
        ui.viewport = Some((base, scene.clone()));
        scene
    }

    pub fn add_reference(
        &mut self,
        path: &Path,
        align_origin: Option<bool>,
    ) -> Result<Option<ObjectId>, String> {
        let project_path = self.project_path().to_path_buf();
        let project = self.editor.document.project();
        let placement = ReferencePlacement {
            align_origin: align_origin.unwrap_or(false),
            ..Default::default()
        };
        let scene = reference::load(path, project, placement)?;
        if scene.needs_alignment_choice() && align_origin.is_none() {
            self.references.choice = Some((path.to_owned(), scene.shared_origin_mm));
            return Ok(None);
        }
        let id = ObjectId(project.next_id);
        let link = ReferenceModel {
            id,
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: reference::relative_path(path, &project_path),
            sha256: scene.sha256.clone(),
            loaded_at: loaded_at(),
            placement,
            visible: true,
            transparency: 0.45,
            hidden_classes: BTreeSet::new(),
            removed_issue_objects: Default::default(),
        };
        let mut links = project.references.clone();
        links.push(link);
        self.commit_reference_links(links, "Подключить опорную модель")?;
        self.references.message = scene.report.join("\n");
        self.references
            .cache
            .insert(id, Cached::new(scene, placement));
        self.references.dirty = true;
        Ok(Some(id))
    }

    pub fn update_reference(&mut self, id: ObjectId) -> Result<(), String> {
        let p = self.editor.document.project();
        let mut links = p.references.clone();
        let link = links
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or("Опорная модель не найдена")?;
        let scene = reference::reopen(self.project_path(), p, link)?;
        let diff = self.references.loaded(id).map(|old| old.diff(&scene));
        if let Some(d) = &diff {
            let topic_ids = p
                .issues
                .iter()
                .flat_map(|t| &t.viewpoints)
                .flat_map(super::bcf_topics::component_guids)
                .collect::<BTreeSet<_>>();
            link.removed_issue_objects.extend(
                d.removed
                    .iter()
                    .filter(|guid| topic_ids.contains(guid.as_str()))
                    .cloned(),
            );
        }
        link.removed_issue_objects
            .retain(|guid| !scene.objects.contains_key(guid));
        link.sha256.clone_from(&scene.sha256);
        link.loaded_at = loaded_at();
        let placement = link.placement;
        self.commit_reference_links(links, "Обновить опорную модель")?;
        self.references.message = diff.map_or_else(
            || scene.report.join("\n"),
            |d| {
                let display =
                    |ids: BTreeSet<String>| ids.into_iter().collect::<Vec<_>>().join(", ");
                format!(
                    "Добавлено: {}\nУдалено: {}\nИзменено: {}\n{}",
                    display(d.added),
                    display(d.removed),
                    display(d.changed),
                    scene.report.join("\n")
                )
            },
        );
        self.references
            .cache
            .insert(id, Cached::new(scene, placement));
        self.references.missing.remove(&id);
        self.references.dirty = true;
        Ok(())
    }

    fn commit_reference_links(
        &mut self,
        links: Vec<ReferenceModel>,
        label: &str,
    ) -> Result<(), String> {
        self.editor
            .commit_data(label, &[Command::SetReferenceModels { links }])
    }

    pub(super) fn reference_window(
        &mut self,
        ctx: &egui::Context,
        requests: &mut Vec<super::Request>,
    ) {
        if !self.references.open || self.busy() {
            return;
        }
        let mut action = None;
        let ui = &mut self.references;
        egui::Window::new("Опорные модели")
            .open(&mut ui.open)
            .default_width(510.)
            .vscroll(true)
            .show(ctx, |w| {
                w.horizontal(|w| {
                    w.text_edit_singleline(&mut ui.path)
                        .on_hover_text("Путь к файлу IFC");
                    if w.button("Обзор…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("IFC", &["ifc"])
                            .pick_file()
                    {
                        ui.path = path.to_string_lossy().into_owned();
                    }
                    if w.button("Подключить IFC").clicked() && !ui.path.trim().is_empty()
                    {
                        action = Some(Action::Add(PathBuf::from(ui.path.trim()), None));
                    }
                });
                if let Some((path, origin)) = &ui.choice {
                    w.label(format!(
                        "Начало опорной модели: [{:.3}; {:.3}; {:.3}] м",
                        origin[0] / 1000.,
                        origin[1] / 1000.,
                        origin[2] / 1000.
                    ));
                    w.horizontal(|w| {
                        if w.button("Совместить по общим координатам").clicked()
                        {
                            action = Some(Action::Add(path.clone(), Some(false)));
                        }
                        if w.button("Совместить начало").clicked() {
                            action = Some(Action::Add(path.clone(), Some(true)));
                        }
                    });
                }
                for link in &self.editor.document.project().references {
                    w.collapsing(&link.name, |w| {
                        let mut edited = link.clone();
                        w.label(link.path.display().to_string());
                        w.checkbox(&mut edited.visible, "Показывать");
                        w.add(
                            egui::Slider::new(&mut edited.transparency, 0. ..=1.)
                                .text("Прозрачность"),
                        );
                        w.horizontal(|w| {
                            w.label("Δ X / Y / Z, мм");
                            for v in &mut edited.placement.offset_mm {
                                w.add(egui::DragValue::new(v).speed(10.));
                            }
                        });
                        w.add(
                            egui::DragValue::new(&mut edited.placement.rotation_deg)
                                .suffix("° вокруг Z"),
                        );
                        w.checkbox(&mut edited.placement.align_origin, "Совместить начало");
                        if let Some(cache) = ui.cache.get(&link.id) {
                            let classes = cache
                                .scene
                                .objects
                                .values()
                                .map(|o| &o.class)
                                .collect::<BTreeSet<_>>();
                            w.collapsing("Классы IFC", |w| {
                                for class in classes {
                                    let mut visible = !edited.hidden_classes.contains(class);
                                    if w.checkbox(&mut visible, class).changed() {
                                        if visible {
                                            edited.hidden_classes.remove(class);
                                        } else {
                                            edited.hidden_classes.insert(class.clone());
                                        }
                                    }
                                }
                            });
                        }
                        if &edited != link {
                            action = Some(Action::Edit(edited));
                        }
                        w.horizontal(|w| {
                            if w.button("Обновить опорную модель").clicked() {
                                action = Some(Action::Update(link.id));
                            }
                            if w.button("Удалить связь").clicked() {
                                action = Some(Action::Remove(link.id));
                            }
                        });
                    });
                }
                w.collapsing("Общие координаты проекта", |w| {
                    if let Some(crs) = &self.editor.document.project().reference_crs {
                        w.label(&crs.name);
                        if w.button("Сбросить систему координат").clicked()
                        {
                            action = Some(Action::ClearCrs);
                        }
                    }
                    w.text_edit_singleline(&mut ui.coordinate_file)
                        .on_hover_text("Путь к IFC с IfcMapConversion проекта");
                    if w.button("Принять координаты из IFC").clicked()
                        && !ui.coordinate_file.trim().is_empty()
                    {
                        action = Some(Action::AdoptCrs(PathBuf::from(ui.coordinate_file.trim())));
                    }
                });
                if w.button("Проверить коллизии с опорными").clicked() {
                    action = Some(Action::Clashes);
                }
                for clash in &ui.clash_report {
                    w.horizontal(|w| {
                        if w.selectable_label(
                            ui.selected.as_ref() == Some(&clash.obstacle),
                            format!("{} · {}", clash.part.0, clash.obstacle.global_id),
                        )
                        .clicked()
                        {
                            self.editor.selected.clear();
                            ui.selected = Some(clash.obstacle.clone());
                            self.side_panel = Some(super::chrome::SidePanel::Properties);
                        }
                        if w.button("Создать замечание").clicked() {
                            requests
                                .push(super::Request::CaptureBcf(Some(Box::new(clash.clone()))));
                        }
                    });
                }
                if !ui.message.is_empty() {
                    w.label(&ui.message);
                }
            });
        if let Some(action) = action
            && let Err(error) = self.reference_action(action)
        {
            self.references.message = error;
        }
    }

    fn reference_action(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Add(path, align) => {
                self.references.choice = None;
                self.add_reference(&path, align).map(|_| ())
            }
            Action::Update(id) => self.update_reference(id),
            Action::Remove(id) => {
                let mut links = self.editor.document.project().references.clone();
                links.retain(|l| l.id != id);
                self.commit_reference_links(links, "Удалить опорную модель")?;
                self.references
                    .clash_report
                    .retain(|c| c.obstacle.reference != id);
                Ok(())
            }
            Action::Edit(link) => {
                let mut links = self.editor.document.project().references.clone();
                let current = links
                    .iter_mut()
                    .find(|l| l.id == link.id)
                    .ok_or("Опорная модель не найдена")?;
                *current = link;
                self.commit_reference_links(links, "Настройки опорной модели")
            }
            Action::AdoptCrs(path) => {
                let crs = reference::load_file_crs(&path)?.ok_or("В IFC нет IfcMapConversion")?;
                self.editor.commit_data(
                    "Общие координаты IFC",
                    &[Command::SetReferenceCrs {
                        crs: Box::new(Some(crs)),
                    }],
                )
            }
            Action::ClearCrs => self.editor.commit_data(
                "Сбросить общие координаты",
                &[Command::SetReferenceCrs {
                    crs: Box::new(None),
                }],
            ),
            Action::Clashes => {
                let project = self.editor.document.project();
                let obstacles = obstacles(project, &self.references);
                self.references.clash_report =
                    open_bim_coordination::check_references(project, obstacles)
                        .map_err(|e| e.to_string())?;
                self.references.message = format!(
                    "Пересечений с опорными объектами: {}",
                    self.references.clash_report.len()
                );
                Ok(())
            }
        }
    }
}

fn obstacles<'a>(
    project: &'a Project,
    ui: &'a ReferencesUi,
) -> Vec<open_bim_coordination::ReferenceObstacle<'a>> {
    project
        .references
        .iter()
        .filter(|l| l.visible)
        .flat_map(|l| {
            ui.loaded(l.id).into_iter().flat_map(move |scene| {
                scene
                    .objects
                    .iter()
                    .filter(|(_, obj)| {
                        !obj.mesh.triangles.is_empty() && !l.hidden_classes.contains(&obj.class)
                    })
                    .map(
                        move |(guid, obj)| open_bim_coordination::ReferenceObstacle {
                            key: ReferenceObjectId {
                                reference: l.id,
                                global_id: guid.clone(),
                            },
                            positions: &obj.mesh.positions,
                            triangles: &obj.mesh.triangles,
                        },
                    )
            })
        })
        .collect()
}

fn loaded_at() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
