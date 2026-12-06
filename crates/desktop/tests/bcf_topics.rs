use open_bim_desktop::tools::{Editor, ui::Action};
use open_bim_desktop::ui::{
    Request, Workbench,
    bcf_topics::{ComponentIssue, capture_camera},
    commands::{Cmd, search},
};
use open_bim_model::{Project, ReferenceObjectId};
use open_bim_renderer::{Camera, ClipPlane, DVec3, Scene, ViewState};
use std::sync::Arc;

const IFC: &str = include_str!("../../../tests/fixtures/ifc/reference/shared.ifc");
const WALL: &str = "0000000000000000000033";
const SLAB: &str = "0000000000000000000035";

#[test]
fn clash_topic_survives_moved_and_removed_reference_objects() {
    let dir = tempfile::tempdir().unwrap();
    let ifc = dir.path().join("смежники.ifc");
    let obim = dir.path().join("проект.obim");
    std::fs::write(&ifc, IFC).unwrap();
    let mut b = Workbench::new(Editor::new(Project::default()).unwrap());
    b.set_project_path(obim.clone());
    assert!(search("замечания bcf").contains(&Cmd::BcfTopics));
    b.execute(Cmd::BcfTopics);
    assert!(b.bcf.open);
    assert!(matches!(
        b.execute(Cmd::ImportBcf),
        Some(Request::BcfFile { import: true })
    ));
    assert!(matches!(
        b.execute(Cmd::ExportBcf),
        Some(Request::BcfFile { import: false })
    ));

    b.execute(Cmd::ConcreteColumn);
    let Some(Request::Action(Action::Commit(label, commands))) = b.pick(DVec3::new(900., 300., 0.))
    else {
        panic!("no concrete column");
    };
    b.editor.commit(&label, &commands).unwrap();
    let part = *b.editor.document.project().elements.keys().next().unwrap();
    let own_guid = open_bim_ifc::export::element_guid(b.editor.document.project(), part);
    let id = b.add_reference(&ifc, None).unwrap().unwrap();
    let scene = b.reference_scene(Arc::new(
        Scene::from_project(b.editor.document.project()).unwrap(),
    ));

    let refs = b.references.loaded(id).unwrap();
    let obstacles = [WALL, SLAB].map(|guid| {
        let mesh = &refs.objects[guid].mesh;
        open_bim_coordination::ReferenceObstacle {
            key: ReferenceObjectId {
                reference: id,
                global_id: guid.into(),
            },
            positions: &mesh.positions,
            triangles: &mesh.triangles,
        }
    });
    let clashes =
        open_bim_coordination::check_references(b.editor.document.project(), obstacles).unwrap();
    let clash = clashes
        .iter()
        .find(|c| c.obstacle.global_id == WALL)
        .unwrap();
    assert_eq!(clash.part, part);

    let camera = Camera {
        target: DVec3::new(400., 1000., 800.),
        distance: 6200.,
        orthographic: true,
        ortho_height: 8100.,
        up_override: Some(DVec3::new(0.1, 0.2, 1.)),
        ..Default::default()
    };
    let clip = ClipPlane {
        normal: DVec3::Z,
        offset: 75.,
    };
    let original = ViewState {
        section: Some(clip),
        hidden: [part].into(),
        ..Default::default()
    };
    b.issue_from_view(&scene, &camera, &original, 1.5, Some(clash))
        .unwrap();
    let mut second_view = b.editor.document.project().issues[0].viewpoints[0].clone();
    assert_eq!(second_view.selected, [own_guid.clone(), WALL.into()]);
    assert!(second_view.snapshot_png.starts_with(b"\x89PNG"));
    assert!(b.bcf_component_issues(&second_view).is_empty());

    let saved = capture_camera(&camera, 1.5);
    let mut restored = Camera::default();
    b.apply_bcf(&mut restored, second_view.clone()).unwrap();
    let current_scene = b.reference_scene(scene);
    let mut state = ViewState::default();
    b.bcf_view_state(&mut state);
    assert_eq!(b.editor.selected, [part].into());
    assert!(state.hidden.contains(&part));
    assert_eq!(state.extra_clip.as_ref(), [clip]);
    assert!(state.selected_ids.iter().any(|id| {
        b.references
            .viewport_key(*id)
            .is_some_and(|k| k.global_id == WALL)
    }));
    let restored = capture_camera(&restored, 1.5);
    for (a, b) in [
        (saved.eye_m, restored.eye_m),
        (saved.up, restored.up),
        (saved.direction, restored.direction),
    ] {
        assert!((DVec3::from_array(a) - DVec3::from_array(b)).length() < 1e-6);
    }
    assert_eq!(saved.projection, restored.projection);

    // Keep the wall GlobalId while moving it; keep an issue on that wall and
    // attach a separate issue to the slab which is removed in the new version.
    let mut topics = b.editor.document.project().issues.clone();
    let mut second = topics[0].clone();
    second.guid = "01234567-abcd-4567-8abc-000000000001".into();
    second_view.selected = vec![SLAB.into()];
    second.viewpoints = vec![second_view.clone()];
    topics.push(second);
    b.editor
        .commit_data(
            "Второе замечание",
            &[open_bim_commands::Command::SetBcfTopics {
                topics: topics.clone(),
            }],
        )
        .unwrap();
    let v2 = IFC
        .replace("(800.,200.,300.)", "(850.,200.,300.)")
        .lines()
        .filter(|line| !line.starts_with("#35="))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&ifc, v2).unwrap();
    b.update_reference(id).unwrap();
    b.reference_scene(current_scene);
    assert_eq!(b.editor.document.project().issues, topics);
    assert!(b.bcf_component_issues(&topics[0].viewpoints[0]).is_empty());
    assert_eq!(
        b.bcf_component_issues(&second_view),
        [ComponentIssue::Removed(SLAB.into())]
    );

    b.save_project().unwrap();
    let saved = open_bim_persistence::load(&obim).unwrap();
    assert_eq!(saved.issues, topics);
    let scene = Arc::new(Scene::from_project(&saved).unwrap());
    let mut reopened = Workbench::new(Editor::new(saved).unwrap());
    reopened.set_project_path(obim);
    reopened.reference_scene(scene);
    assert_eq!(
        reopened.bcf_component_issues(&second_view),
        [ComponentIssue::Removed(SLAB.into())]
    );
    assert!(
        reopened
            .bcf_component_issues(&topics[0].viewpoints[0])
            .is_empty()
    );
}

#[test]
fn first_use_walkthrough_shows_what_to_do_next() {
    use eframe::egui::{self, accesskit::Role};

    fn frame(
        ctx: &egui::Context,
        bench: &mut Workbench,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Vec<Request>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 900.),
            )),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            requests = bench.panels(ui);
            egui::CentralPanel::default().show(ui, |ui| {
                bench.central(ui);
            });
        });
        out.textures_delta.clear();
        (out, requests)
    }

    fn named(
        out: &egui::FullOutput,
        role: Option<Role>,
        label: &str,
    ) -> Option<(bool, egui::Pos2)> {
        out.platform_output
            .accesskit_update
            .as_ref()?
            .nodes
            .iter()
            .find_map(|(_, node)| {
                if role.is_none_or(|r| r == node.role())
                    && (node
                        .label()
                        .or(node.value())
                        .is_some_and(|s| s.contains(label)))
                {
                    let r = node.bounds()?;
                    Some((
                        !node.is_disabled(),
                        egui::pos2(((r.x0 + r.x1) / 2.) as f32, ((r.y0 + r.y1) / 2.) as f32),
                    ))
                } else {
                    None
                }
            })
    }

    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
        let pressed = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        vec![
            egui::Event::PointerMoved(pos),
            pressed(true),
            pressed(false),
        ]
    }

    let dir = tempfile::tempdir().unwrap();
    let mut b = Workbench::new(Editor::new(Project::default()).unwrap());
    assert!(search("замечания").contains(&Cmd::BcfTopics));
    assert_eq!(search("BCF").first(), Some(&Cmd::BcfTopics));
    b.execute(Cmd::BcfTopics);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    open_bim_desktop::ui::theme::apply(&ctx);
    for _ in 0..3 {
        frame(&ctx, &mut b, vec![]);
    }

    let (fresh, _) = frame(&ctx, &mut b, vec![]);
    assert!(named(&fresh, None, "Пока нет замечаний").is_some());
    let (enabled, at) = named(&fresh, Some(Role::Button), "Создать замечание").unwrap();
    assert!(enabled);
    assert!(!named(&fresh, Some(Role::Button), "Экспорт BCF").unwrap().0);
    let (_, requests) = frame(&ctx, &mut b, click(at));
    assert!(
        requests
            .iter()
            .any(|r| matches!(r, Request::CaptureBcf(None)))
    );
    let scene = Scene::from_project(b.editor.document.project()).unwrap();
    let camera = Camera::default();
    b.issue_from_view(&scene, &camera, &ViewState::default(), 1.6, None)
        .unwrap();

    frame(&ctx, &mut b, vec![]);
    let (existing, _) = frame(&ctx, &mut b, vec![]);
    assert!(named(&existing, Some(Role::Button), "Создать замечание").is_none());
    let (enabled, at) = named(&existing, Some(Role::Button), "Показать в модели").unwrap();
    assert!(enabled);
    let (_, requests) = frame(&ctx, &mut b, click(at));
    let view = requests
        .into_iter()
        .find_map(|r| {
            if let Request::RestoreBcf(v) = r {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    let mut camera = Camera::default();
    b.apply_bcf(&mut camera, *view).unwrap();
    frame(&ctx, &mut b, vec![]);
    let (saved, _) = frame(&ctx, &mut b, vec![]);
    let (enabled, at) = named(&saved, Some(Role::Button), "Экспорт BCF").unwrap();
    assert!(enabled);
    let (_, requests) = frame(&ctx, &mut b, click(at));
    assert!(
        requests
            .iter()
            .any(|r| matches!(r, Request::BcfFile { import: false }))
    );
    let archive = dir.path().join("замечания.bcfzip");
    b.export_bcf_file(&archive).unwrap();

    let mut reopened = Workbench::new(Editor::new(Project::default()).unwrap());
    let report = reopened.import_bcf_file(&archive).unwrap();
    assert!(report.contains("Добавлено замечаний: 1"));
    assert!(!report.contains("Не импортировано"));
    assert_eq!(
        b.editor.document.project().issues,
        reopened.editor.document.project().issues
    );
    assert!(reopened.bcf.open);
    let repeat = reopened.import_bcf_file(&archive).unwrap();
    assert!(repeat.contains("Уже были в проекте: 1"));
    assert_eq!(reopened.editor.document.project().issues.len(), 1);
}
