//! Project-owned topics and ephemeral BCF viewport overrides.
use super::{Request, Workbench};
use eframe::egui;
use image::ImageEncoder;
use open_bim_bcf::Version;
use open_bim_commands::Command;
use open_bim_coordination::ReferenceConflict;
use open_bim_ifc::export::element_guid;
use open_bim_model::bcf::{
    ComponentVisibility, Topic, TopicComment, ViewCamera, ViewPlane, ViewProjection, Viewpoint,
};
use open_bim_renderer::{Camera, ClipPlane, DVec3, MAX_BCF_PLANES, Scene, ViewState};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

#[derive(Default)]
pub struct BcfUi {
    pub open: bool,
    pub message: String,
    pub(super) active: Option<Viewpoint>,
    pub clip_planes: Arc<[ClipPlane]>,
    current: Option<String>,
    author: String,
    creating: bool,
    title: String,
    description: String,
    status_filter: String,
    assigned_filter: String,
    label_filter: String,
    comment: String,
    export_21: bool,
    thumbnail: Option<(String, Option<egui::TextureHandle>)>,
}

impl BcfUi {
    fn clear_filters(&mut self) {
        self.status_filter.clear();
        self.assigned_filter.clear();
        self.label_filter.clear();
    }
}

fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}
fn now() -> String {
    jiff::Timestamp::now().to_string()
}
fn nonempty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub(super) fn component_guids(view: &Viewpoint) -> impl Iterator<Item = &str> {
    view.selected
        .iter()
        .chain(view.visibility.iter().flat_map(|v| &v.exceptions))
        .map(String::as_str)
}

pub fn capture_camera(camera: &Camera, aspect: f64) -> ViewCamera {
    ViewCamera {
        eye_m: (camera.eye() / 1000.).to_array(),
        direction: (camera.target - camera.eye()).normalize().to_array(),
        up: camera.up().to_array(),
        aspect_ratio: Some(aspect),
        projection: if camera.orthographic {
            ViewProjection::Orthogonal {
                height_m: camera.ortho_height / 1000.,
            }
        } else {
            ViewProjection::Perspective {
                fov_degrees: camera.fov_degrees,
            }
        },
    }
}

pub fn restore_camera(camera: &mut Camera, saved: &ViewCamera) -> Result<(), String> {
    let eye = DVec3::from_array(saved.eye_m) * 1000.;
    let back = (-DVec3::from_array(saved.direction))
        .try_normalize()
        .ok_or("Неверное направление камеры BCF")?;
    let up = DVec3::from_array(saved.up);
    let ortho = match saved.projection {
        ViewProjection::Orthogonal { height_m }
            if height_m.is_finite() && height_m > 0. && (height_m * 1000.).is_finite() =>
        {
            Some(height_m * 1000.)
        }
        ViewProjection::Perspective { fov_degrees }
            if fov_degrees.is_finite() && fov_degrees > 0. && fov_degrees < 180. =>
        {
            None
        }
        _ => return Err("Неверный масштаб камеры BCF".into()),
    };
    if !eye.is_finite()
        || !(up - back * up.dot(back)).length().is_finite()
        || (up - back * up.dot(back)).length() < 1e-12
    {
        return Err("Неверное положение или ориентация камеры BCF".into());
    }
    // BCF has no orbit pivot. Keep the saved eye and direction, and set a
    // usable pivot at the scene depth rather than changing the camera pose.
    let depth = camera.extent.map_or(camera.distance, |bounds| {
        ((bounds.min + bounds.max) * 0.5 - eye).dot(-back)
    });
    let distance = if depth.is_finite() && depth > 50. {
        depth
    } else {
        camera.distance.max(50.)
    };
    let target = eye - back * distance;
    if !target.is_finite() || target == eye {
        return Err("Камера BCF слишком далеко от проекта".into());
    }
    camera.yaw = back.y.atan2(back.x);
    camera.pitch = back.z.atan2(back.x.hypot(back.y));
    camera.target = target;
    camera.distance = distance;
    camera.up_override = Some(up);
    camera.orthographic = ortho.is_some();
    if let Some(h) = ortho {
        camera.ortho_height = h;
    }
    if let ViewProjection::Perspective { fov_degrees } = saved.projection {
        camera.fov_degrees = fov_degrees;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum ComponentIssue {
    Removed(String),
    Missing(String),
}

impl ComponentIssue {
    fn label(&self) -> String {
        match self {
            Self::Removed(id) => format!("{id}: объект удалён в новой версии"),
            Self::Missing(id) => format!("{id}: объект не найден в модели или опорных IFC"),
        }
    }
}

impl Workbench {
    pub fn bcf_component_issues(&self, view: &Viewpoint) -> Vec<ComponentIssue> {
        let project = self.editor.document.project();
        let own: BTreeSet<_> = project
            .elements
            .keys()
            .map(|&id| element_guid(project, id))
            .collect();
        let linked: BTreeSet<_> = self
            .references
            .known_global_ids()
            .map(String::as_str)
            .collect();
        component_guids(view)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|&guid| !own.contains(guid) && !linked.contains(guid))
            .map(|guid| {
                if project
                    .references
                    .iter()
                    .any(|r| r.removed_issue_objects.contains(guid))
                {
                    ComponentIssue::Removed(guid.to_owned())
                } else {
                    ComponentIssue::Missing(guid.to_owned())
                }
            })
            .collect()
    }

    pub fn apply_bcf(&mut self, camera: &mut Camera, view: Viewpoint) -> Result<(), String> {
        if view.clipping_planes.len() > MAX_BCF_PLANES {
            return Err(format!(
                "В 3D можно открыть до {MAX_BCF_PLANES} секущих плоскостей BCF"
            ));
        }
        let planes = view
            .clipping_planes
            .iter()
            .map(|p| {
                let normal = (-DVec3::from_array(p.direction))
                    .try_normalize()
                    .ok_or("Неверное направление секущей плоскости BCF")?;
                let offset = normal.dot(DVec3::from_array(p.location_m) * 1000.);
                if !offset.is_finite() {
                    return Err("Неверная координата секущей плоскости BCF");
                }
                Ok(ClipPlane { normal, offset })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(saved) = &view.camera {
            restore_camera(camera, saved)?;
        }
        let p = self.editor.document.project();
        let selected: BTreeSet<_> = view.selected.iter().map(String::as_str).collect();
        self.editor.selected = p
            .elements
            .keys()
            .copied()
            .filter(|&id| selected.contains(element_guid(p, id).as_str()))
            .collect();
        self.references.selected = None;
        self.references.invalidate();
        self.bcf.active = Some(view);
        self.bcf.clip_planes = planes.into();
        self.mode = super::Mode::Model;
        self.sync_selection();
        Ok(())
    }

    pub fn clear_bcf_view(&mut self) {
        if self.bcf.active.take().is_some() {
            self.references.invalidate();
            self.bcf.clip_planes = Arc::default();
        }
    }

    pub fn bcf_view_state(&self, state: &mut ViewState) {
        let Some(view) = &self.bcf.active else {
            state.extra_clip = Arc::default();
            return;
        };
        state.extra_clip.clone_from(&self.bcf.clip_planes);
        state.section = None;
        state.depth = None;
        let project = self.editor.document.project();
        if let Some(visibility) = &view.visibility {
            state.hidden = project
                .elements
                .keys()
                .copied()
                .filter(|&id| !visibility.is_visible(&element_guid(project, id)))
                .collect();
        }
        let selected: BTreeSet<_> = view.selected.iter().map(String::as_str).collect();
        Arc::make_mut(&mut state.selected_ids).extend(
            self.references
                .displayed()
                .filter_map(|(id, guid)| selected.contains(guid).then_some(id)),
        );
    }

    pub fn issue_from_view(
        &mut self,
        scene: &Scene,
        camera: &Camera,
        state: &ViewState,
        aspect: f64,
        clash: Option<&ReferenceConflict>,
    ) -> Result<String, String> {
        let p = self.editor.document.project();
        let own: BTreeMap<_, _> = p
            .elements
            .keys()
            .map(|&id| (id, element_guid(p, id)))
            .collect();
        let visible: BTreeSet<_> = scene
            .instances
            .iter()
            .filter(|i| !state.hidden.contains(&i.id))
            .filter_map(|i| {
                own.get(&i.id).cloned().or_else(|| {
                    self.references
                        .viewport_key(i.id)
                        .map(|key| key.global_id.clone())
                })
            })
            .collect();
        let hidden: BTreeSet<_> = own
            .values()
            .chain(self.references.known_global_ids())
            .filter(|id| !visible.contains(*id))
            .cloned()
            .collect();
        let default_visible = hidden.len() < visible.len();
        let (selected, title, description) = if let Some(clash) = clash {
            (
                [
                    own.get(&clash.part).cloned(),
                    Some(clash.obstacle.global_id.clone()),
                ]
                .into_iter()
                .flatten()
                .collect(),
                format!("Коллизия: деталь {} и опорный объект", clash.part.0),
                Some(format!(
                    "GlobalId опорного объекта: {}",
                    clash.obstacle.global_id
                )),
            )
        } else {
            let selected: BTreeSet<_> = self
                .editor
                .selected
                .iter()
                .filter_map(|id| own.get(id).cloned())
                .chain(self.references.selected.iter().map(|r| r.global_id.clone()))
                .chain(state.selected_ids.iter().filter_map(|&id| {
                    self.references
                        .viewport_key(id)
                        .map(|r| r.global_id.clone())
                }))
                .collect();
            (
                selected.into_iter().collect(),
                nonempty(&self.bcf.title).unwrap_or_else(|| "Новое замечание".into()),
                nonempty(&self.bcf.description),
            )
        };
        let author = nonempty(&self.bcf.author).unwrap_or_else(|| "Open BIM".into());
        let guid = uuid();
        let topic = Topic {
            guid: guid.clone(),
            title,
            description,
            status: Some("Открыто".into()),
            topic_type: Some(
                if clash.is_some() {
                    "Коллизия"
                } else {
                    "Замечание"
                }
                .into(),
            ),
            creation_author: author,
            creation_date: now(),
            viewpoints: vec![Viewpoint {
                guid: uuid(),
                camera: Some(capture_camera(camera, aspect)),
                selected,
                visibility: Some(ComponentVisibility {
                    default_visible,
                    exceptions: if default_visible { hidden } else { visible }
                        .into_iter()
                        .collect(),
                }),
                clipping_planes: [state.section, state.depth]
                    .into_iter()
                    .flatten()
                    .chain(state.extra_clip.iter().copied())
                    .map(|p| ViewPlane {
                        location_m: (p.normal * (p.offset / p.normal.length_squared() / 1000.))
                            .to_array(),
                        direction: (-p.normal).to_array(),
                    })
                    .collect(),
                snapshot_png: snapshot(scene, camera, state, aspect)?,
            }],
            ..Default::default()
        };
        let mut topics = p.issues.clone();
        topics.push(topic);
        self.set_bcf_topics(topics, "Создать замечание BCF")?;
        self.bcf.clear_filters();
        self.bcf.current = Some(guid.clone());
        self.bcf.open = true;
        self.bcf.creating = false;
        self.bcf.title.clear();
        self.bcf.description.clear();
        Ok(guid)
    }

    fn set_bcf_topics(&mut self, topics: Vec<Topic>, label: &str) -> Result<(), String> {
        self.editor
            .commit_data(label, &[Command::SetBcfTopics { topics }])
    }

    pub fn import_bcf_file(&mut self, path: &std::path::Path) -> Result<String, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(128 * 1024 * 1024 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        let report = open_bim_bcf::import(&bytes).map_err(|e| e.to_string())?;
        let mut topics = self.editor.document.project().issues.clone();
        let mut existing: BTreeSet<_> =
            topics.iter().map(|t| t.guid.to_ascii_lowercase()).collect();
        let count = topics.len();
        let total = report.topics.len();
        topics.extend(
            report
                .topics
                .into_iter()
                .filter(|t| existing.insert(t.guid.to_ascii_lowercase())),
        );
        let added = topics.len() - count;
        if added != 0 {
            let first_added = topics[count].guid.clone();
            self.set_bcf_topics(topics, "Импорт BCF")?;
            self.bcf.clear_filters();
            self.bcf.current = Some(first_added);
            self.bcf.open = true;
        }
        let mut message = format!(
            "Добавлено замечаний: {added}. Уже были в проекте: {}.",
            total - added
        );
        if !report.unsupported.is_empty() {
            message.push_str(&format!(
                "\nНе импортировано ({0}):\n{1}",
                report.unsupported.len(),
                report.unsupported.join("\n")
            ));
        }
        Ok(message)
    }

    pub fn export_bcf_file(&self, path: &std::path::Path) -> Result<String, String> {
        let version = if self.bcf.export_21 {
            Version::V21
        } else {
            Version::V30
        };
        let bytes = open_bim_bcf::export(&self.editor.document.project().issues, version)
            .map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(
            path.parent().unwrap_or_else(|| std::path::Path::new(".")),
        )
        .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.to_string())?;
        Ok(format!("Замечания сохранены: {}", path.display()))
    }

    pub fn bcf_file_dialog(&mut self, import: bool) {
        self.bcf.open = true;
        if !import && self.editor.document.project().issues.is_empty() {
            self.bcf.message =
                "Пока нечего экспортировать. Создайте замечание или откройте файл BCF.".into();
            return;
        }
        let mut dialog =
            rfd::FileDialog::new().add_filter("Файлы замечаний BCF", &["bcfzip", "bcf"]);
        if let Some(folder) = self.project_path().parent().filter(|p| p.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        let result = if import {
            let Some(path) = dialog.set_title("Открыть файл замечаний BCF").pick_file()
            else {
                return;
            };
            self.import_bcf_file(&path)
        } else {
            let version = if self.bcf.export_21 { "2.1" } else { "3.0" };
            let Some(path) = dialog
                .set_title(format!("Сохранить замечания BCF {version}"))
                .set_file_name("замечания.bcfzip")
                .save_file()
            else {
                return;
            };
            self.export_bcf_file(&path)
        };
        self.bcf.message = result.unwrap_or_else(|e| e);
    }

    pub(super) fn bcf_window(&mut self, ctx: &egui::Context, requests: &mut Vec<Request>) {
        if !self.bcf.open || self.busy() {
            return;
        }
        enum Action {
            Comment(String),
            Clear,
        }
        let mut action = None;
        let mut opened = self.bcf.open;
        let project = self.editor.document.project();
        let current = project
            .issues
            .iter()
            .find(|t| Some(t.guid.as_str()) == self.bcf.current.as_deref());
        let diagnostics: Vec<_> = current
            .into_iter()
            .flat_map(|t| &t.viewpoints)
            .map(|view| self.bcf_component_issues(view))
            .collect();
        let selection =
            self.editor.selected.len() + usize::from(self.references.selected.is_some());
        let state = &mut self.bcf;
        let preview = current.and_then(|t| {
            t.viewpoints
                .iter()
                .find(|view| !view.snapshot_png.is_empty())
        });
        if preview.map(|v| v.guid.as_str()) != state.thumbnail.as_ref().map(|(id, _)| id.as_str()) {
            state.thumbnail = preview.map(|v| (v.guid.clone(), thumbnail(ctx, v)));
        }
        egui::Window::new("Замечания (BCF)")
            .open(&mut opened)
            .default_width(510.)
            .vscroll(true)
            .show(ctx, |ui| {
                if !state.message.is_empty() {
                    let mut lines = state.message.lines();
                    if let Some(summary) = lines.next() {
                        ui.label(summary);
                    }
                    let details = lines.collect::<Vec<_>>().join("\n");
                    if !details.is_empty() {
                        ui.collapsing("Подробности импорта", |ui| {
                            ui.label(details);
                        });
                    }
                    ui.separator();
                }
                if project.issues.is_empty() {
                    ui.label("Пока нет замечаний. Создайте первое или откройте файл от смежников.");
                }
                if project.issues.is_empty() || state.creating {
                    ui.group(|ui| {
                        ui.strong("Новое замечание");
                        ui.label(if selection == 0 {
                            "Будет сохранён текущий вид. Можно также выделить детали в модели."
                        } else {
                            "В замечание войдут текущий вид и выделенные объекты."
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut state.title)
                                .hint_text("Короткий заголовок"),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut state.description)
                                .hint_text("Что нужно проверить или исправить?")
                                .desired_rows(2),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.author)
                                .hint_text("Ваше имя (необязательно)"),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Создать замечание").clicked() {
                                requests.push(Request::CaptureBcf(None));
                            }
                            if !project.issues.is_empty() && ui.button("Отмена").clicked() {
                                state.creating = false;
                            }
                        });
                    });
                } else if ui.button("Новое замечание").clicked() {
                    state.creating = true;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .button("Импорт BCF")
                        .on_hover_text("Открыть замечания от смежников")
                        .clicked()
                    {
                        requests.push(Request::BcfFile { import: true });
                    }
                    if ui
                        .add_enabled(!project.issues.is_empty(), egui::Button::new("Экспорт BCF"))
                        .on_hover_text("Сохранить файл замечаний для передачи смежникам")
                        .clicked()
                    {
                        requests.push(Request::BcfFile { import: false });
                    }
                    ui.label("Версия файла:");
                    ui.radio_value(&mut state.export_21, false, "3.0")
                        .on_hover_text("Обычный вариант");
                    ui.radio_value(&mut state.export_21, true, "2.1")
                        .on_hover_text("Выберите, если 2.1 требуется программе получателя");
                });
                if state.active.is_some()
                    && ui
                        .button("Закрыть ракурс BCF")
                        .on_hover_text(
                            "Вернуть обычную видимость и сечение; камера останется на месте",
                        )
                        .clicked()
                {
                    action = Some(Action::Clear);
                }
                if !project.issues.is_empty() {
                    ui.separator();
                    ui.label("Нажмите на замечание, чтобы прочитать его или показать в модели.");
                    ui.horizontal_wrapped(|ui| {
                        for (value, hint) in [
                            (&mut state.status_filter, "Статус"),
                            (&mut state.assigned_filter, "Ответственный"),
                            (&mut state.label_filter, "Метка"),
                        ] {
                            ui.add(
                                egui::TextEdit::singleline(value)
                                    .hint_text(hint)
                                    .desired_width(120.),
                            );
                        }
                    });
                }
                let has = |value: &str, needle: &str| {
                    value.to_lowercase().contains(&needle.trim().to_lowercase())
                };
                let mut visible_issues = 0;
                for t in project.issues.iter().filter(|t| {
                    has(t.status.as_deref().unwrap_or(""), &state.status_filter)
                        && has(
                            t.assigned_to.as_deref().unwrap_or(""),
                            &state.assigned_filter,
                        )
                        && (state.label_filter.trim().is_empty()
                            || t.labels.iter().any(|l| has(l, &state.label_filter)))
                }) {
                    visible_issues += 1;
                    if ui
                        .selectable_label(state.current.as_deref() == Some(&t.guid), &t.title)
                        .clicked()
                    {
                        state.current = Some(t.guid.clone());
                        state.comment.clear();
                    }
                }
                if !project.issues.is_empty() && visible_issues == 0 {
                    ui.label("Нет замечаний с такими фильтрами.");
                    if ui.button("Сбросить фильтры").clicked() {
                        state.clear_filters();
                    }
                }
                if let Some(t) = current {
                    ui.separator();
                    ui.heading(&t.title);
                    ui.label(format!(
                        "{} · {} · {}",
                        t.creation_author,
                        t.creation_date,
                        t.status.as_deref().unwrap_or("Без статуса")
                    ));
                    for (name, value) in [
                        ("Тип", &t.topic_type),
                        ("Приоритет", &t.priority),
                        ("Ответственный", &t.assigned_to),
                        ("Срок", &t.due_date),
                    ] {
                        if let Some(value) = value {
                            ui.label(format!("{name}: {value}"));
                        }
                    }
                    if !t.labels.is_empty() {
                        ui.label(t.labels.join(", "));
                    }
                    if let Some(text) = &t.description {
                        ui.label(text);
                    }
                    for (index, (view, issues)) in t.viewpoints.iter().zip(&diagnostics).enumerate()
                    {
                        let label = if t.viewpoints.len() == 1 {
                            "Показать в модели".to_owned()
                        } else {
                            format!("Показать ракурс {} в модели", index + 1)
                        };
                        if ui.button(label).clicked() {
                            requests.push(Request::RestoreBcf(Box::new(view.clone())));
                        }
                        for issue in issues {
                            ui.label(issue.label());
                        }
                    }
                    for c in &t.comments {
                        ui.label(format!("{} · {}", c.author, c.date));
                        ui.label(&c.text);
                    }
                    ui.add(egui::TextEdit::multiline(&mut state.comment).hint_text("Комментарий"));
                    if ui
                        .add_enabled(
                            !state.comment.trim().is_empty(),
                            egui::Button::new("Добавить комментарий"),
                        )
                        .clicked()
                    {
                        action = Some(Action::Comment(t.guid.clone()));
                    }
                    if let Some((_, Some(texture))) = &state.thumbnail {
                        ui.collapsing("Снимок ракурса", |ui| {
                            ui.add(egui::Image::new(texture).max_width(360.));
                        });
                    }
                }
            });
        self.bcf.open = opened;
        let Some(action) = action else { return };
        let result = match action {
            Action::Clear => {
                self.clear_bcf_view();
                Ok("Ракурс BCF закрыт".into())
            }
            Action::Comment(id) => {
                let mut topics = self.editor.document.project().issues.clone();
                let Some(t) = topics.iter_mut().find(|t| t.guid == id) else {
                    return;
                };
                let author = nonempty(&self.bcf.author).unwrap_or_else(|| "Open BIM".into());
                let date = now();
                t.modified_author = Some(author.clone());
                t.modified_date = Some(date.clone());
                t.comments.push(TopicComment {
                    guid: uuid(),
                    author,
                    date,
                    text: self.bcf.comment.trim().to_owned(),
                    viewpoint: self
                        .bcf
                        .active
                        .as_ref()
                        .filter(|v| t.viewpoints.iter().any(|x| x.guid == v.guid))
                        .map(|v| v.guid.clone()),
                    ..Default::default()
                });
                self.set_bcf_topics(topics, "Добавить комментарий BCF")
                    .map(|()| {
                        self.bcf.comment.clear();
                        "Комментарий добавлен".into()
                    })
            }
        };
        self.bcf.message = result.unwrap_or_else(|e| e);
    }
}

fn snapshot(
    scene: &Scene,
    camera: &Camera,
    state: &ViewState,
    aspect: f64,
) -> Result<Vec<u8>, String> {
    let aspect = aspect.clamp(0.25, 4.);
    let (width, height) = if aspect >= 1. {
        (480, (480. / aspect).round() as u32)
    } else {
        ((480. * aspect).round() as u32, 480)
    };
    let image = open_bim_renderer::visualize::render(
        scene,
        camera,
        state,
        &open_bim_renderer::visualize::Settings {
            width,
            height,
            samples: 1,
            ground: false,
            shadows: false,
            ..Default::default()
        },
    );
    let mut out = Cursor::new(Vec::new());
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&image.rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

fn thumbnail(ctx: &egui::Context, view: &Viewpoint) -> Option<egui::TextureHandle> {
    let mut reader =
        image::ImageReader::with_format(Cursor::new(&view.snapshot_png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(720, 720).to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let texture = ctx.load_texture(
        &view.guid,
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    Some(texture)
}
