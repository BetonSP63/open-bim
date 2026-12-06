use open_bim_ifc::reference::{decode, file_crs};
use open_bim_model::{Project, ReferenceCrs, ReferencePlacement};

const SHARED: &str = include_str!("../../../tests/fixtures/ifc/reference/shared.ifc");
const FOREIGN: &[u8] = include_bytes!("../../../tests/fixtures/ifc/reference/foreign-ifc2x3.ifc");

#[test]
fn loads_our_ifc4_and_ifc43_and_foreign_ifc2x3() {
    let host = Project::default();
    for (bytes, meshed) in [
        (
            include_bytes!("../../../tests/fixtures/ifc/steel-frame.ifc").as_slice(),
            7,
        ),
        (
            include_bytes!("../../../tests/fixtures/ifc/ifc4x3/steel-frame.ifc").as_slice(),
            7,
        ),
        (FOREIGN, 4),
    ] {
        let scene = decode(bytes, &host, ReferencePlacement::default()).unwrap();
        assert_eq!(
            scene
                .objects
                .values()
                .filter(|o| !o.mesh.triangles.is_empty())
                .count(),
            meshed,
            "{:?}",
            scene.report
        );
        assert!(scene.report[0].contains("треугольников"));
    }
    assert!(host.elements.is_empty());
}

#[test]
fn shared_crs_rotation_and_distinct_update_by_global_id() {
    let crs = file_crs(SHARED.as_bytes()).unwrap().unwrap();
    assert_eq!(crs.name, "EPSG:32637");
    assert_eq!(crs.scale, 1.);
    let host = Project {
        reference_crs: Some(ReferenceCrs {
            origin_mm: [499_998_000., 6_000_001_000., 199_900.],
            x_axis: [1., 0.],
            ..crs
        }),
        ..Default::default()
    };
    let placement = ReferencePlacement::default();
    let scene = decode(SHARED.as_bytes(), &host, placement).unwrap();
    let o = &scene.objects["0000000000000000000033"];
    assert_eq!(o.storey.as_deref(), Some("Этаж 1"));
    assert_eq!(o.properties["Pset_WallCommon.FireRating"], "REI 60");
    for (actual, expected) in o.mesh.positions[0].into_iter().zip([1800., -200., 400.]) {
        assert!((actual - expected).abs() <= 0.1);
    }
    let edited = SHARED
        .replace("(800.,200.,300.)", "(850.,200.,300.)")
        .replace("0000000000000000000034", "0000000000000000000036");
    let updated = decode(edited.as_bytes(), &host, placement).unwrap();
    let difference = scene.diff(&updated);
    assert_eq!(difference.changed, ["0000000000000000000033".into()].into());
    assert_eq!(difference.removed, ["0000000000000000000034".into()].into());
    assert_eq!(difference.added, ["0000000000000000000036".into()].into());
    assert_eq!(
        scene.objects["0000000000000000000035"].geometry_hash,
        updated.objects["0000000000000000000035"].geometry_hash
    );

    let distant = Project {
        reference_crs: Some(ReferenceCrs {
            origin_mm: [0.; 3],
            x_axis: [1., 0.],
            scale: 1.,
            name: "EPSG:32637".into(),
        }),
        ..Default::default()
    };
    let shared = decode(SHARED.as_bytes(), &distant, placement).unwrap();
    assert!(shared.needs_alignment_choice());
    let local = decode(
        SHARED.as_bytes(),
        &distant,
        ReferencePlacement {
            align_origin: true,
            ..placement
        },
    )
    .unwrap();
    assert_eq!(
        local.objects["0000000000000000000033"].mesh.positions[0],
        [-200., 800., 300.]
    );
}

#[test]
fn large_tessellation_keeps_shared_vertices() {
    let triangles = "(1,2,3),".repeat(49_999) + "(1,2,3)";
    let input = SHARED.replace("((1,2,3))", &format!("({triangles})"));
    let file = decode(
        input.as_bytes(),
        &Project::default(),
        ReferencePlacement::default(),
    )
    .unwrap();
    let m = &file.objects["0000000000000000000033"].mesh;
    assert_eq!(m.positions.len(), 3);
    assert_eq!(m.triangles.len(), 50_000);
}

#[test]
fn faceted_polygonal_clipping_and_bbox_fallback() {
    let items = "
#51=IFCCARTESIANPOINT((0.,0.,0.));
#52=IFCCARTESIANPOINT((1000.,0.,0.));
#53=IFCCARTESIANPOINT((0.,1000.,0.));
#54=IFCPOLYLOOP((#51,#52,#53));
#55=IFCFACEOUTERBOUND(#54,.T.);
#56=IFCFACE((#55));
#57=IFCCLOSEDSHELL((#56));
#58=IFCFACETEDBREP(#57);
#61=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1000.,0.,0.),(1000.,1000.,0.),(0.,1000.,0.)));
#62=IFCINDEXEDPOLYGONALFACE((1,2,3,4));
#63=IFCPOLYGONALFACESET(#61,.F.,(#62),$);
#64=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#63,#99);
#65=IFCBOUNDINGBOX(#51,1000.,1000.,1000.);
#66=IFCSHAPEREPRESENTATION(#2,'Box','BoundingBox',(#65));
#67=IFCSHAPEREPRESENTATION(#2,'Body','Brep',(#58));
#68=IFCPRODUCTDEFINITIONSHAPE($,$,(#67));
#69=IFCBEAM('0000000000000000000069',$,'Brep',$,$,#24,#68,$,.BEAM.);
#98=IFCUNKNOWNGEOMETRY();
";
    let p = Project::default();
    let input = SHARED
        .replace("ENDSEC;\nEND-ISO", &format!("{items}ENDSEC;\nEND-ISO"))
        .replace("Tessellation',(#11)", "Tessellation',(#64)");
    let scene = decode(input.as_bytes(), &p, ReferencePlacement::default()).unwrap();
    assert_eq!(
        scene.objects["0000000000000000000033"].mesh.triangles.len(),
        2
    );
    assert_eq!(
        scene.objects["0000000000000000000069"].mesh.triangles.len(),
        1
    );
    assert!(
        scene
            .report
            .iter()
            .any(|r| r.contains("IfcBooleanClippingResult"))
    );
    let boxed = input
        .replace("Tessellation',(#64)", "Tessellation',(#98)")
        .replace(
            "#13=IFCPRODUCTDEFINITIONSHAPE($,$,(#12));",
            "#13=IFCPRODUCTDEFINITIONSHAPE($,$,(#12,#66));",
        );
    let scene = decode(boxed.as_bytes(), &p, ReferencePlacement::default()).unwrap();
    assert_eq!(
        scene.objects["0000000000000000000033"].mesh.triangles.len(),
        12
    );
    assert!(scene.report.iter().any(|r| r.contains("IfcBoundingBox")));
}

#[test]
fn unchanged_clash_key_survives_reload() {
    use open_bim_coordination::{ReferenceObstacle, check_references};
    use open_bim_model::{
        Element, ElementShape, Frame, LengthMm, ObjectId, Point3, ReferenceObjectId,
    };
    let mut p = Project::default();
    p.elements.insert(
        ObjectId(8),
        Element {
            id: ObjectId(8),
            name: "Плита".into(),
            material: ObjectId(1),
            shape: ElementShape::Plate {
                contour: vec![[100., 100.], [200., 100.], [200., 200.], [100., 200.]],
                thickness: LengthMm::new(200.).unwrap(),
                frame: Frame {
                    origin: Point3([0., 0., -100.]),
                    ..Default::default()
                },
            },
            properties: Default::default(),
        },
    );
    p.next_id = 9;
    let before = decode(SHARED.as_bytes(), &p, ReferencePlacement::default()).unwrap();
    let modified = SHARED
        .replace("(800.,200.,300.)", "(850.,200.,300.)")
        .replace("0000000000000000000034", "0000000000000000000036");
    let after = decode(modified.as_bytes(), &p, ReferencePlacement::default()).unwrap();
    let check = |s: &open_bim_ifc::reference::ReferenceScene| {
        let obstacles = s.objects.iter().map(|(guid, o)| ReferenceObstacle {
            key: ReferenceObjectId {
                reference: ObjectId(9),
                global_id: guid.clone(),
            },
            positions: &o.mesh.positions,
            triangles: &o.mesh.triangles,
        });
        check_references(&p, obstacles).unwrap()
    };
    let before = check(&before);
    let after = check(&after);
    let id = "0000000000000000000035";
    assert_eq!(
        before.iter().find(|c| c.obstacle.global_id == id).unwrap(),
        after.iter().find(|c| c.obstacle.global_id == id).unwrap()
    );
}
