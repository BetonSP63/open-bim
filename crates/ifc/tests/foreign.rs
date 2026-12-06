//! Files of other programs: IFC2x3, metres, sections named their way or
//! written as outlines, shared (mapped) geometry, material lists, types and
//! assemblies. Sections and steels end up in the ГОСТ catalogue.
use open_bim_ifc::import;
use open_bim_model::{ElementShape, Project};

const FILE: &str = include_str!("../../../tests/fixtures/ifc/reference/foreign-ifc2x3.ifc");

fn by_name<'a>(p: &'a Project, name: &str) -> &'a open_bim_model::Element {
    p.elements.values().find(|e| e.name == name).unwrap()
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

#[test]
fn file_of_another_program_lands_in_the_gost_catalogue() {
    let (p, report) = import(FILE).unwrap();
    assert_eq!(p.name, "Проект");
    assert_eq!(report.length_scale, 1000.);
    assert_eq!(p.elements.len(), 4, "{:?}", report.issues);
    assert_eq!(report.not_imported.get("стены"), Some(&1));
    assert!(report.unmatched_profiles.is_empty(), "{report:?}");

    // Parametric section with a foreign designation.
    let beam = by_name(&p, "BEAM");
    let ElementShape::Member {
        profile, length, ..
    } = &beam.shape
    else {
        panic!()
    };
    assert_eq!(p.profiles[profile].name, "20Б1");
    assert_eq!(
        p.profiles[profile].standard.as_deref(),
        Some("ГОСТ 26020-83")
    );
    assert!((length.value() - 6000.).abs() < 1e-6);
    assert_eq!(
        report.profiles.get("I20B1_26020_83").map(String::as_str),
        Some("20Б1")
    );
    assert_eq!(p.materials[&beam.material].name, "С345 · ГОСТ 27772-2021");

    // Outline of an angle; material through the type.
    let brace = p
        .elements
        .values()
        .find(|e| e.name.contains("L100x8"))
        .unwrap();
    let ElementShape::Member {
        profile,
        length,
        frame,
        ..
    } = &brace.shape
    else {
        panic!("{:?}", brace.shape)
    };
    assert_eq!(p.profiles[profile].name, "L100×8");
    assert!((length.value() - 2500.).abs() < 1e-6);
    assert!(close(frame.origin.0, [2100., 1000., 0.]), "{frame:?}");
    assert!(close(frame.axes[0], [1., 0., 0.]) && close(frame.axes[2], [0., 0., 1.]));
    assert_eq!(p.materials[&brace.material].name, "С255 · ГОСТ 27772-2021");

    // Shared geometry placed by a transformation.
    let column = by_name(&p, "COLUMN");
    let ElementShape::Member {
        profile,
        length,
        frame,
        member_kind,
        ..
    } = &column.shape
    else {
        panic!()
    };
    assert_eq!(*member_kind, open_bim_model::MemberKind::Column);
    assert_eq!(p.profiles[profile].name, "Гн 150×100×6");
    assert!((length.value() - 3600.).abs() < 1e-6);
    assert!(close(frame.origin.0, [5000., 0., 500.]));

    let plate = by_name(&p, "PLATE");
    let ElementShape::Plate { thickness, .. } = &plate.shape else {
        panic!()
    };
    assert!((thickness.value() - 10.).abs() < 1e-9);

    // Assembly: beam and plate, the beam is the main part.
    assert_eq!(p.assemblies.len(), 1);
    let a = p.assemblies.values().next().unwrap();
    assert_eq!(a.name, "A-1");
    assert_eq!(a.main_part, beam.id);
    assert_eq!(a.members, [beam.id, plate.id].into());
    let summary = report.summary();
    assert!(
        summary.contains("балок 2, колонн 1, пластин 1, сборок 1"),
        "{summary}"
    );
    assert!(summary.contains("стены 1"), "{summary}");
}

#[test]
fn unknown_outline_keeps_its_geometry_and_bad_parts_do_not_sink_the_file() {
    // A T-shaped outline nothing in the catalogue matches, and a plate with
    // a degenerate contour.
    let text = FILE
        .replace(
            "#208=IFCPOLYLINE((#210,#211,#212,#213,#214,#215,#210));",
            "#208=IFCPOLYLINE((#210,#211,#212,#213,#210));",
        )
        .replace(
            "#407=IFCRECTANGLEPROFILEDEF(.AREA.,$,#108,0.2,0.3);",
            "#407=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#408);\n#408=IFCPOLYLINE((#109,#109,#109));",
        );
    let (p, report) = import(&text).unwrap();
    assert_eq!(p.elements.len(), 3, "{:?}", report.issues);
    assert_eq!(report.skipped, 1);
    let brace = p
        .elements
        .values()
        .find(|e| e.name.contains("L100x8"))
        .unwrap();
    assert!(matches!(brace.shape, ElementShape::Plate { .. }));
    assert!(report.unmatched_profiles.contains("L100x8"), "{report:?}");
}
