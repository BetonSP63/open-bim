use open_bim_desktop::sharing_session::SharingSession;
use open_bim_model::{ObjectId, Project, PropertyValue, example_steel_frame};
use open_bim_sharing::{Owner, SharedModel};

#[test]
fn local_copies_keep_offline_edits_and_publish_different_objects() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Сетевая модель");
    let source = example_steel_frame().unwrap();
    let ids: Vec<ObjectId> = source.elements.keys().copied().take(2).collect();
    let owner_a = Owner::new("Анна", "mac");
    let owner_b = Owner::new("Борис", "pc");
    let shared = SharedModel::create(&root, &source, &owner_a, "Начало").unwrap();
    let path_a = tmp.path().join("Рабочая копия А.obim");
    let path_b = tmp.path().join("Рабочая копия Б.obim");
    let (mut a, mut project_a) = SharingSession::open(&root, &path_a, owner_a).unwrap();
    let (b, mut project_b) = SharingSession::open(&root, &path_b, owner_b.clone()).unwrap();
    assert_ne!(project_a.next_id, project_b.next_id);

    let flag = |project: &mut Project, id: ObjectId| {
        project
            .elements
            .get_mut(&id)
            .unwrap()
            .properties
            .insert("Проверено".into(), PropertyValue::Boolean(true));
    };
    flag(&mut project_a, ids[0]);
    flag(&mut project_b, ids[1]);
    open_bim_persistence::save_atomic(&path_b, &project_b).unwrap();
    drop(b);
    let offline = tmp.path().join("Отключённая папка");
    std::fs::rename(&root, &offline).unwrap();
    let mut b = SharingSession::resume(&path_b, owner_b).unwrap().unwrap();
    assert_eq!(b.base_revision(), 1);
    assert!(b.head_revision().is_err());
    project_b = open_bim_persistence::load(&path_b).unwrap();
    std::fs::rename(&offline, &root).unwrap();

    let published_a = a.publish(&project_a, "Изменение А").unwrap();
    assert_eq!(a.base_revision(), 2);
    assert_eq!(b.head_revision().unwrap(), 2);
    let published_b = b.publish(&project_b, "Изменение Б").unwrap();
    let updated_a = a.update(&published_a).unwrap();
    assert_eq!(a.base_revision(), 3);
    assert_eq!(b.base_revision(), 3);
    let head = shared.checkout().unwrap().project;
    assert_eq!(updated_a.elements, head.elements);
    assert_eq!(published_b.elements, head.elements);
    for id in ids {
        assert_eq!(
            head.elements[&id].properties["Проверено"],
            PropertyValue::Boolean(true)
        );
    }
}

fn sidecar(path: &std::path::Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".shared.json");
    name.into()
}

#[test]
fn failed_first_copy_leaves_nothing_and_can_be_repeated() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Общая модель");
    let owner = Owner::new("Анна", "mac");
    SharedModel::create(&root, &example_steel_frame().unwrap(), &owner, "Начало").unwrap();
    // The folder of the local copy does not exist: nothing can be written.
    let missing = tmp.path().join("Нет папки").join("Копия.obim");
    assert!(SharingSession::open(&root, &missing, owner.clone()).is_err());
    assert!(!missing.exists() && !sidecar(&missing).exists());

    // A link left by an interrupted attempt does not block a new copy.
    let path = tmp.path().join("Копия.obim");
    std::fs::write(sidecar(&path), b"{}").unwrap();
    let (session, project) = SharingSession::open(&root, &path, owner.clone()).unwrap();
    assert_eq!(session.base_revision(), 1);
    assert_eq!(open_bim_persistence::load(&path).unwrap(), project);
    assert!(SharingSession::resume(&path, owner).unwrap().is_some());
}

#[test]
fn link_failure_keeps_the_local_copy_consistent_with_its_base() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Общая модель");
    let owner = Owner::new("Анна", "mac");
    let shared =
        SharedModel::create(&root, &example_steel_frame().unwrap(), &owner, "Начало").unwrap();
    let path = tmp.path().join("Копия.obim");
    let (mut session, mut project) = SharingSession::open(&root, &path, owner.clone()).unwrap();
    let before = std::fs::read(&path).unwrap();
    let id = *project.elements.keys().next().unwrap();
    project
        .elements
        .get_mut(&id)
        .unwrap()
        .properties
        .insert("Проверено".into(), PropertyValue::Boolean(true));

    // The link cannot be replaced: a directory stands in its place.
    let link = sidecar(&path);
    let saved = tmp.path().join("связь.json");
    std::fs::rename(&link, &saved).unwrap();
    std::fs::create_dir(&link).unwrap();
    assert!(session.publish(&project, "Изменение").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before, "project rolled back");
    assert_eq!(session.base_revision(), 1);

    // After the link is back the copy reopens on its old base and catches up.
    std::fs::remove_dir(&link).unwrap();
    std::fs::rename(&saved, &link).unwrap();
    let mut reopened = SharingSession::resume(&path, owner).unwrap().unwrap();
    assert_eq!(reopened.base_revision(), 1);
    let local = open_bim_persistence::load(&path).unwrap();
    let updated = reopened.update(&local).unwrap();
    let head = shared.checkout().unwrap();
    assert_eq!(reopened.base_revision(), head.revision.number);
    assert_eq!(updated.elements, head.project.elements);
    assert_eq!(
        head.project.elements[&id].properties["Проверено"],
        PropertyValue::Boolean(true)
    );
}
