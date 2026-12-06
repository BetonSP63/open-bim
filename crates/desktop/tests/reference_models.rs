use open_bim_commands::Command;
use open_bim_desktop::interaction::selection::Click;
use open_bim_desktop::tools::Editor;
use open_bim_desktop::ui::{
    Workbench,
    commands::{Cmd, search},
};
use open_bim_model::{ObjectId, Project};
use open_bim_renderer::{DVec3, Ray, Scene, ViewState};
use std::path::PathBuf;
use std::sync::Arc;

const IFC: &str = include_str!("../../../tests/fixtures/ifc/reference/shared.ifc");

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("open-bim-ref-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn command_link_selection_reload_hide_and_missing() {
    let dir = Temp::new();
    let path = dir.0.join("Архитектура.ifc");
    let file = dir.0.join("Проект.obim");
    std::fs::write(&path, IFC).unwrap();
    let native = Project::default();
    let baseline_ifc = open_bim_ifc::export(&native).unwrap().0;
    let baseline_numbering = open_bim_numbering::number(&native).unwrap();
    let mut bench = Workbench::new(Editor::new(native.clone()).unwrap());
    bench.set_project_path(file.clone());
    assert!(search("опорные модели").contains(&Cmd::ReferenceModels));
    bench.execute(Cmd::ReferenceModels);
    assert!(bench.references.open);
    let id = bench.add_reference(&path, None).unwrap().unwrap();
    assert_eq!(
        bench.editor.document.project().references[0].path,
        PathBuf::from("Архитектура.ifc")
    );
    assert!(bench.editor.document.project().elements.is_empty());
    assert_eq!(
        baseline_ifc,
        open_bim_ifc::export(bench.editor.document.project())
            .unwrap()
            .0
    );
    assert_eq!(
        baseline_numbering.parts,
        open_bim_numbering::number(bench.editor.document.project())
            .unwrap()
            .parts
    );
    let base = Arc::new(Scene::from_project(&native).unwrap());
    let displayed = bench.reference_scene(base);
    let ray = Ray {
        origin: DVec3::new(900., 300., 1200.),
        direction: DVec3::NEG_Z,
    };
    let display_id = displayed.pick(ray, &ViewState::default()).unwrap();
    bench.select_clicked(Some(display_id), None, Click::Replace);
    let picked = bench.references.selected.clone().unwrap();
    assert_eq!(picked.reference, id);
    assert_eq!(picked.global_id, "0000000000000000000033");
    assert!(bench.editor.selected.is_empty());

    std::fs::write(&path, IFC.replace("(800.,200.,300.)", "(850.,200.,300.)")).unwrap();
    bench.update_reference(id).unwrap();
    assert!(
        bench
            .references
            .message
            .contains(&format!("Изменено: {}", picked.global_id))
    );
    let displayed = bench.reference_scene(displayed);
    assert_eq!(bench.references.selected.as_ref(), Some(&picked));

    let mut links = bench.editor.document.project().references.clone();
    links[0].visible = false;
    links[0].placement.offset_mm = [1., 2., 3.];
    bench
        .editor
        .commit_data("Скрыть", &[Command::SetReferenceModels { links }])
        .unwrap();
    let hidden = bench.reference_scene(displayed);
    assert!(hidden.instances.is_empty());
    bench.save_project().unwrap();
    let decoded = open_bim_persistence::load(&file).unwrap();
    assert_eq!(decoded.references[0].placement.offset_mm, [1., 2., 3.]);
    assert!(!decoded.references[0].visible);
    let mut reopened = Workbench::new(Editor::new(decoded.clone()).unwrap());
    reopened.set_project_path(file.clone());
    reopened.reference_scene(Arc::new(Scene::from_project(&decoded).unwrap()));
    assert_eq!(reopened.references.loaded(id).unwrap().objects.len(), 3);
    let other_dir = dir.0.join("Копия");
    std::fs::create_dir(&other_dir).unwrap();
    let other_project = other_dir.join("Копия.obim");
    bench.save_project_as(other_project.clone()).unwrap();
    let copy = open_bim_persistence::load(&other_project).unwrap();
    assert_eq!(
        copy.references[0]
            .resolve(&other_project)
            .canonicalize()
            .unwrap(),
        path.canonicalize().unwrap(),
    );
    std::fs::remove_file(&path).unwrap();
    let mut missing = Workbench::new(Editor::new(decoded).unwrap());
    missing.set_project_path(file);
    missing.reference_scene(Arc::new(Scene::from_project(&native).unwrap()));
    assert!(
        missing
            .references
            .message
            .contains("Файл опорной модели не найден")
    );
    assert_eq!(missing.editor.document.project().references[0].id, id);
    assert_ne!(display_id, ObjectId(0));
}
