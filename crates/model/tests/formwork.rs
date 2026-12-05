use open_bim_model::{FormPanel, ObjectId, Point3, Project, Prop, formwork};

#[test]
fn legacy_totals_and_stable_marks_include_rotated_equal_sizes() {
    let a = ObjectId(1);
    let b = ObjectId(2);
    let mut model = Project::default();
    for (host, width, height) in [
        (a, 500., 600.),
        (a, 600., 500.),
        (b, 1000., 300.),
        (b, 1200., 600.),
    ] {
        model.concrete.forms.push(FormPanel {
            host,
            origin: Point3([0.; 3]),
            u: [1., 0., 0.],
            v: [0., 1., 0.],
            width,
            height,
            source_size_mm: None,
        });
    }
    for (host, length) in [(a, 3400.), (a, 2400.), (b, 3400.)] {
        model.concrete.props.push(Prop {
            host,
            base: Point3([0.; 3]),
            top: Point3([0., 0., length]),
        });
    }
    let schedule = formwork::marked_schedule(&model, &[]);
    let count = schedule.panels.iter().map(|p| p.count).sum::<usize>();
    assert_eq!(count, 4);
    assert_eq!(schedule.panel_mark(&model.concrete.forms[0]), Some("Щ3"));
    assert_eq!(schedule.panel_mark(&model.concrete.forms[1]), Some("Щ3"));
    assert_eq!(schedule.panel_mark(&model.concrete.forms[2]), Some("Щ2"));
    assert_eq!(schedule.panel_mark(&model.concrete.forms[3]), Some("Щ1"));
    assert_eq!(schedule.prop_mark(&model.concrete.props[1]), Some("СТ1"));
    assert_eq!(schedule.props[1].length_mm, 3400.);
    assert_eq!(schedule.props[1].count, 2);
    assert!((schedule.total_m2 - 1.62).abs() < 1e-9);
    assert!(
        (formwork::schedule(&model)
            .iter()
            .map(|r| r.area_m2)
            .sum::<f64>()
            - schedule.total_m2)
            .abs()
            < 1e-9
    );
    assert_eq!(formwork::marked_schedule(&model, &[a]).panels[0].mark, "Щ3");
    model.concrete.forms.reverse();
    model.concrete.props.reverse();
    let repeated = formwork::marked_schedule(&model, &[]);
    assert_eq!(repeated.panels, schedule.panels);
    assert_eq!(repeated.props, schedule.props);
}
