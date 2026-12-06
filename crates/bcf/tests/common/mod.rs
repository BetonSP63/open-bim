use open_bim_bcf::Version;
use open_bim_model::bcf::{
    ComponentVisibility, Topic, TopicComment, ViewCamera, ViewPlane, ViewProjection, Viewpoint,
};

pub fn topics(version: Version) -> Vec<Topic> {
    let guid = |i| format!("01234567-abcd-4567-8abc-{i:012x}");
    let id = "1Wq7k5BCn4afjqgF9lBh4s".to_owned();
    (0..3)
        .rev()
        .map(|i| Topic {
            guid: guid(i),
            title: format!("Замечание {i} & «коллизия»"),
            status: Some("Открыто".into()),
            topic_type: Some("Коллизия".into()),
            priority: Some("Высокий".into()),
            assigned_to: Some("test@example.invalid".into()),
            labels: vec!["КЖ".into(), "IFC".into()],
            due_date: Some("2026-12-10T00:00:00Z".into()),
            description: Some("Строка 1\r\nСтрока 2 <ось>".into()),
            creation_author: "Автор".into(),
            creation_date: "2026-12-06T08:25:00Z".into(),
            modified_author: Some("Редактор".into()),
            modified_date: Some("2026-12-07T08:25:00Z".into()),
            comments: vec![TopicComment {
                guid: guid(i * 5 + 6),
                author: "Автор".into(),
                date: "2026-12-06T08:26:00Z".into(),
                text: "Проверка <и> уточнение".into(),
                viewpoint: Some(guid(i * 5 + 4)),
                modified_date: None,
                modified_author: None,
            }],
            viewpoints: (0..2)
                .map(|j| Viewpoint {
                    guid: guid(i * 5 + 4 + j),
                    camera: Some(ViewCamera {
                        eye_m: [2.4, -13.625, 19.125],
                        direction: [0.0, 0.0, -1.0],
                        up: [0.0, 1.0, 0.0],
                        aspect_ratio: (version == Version::V30).then_some(1.75),
                        projection: if j == 0 {
                            ViewProjection::Orthogonal { height_m: 12.25 }
                        } else {
                            ViewProjection::Perspective {
                                fov_degrees: 52.125,
                            }
                        },
                    }),
                    selected: vec![id.clone()],
                    visibility: Some(ComponentVisibility {
                        default_visible: j == 0,
                        exceptions: vec![id.clone()],
                    }),
                    clipping_planes: vec![ViewPlane {
                        location_m: [0.13, 0.2, 0.3],
                        direction: [0.0, 1.0, 0.0],
                    }],
                    snapshot_png: include_bytes!("../../../../tests/fixtures/bcf/snapshot.png")
                        .to_vec(),
                })
                .collect(),
        })
        .collect()
}
