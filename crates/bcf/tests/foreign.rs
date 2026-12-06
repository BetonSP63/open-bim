use open_bim_bcf::{Version, import};
use std::process::Command;

#[test]
fn imports_buildingsmart_sample() {
    let Some(upstream) = std::env::var_os("OPEN_BIM_BCF_UPSTREAM") else {
        eprintln!("Задайте OPEN_BIM_BCF_UPSTREAM, чтобы прочитать внешний образец");
        return;
    };
    let sample = Command::new("git").arg("-C").arg(upstream).args([
        "show", "5834466b2477ac700d7a61990b4e67ec1005cc68:Test Cases/v3.0/Visualization/Single visible wall/single visible wall.bcf",
    ]).output().unwrap();
    assert!(sample.status.success());
    let imported = import(&sample.stdout).unwrap();
    assert_eq!(imported.version, Version::V30);
    assert_eq!(imported.topics.len(), 1);
    let topic = &imported.topics[0];
    assert_eq!(topic.guid, "456b122e-3c6c-480c-9f60-30b4bd47ae08");
    let view = &topic.viewpoints[0];
    assert!(view.camera.is_some());
    assert!(!view.snapshot_png.is_empty());
    assert!(!view.visibility.as_ref().unwrap().default_visible);
    assert!(!view.visibility.as_ref().unwrap().exceptions.is_empty());
}
