use open_bim_drawings::{Status, formwork, formwork_drawing, generate, set_mark, status, updated};
use open_bim_model::{FormPanel, ObjectId, Point3, Prop, example_steel_frame};

#[test]
fn separate_parallel_planes_and_prop_spacing_follow_the_model() {
    let mut p = example_steel_frame().unwrap();
    let host = *p.elements.keys().next().unwrap();
    for (o, u, v, w, h) in [
        ([0., 0., 2800.], [1., 0., 0.], [0., 1., 0.], 3000., 1200.),
        ([0., 0., 2800.], [1., 0., 0.], [0., 0., 1.], 1200., 200.),
        ([1200., 0., 2800.], [1., 0., 0.], [0., 0., 1.], 1800., 200.),
        ([0., 1200., 2800.], [1., 0., 0.], [0., 0., 1.], 3000., 200.),
    ] {
        p.concrete.forms.push(FormPanel {
            host,
            origin: Point3(o),
            u,
            v,
            width: w,
            height: h,
            source_size_mm: Some([3000., 1200.]),
        });
    }
    for x in [600., 1800.] {
        p.concrete.props.push(Prop {
            host,
            base: Point3([x, 600., 0.]),
            top: Point3([x, 600., 2800.]),
        });
    }
    let ff = formwork::faces(&p, &[]);
    assert_eq!(ff.len(), 3);
    assert_eq!(ff.iter().filter(|f| f.plan).count(), 1);
    assert_eq!(ff.iter().map(|f| f.panels.len()).sum::<usize>(), 4);
    assert!((ff.iter().map(|f| f.area_m2).sum::<f64>() - 4.8).abs() < 1e-9);
    let drawing = formwork_drawing(&p, ObjectId(p.next_id), vec![], "КЖ-1").unwrap();
    assert_eq!(set_mark(&drawing.kind), "КЖ");
    let g = generate(&p, &drawing).unwrap();
    assert_eq!(g.views.len(), 3);
    assert!(g.dimensions.iter().any(|d| d.values_mm == [1200.]));
    assert_eq!(
        g.views
            .iter()
            .flat_map(|v| &v.labels)
            .filter(|l| l.text.starts_with("СТ"))
            .count(),
        2
    );
    assert!(g.labels.iter().any(|l| l.text.contains("3000×1200")));
    assert_eq!(status(&p, &drawing), Status::UpToDate);
    let encoded = serde_json::to_string(&drawing).unwrap();
    assert_eq!(
        serde_json::from_str::<open_bim_model::Drawing>(&encoded).unwrap(),
        drawing
    );
    p.concrete.props[0].top.0[2] += 10.;
    assert!(matches!(status(&p, &drawing), Status::Outdated { .. }));
    let fresh = updated(&p, &drawing);
    assert_eq!(status(&p, &fresh), Status::UpToDate);
    p.elements.get_mut(&host).unwrap().name.push_str(" (изм.)");
    assert!(matches!(status(&p, &fresh), Status::Outdated { .. }));
}
