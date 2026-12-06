//! NC corpus read back by an independent DSTV reader.
//!
//! `tests/fixtures/nc/corpus/` holds `.nc1` files written from models (the
//! steel release model, cuts, slotted holes, pockets, bent plates) and an
//! `.expected.json` sibling per file. The expected machining is worked out
//! here from the model geometry (profile, hole frames, cut boxes, bend
//! parameters) and the face conventions of `docs/help/nc-dstv.md`, never from
//! what `open-bim-nc` computed. Every corpus file is then parsed by the `dstv`
//! crate (MIT, a dev-dependency only) and compared with the expected values
//! within 0.01 mm / 0.01°. `tests/nc_flow/verify.py` repeats the check with
//! the Python `dstvparser`. `OPEN_BIM_BLESS=1` rewrites the corpus.
use dstv::prelude::{CodeProfile, Dstv, DstvElementType, PartFace};
use open_bim_model::{
    Detail, DetailKind, Element, ElementShape, Frame, LengthMm, MemberKind, ObjectId, Point3,
    Profile, ProfileShape, Project, SweptPart,
};
use open_bim_nc::part_file;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TOL: f64 = 0.01;
const I_SECTION: ObjectId = ObjectId(2);

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/nc/corpus")
}

/// One corpus file: the part, how its file is named and what it must hold.
struct Case {
    name: String,
    source: String,
    project: Project,
    part: ObjectId,
    mark: String,
    quantity: usize,
    expected: Value,
}

// ---------------------------------------------------------------- models

fn add_element(project: &mut Project, name: &str, shape: ElementShape) -> ObjectId {
    let id = project.allocate_id().unwrap();
    project.elements.insert(
        id,
        Element {
            id,
            name: name.into(),
            material: ObjectId(1),
            shape,
            properties: BTreeMap::new(),
        },
    );
    id
}

fn beam(project: &mut Project, length: f64) -> ObjectId {
    add_element(
        project,
        "Balka",
        ElementShape::Member {
            member_kind: MemberKind::Beam,
            profile: I_SECTION,
            length: LengthMm::new(length).unwrap(),
            frame: Frame::default(),
            position: Default::default(),
        },
    )
}

fn sheet(project: &mut Project, contour: Vec<[f64; 2]>, thickness: f64) -> ObjectId {
    add_element(
        project,
        "List",
        ElementShape::Plate {
            contour,
            thickness: LengthMm::new(thickness).unwrap(),
            frame: Frame::default(),
        },
    )
}

fn detail(project: &mut Project, kind: DetailKind) {
    let id = project.allocate_id().unwrap();
    project.details.insert(id, Detail { id, kind });
}

fn hole(part: ObjectId, origin: [f64; 3], axes: [[f64; 3]; 3], d: f64, depth: f64) -> DetailKind {
    DetailKind::Hole {
        part,
        frame: Frame {
            origin: Point3(origin),
            axes,
        },
        diameter: d,
        depth,
        slot: 0.0,
    }
}

fn i_dims(project: &Project) -> (f64, f64, f64, f64) {
    let ProfileShape::ISection {
        height,
        width,
        web,
        flange,
    } = project.profiles[&I_SECTION].shape
    else {
        panic!("I-section fixture required")
    };
    (height, width, flange, web)
}

// ------------------------------------------------- expected from geometry

fn r(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn pt(p: [f64; 2]) -> Value {
    json!([r(p[0]), r(p[1])])
}

/// Header fields DSTV 7 (p. 9) asks for, from the profile of the model.
fn member_header(project: &Project, id: ObjectId, length: f64, angles: [f64; 4]) -> Value {
    let ElementShape::Member { profile, .. } = &project.elements[&id].shape else {
        unreachable!()
    };
    let profile = &project.profiles[profile];
    let shape = &profile.shape;
    let (code, h, b, tf, tw) = match *shape {
        ProfileShape::ISection {
            height,
            width,
            web,
            flange,
        } => ("I", height, width, flange, web),
        ProfileShape::Channel {
            height,
            width,
            web,
            flange,
        } => ("U", height, width, flange, web),
        ProfileShape::Angle {
            height,
            width,
            thickness,
        } => ("L", height, width, thickness, thickness),
        ProfileShape::CircularHollow {
            diameter,
            thickness,
        } => ("RU", diameter, diameter, thickness, thickness),
        ProfileShape::RectangularHollow {
            height,
            width,
            thickness,
        } => ("M", height, width, thickness, thickness),
        ProfileShape::Rectangle { height, width } => ("B", height, width, width, width),
        _ => unreachable!("no DSTV code"),
    };
    let density = project.materials[&project.elements[&id].material].density_kg_m3;
    json!({
        "code": code,
        "length": r(length),
        "height": h,
        "width": b,
        "flange": tf,
        "web": tw,
        "mass_per_m": r(profile.area_mm2().unwrap() * density / 1e6),
        "angles": angles.map(r),
    })
}

/// Hole on a member without end cuts: the face from the hole axis, `x`
/// along the member, `y` per `docs/help/nc-dstv.md` (web and back wall from
/// the underside, flanges from the −x edge).
fn member_hole(shape: &ProfileShape, origin: [f64; 3], axis: [f64; 3], d: f64) -> Option<Value> {
    let (h, b) = match *shape {
        ProfileShape::ISection { height, width, .. }
        | ProfileShape::Channel { height, width, .. }
        | ProfileShape::Angle { height, width, .. }
        | ProfileShape::RectangularHollow { height, width, .. }
        | ProfileShape::Rectangle { height, width } => (height, width),
        // Holes in round tubes are not written (docs/help/nc-dstv.md).
        _ => return None,
    };
    let face = if axis[0].abs() > 0.999 {
        if matches!(shape, ProfileShape::RectangularHollow { .. }) && origin[0] > 0.0 {
            "h"
        } else {
            "v"
        }
    } else if axis[1].abs() > 0.999 {
        if origin[1] > 0.0 { "o" } else { "u" }
    } else {
        return None;
    };
    let y = if face == "v" || face == "h" {
        origin[1] + h / 2.0
    } else {
        origin[0] + b / 2.0
    };
    Some(json!({"face": face, "x": r(origin[2]), "y": r(y), "d": d, "depth": 0.0}))
}

/// A plate lies with its long side along x; a tall plate turns a quarter
/// clockwise. Returns the map from model x, y to file x, y.
fn plate_map(contour: &[[f64; 2]]) -> impl Fn([f64; 2]) -> [f64; 2] + use<> {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in contour {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let tall = hi[1] - lo[1] > hi[0] - lo[0];
    move |p: [f64; 2]| {
        if tall {
            [p[1] - lo[1], hi[0] - p[0]]
        } else {
            [p[0] - lo[0], p[1] - lo[1]]
        }
    }
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    (0..points.len())
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn contour(face: &str, inner: bool, mut points: Vec<[f64; 2]>) -> Value {
    // Outer contours counter-clockwise, inner ones clockwise (DSTV 7, p. 13).
    if (signed_area(&points) < 0.0) != inner {
        points.reverse();
    }
    json!({"face": face, "inner": inner, "points": points.into_iter().map(pt).collect::<Vec<_>>()})
}

/// A slotted or rectangular hole as DSTV 7 (p. 10) places it: the centre of
/// the first circle, the run `b` along the angle and `h` across it.
fn l_hole(face: &str, middle: [f64; 2], d: f64, depth: f64, b: f64, h: f64, angle: f64) -> Value {
    let (s, c) = angle.to_radians().sin_cos();
    json!({
        "face": face,
        "x": r(middle[0] - (b * c - h * s) / 2.0),
        "y": r(middle[1] - (b * s + h * c) / 2.0),
        "d": d, "depth": depth, "b": b, "h": h, "angle": angle,
    })
}

fn expected(header: Value, holes: Vec<Value>, slots: Vec<Value>, contours: Vec<Value>) -> Value {
    json!({
        "header": header,
        "holes": holes,
        "slots": slots,
        "contours": contours,
        "bends": [],
    })
}

// ------------------------------------------------------------------ cases

fn release_cases() -> Vec<Case> {
    let project = open_bim_persistence::load(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/steel_release/source.obim"),
    )
    .unwrap();
    let numbering = open_bim_numbering::number(&project).unwrap();
    let mut by_mark: BTreeMap<&String, Vec<ObjectId>> = BTreeMap::new();
    for (id, mark) in &numbering.parts {
        by_mark.entry(mark).or_default().push(*id);
    }
    let mut cases = Vec::new();
    for (mark, ids) in by_mark {
        let id = ids[0];
        let element = &project.elements[&id];
        let holes_of = || {
            project.details.values().filter_map(|d| match d.kind {
                DetailKind::Hole {
                    part,
                    frame,
                    diameter,
                    ..
                } if part == id => Some((frame, diameter)),
                _ => None,
            })
        };
        let value = match &element.shape {
            ElementShape::Member {
                profile, length, ..
            } => {
                let shape = &project.profiles[profile].shape;
                if matches!(
                    shape,
                    ProfileShape::Polygon { .. } | ProfileShape::Welded { .. }
                ) {
                    continue;
                }
                let holes = holes_of()
                    .filter_map(|(f, d)| member_hole(shape, f.origin.0, f.axes[2], d))
                    .collect();
                expected(
                    member_header(&project, id, length.value(), [0.0; 4]),
                    holes,
                    Vec::new(),
                    Vec::new(),
                )
            }
            ElementShape::Plate {
                contour: outline,
                thickness,
                ..
            } => {
                let map = plate_map(outline);
                let points: Vec<[f64; 2]> = outline.iter().map(|p| map(*p)).collect();
                let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                for p in &points {
                    for k in 0..2 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
                let holes = holes_of()
                    .map(|(f, d)| {
                        let p = map([f.origin.0[0], f.origin.0[1]]);
                        json!({"face": "v", "x": r(p[0]), "y": r(p[1]), "d": d, "depth": 0.0})
                    })
                    .collect();
                let t = thickness.value();
                expected(
                    json!({
                        "code": "B", "length": r(hi[0] - lo[0]), "height": r(hi[1] - lo[1]),
                        "width": t, "flange": t, "web": t,
                    }),
                    holes,
                    Vec::new(),
                    vec![contour("v", false, points)],
                )
            }
        };
        let stem: String = mark
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        cases.push(Case {
            name: format!("release_{stem}_{}", id.0),
            source: format!("tests/fixtures/steel_release/source.obim, part {}", id.0),
            project: project.clone(),
            part: id,
            mark: mark.clone(),
            quantity: ids.len(),
            expected: value,
        });
    }
    cases
}

fn skew_case() -> Case {
    let mut project = Project::default();
    let id = beam(&mut project, 3000.0);
    let (h, ..) = i_dims(&project);
    // Start cut 15° in the web plane through the axis at z = 100.
    let a = 15f64.to_radians();
    detail(
        &mut project,
        DetailKind::PlaneCut {
            part: id,
            normal: [0.0, -a.sin(), -a.cos()],
            offset: -a.cos() * 100.0,
        },
    );
    // The top edge reaches furthest back: z = 100 − (h/2)·tan a is x = 0.
    let start = 100.0 - h / 2.0 * a.tan();
    let length = 3000.0 - start;
    let header = member_header(&project, id, length, [15.0, 0.0, 0.0, 0.0]);
    let web = vec![[0.0, h], [h * a.tan(), 0.0], [length, 0.0], [length, h]];
    Case {
        name: "skew_web_start".into(),
        source: "crates/nc/tests/cuts.rs: skewed_end_cut_gives_header_angle_length_and_web_contour"
            .into(),
        expected: expected(
            header,
            Vec::new(),
            Vec::new(),
            vec![contour("v", false, web)],
        ),
        project,
        part: id,
        mark: "S1".into(),
        quantity: 1,
    }
}

fn cope_case() -> Case {
    let mut project = Project::default();
    let id = beam(&mut project, 3000.0);
    let (h, b, tf, _) = i_dims(&project);
    let cope = (50.0, 100.0); // depth below the top, length from the start
    detail(
        &mut project,
        DetailKind::BoxCut {
            part: id,
            origin: Point3([-b, h / 2.0 - cope.0, -1.0]),
            size: [2.0 * b, cope.0 + 10.0, cope.1 + 1.0],
        },
    );
    // Web opening 200 × 100 around the axis at z = 1000…1200.
    detail(
        &mut project,
        DetailKind::BoxCut {
            part: id,
            origin: Point3([-20.0, -50.0, 1000.0]),
            size: [40.0, 100.0, 200.0],
        },
    );
    let down = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
    let across = [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
    // Flange hole from the top at z = 2500, 40 mm from the +x edge; web hole.
    let flange_hole = [b / 2.0 - 40.0, h / 2.0 + 1.0, 2500.0];
    detail(&mut project, hole(id, flange_hole, down, 22.0, tf + 2.0));
    let web_hole = [-10.0, 60.0, 2000.0];
    detail(&mut project, hole(id, web_hole, across, 18.0, 20.0));
    let shape = project.profiles[&I_SECTION].shape.clone();
    let holes = vec![
        member_hole(&shape, flange_hole, down[2], 22.0).unwrap(),
        member_hole(&shape, web_hole, across[2], 18.0).unwrap(),
    ];
    let l = 3000.0;
    let contours = vec![
        contour(
            "v",
            false,
            vec![
                [0.0, 0.0],
                [l, 0.0],
                [l, h],
                [cope.1, h],
                [cope.1, h - cope.0],
                [0.0, h - cope.0],
            ],
        ),
        contour(
            "o",
            false,
            vec![[cope.1, 0.0], [l, 0.0], [l, b], [cope.1, b]],
        ),
        contour(
            "v",
            true,
            vec![
                [1000.0, h / 2.0 - 50.0],
                [1200.0, h / 2.0 - 50.0],
                [1200.0, h / 2.0 + 50.0],
                [1000.0, h / 2.0 + 50.0],
            ],
        ),
    ];
    Case {
        name: "cope_opening_holes".into(),
        source: "crates/nc/tests/cuts.rs: cope and web opening, plus flange and web holes".into(),
        expected: expected(
            member_header(&project, id, l, [0.0; 4]),
            holes,
            Vec::new(),
            contours,
        ),
        project,
        part: id,
        mark: "C1".into(),
        quantity: 2,
    }
}

fn slot_case() -> Case {
    let mut project = Project::default();
    let outline = vec![[0.0, 0.0], [400.0, 0.0], [400.0, 200.0], [0.0, 200.0]];
    let id = sheet(&mut project, outline.clone(), 12.0);
    let z = [0.0, 0.0, 1.0];
    let mut slots = Vec::new();
    for (at, x_axis, angle) in [
        ([100.0, 100.0], [1.0, 0.0, 0.0], 0.0),
        ([300.0, 100.0], [0.0, 1.0, 0.0], 90.0),
    ] {
        let y_axis = [-x_axis[1], x_axis[0], 0.0];
        detail(
            &mut project,
            DetailKind::Hole {
                part: id,
                frame: Frame {
                    origin: Point3([at[0], at[1], -10.0]),
                    axes: [x_axis, y_axis, z],
                },
                diameter: 22.0,
                depth: 40.0,
                slot: 30.0,
            },
        );
        slots.push(l_hole("v", at, 22.0, 0.0, 30.0, 0.0, angle));
    }
    detail(
        &mut project,
        hole(
            id,
            [200.0, 50.0, -10.0],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], z],
            18.0,
            40.0,
        ),
    );
    let holes = vec![json!({"face": "v", "x": 200.0, "y": 50.0, "d": 18.0, "depth": 0.0})];
    Case {
        name: "plate_slots".into(),
        source: "crates/nc/tests/cuts.rs: slotted_holes_go_to_bo_with_length_and_angle".into(),
        expected: expected(
            json!({"code": "B", "length": 400.0, "height": 200.0, "width": 12.0, "flange": 12.0, "web": 12.0}),
            holes,
            slots,
            vec![contour("v", false, outline)],
        ),
        project,
        part: id,
        mark: "P1".into(),
        quantity: 1,
    }
}

fn pocket_case() -> Case {
    let mut project = Project::default();
    let id = beam(&mut project, 3000.0);
    let (h, b, tf, _) = i_dims(&project);
    // Blind hole 3 mm deep from the top of the top flange.
    detail(
        &mut project,
        hole(
            id,
            [25.0, h / 2.0, 500.0],
            [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
            12.0,
            3.0,
        ),
    );
    // Notch 3 mm deep at the +x flange edge, 40 wide, 100 long.
    detail(
        &mut project,
        DetailKind::BoxCut {
            part: id,
            origin: Point3([b / 2.0 - 40.0, h / 2.0 - 3.0, 800.0]),
            size: [100.0, 10.0, 100.0],
        },
    );
    // Closed pocket 4 mm deep in the bottom flange from below.
    detail(
        &mut project,
        DetailKind::BoxCut {
            part: id,
            origin: Point3([-b / 2.0 + 10.0, -h / 2.0 - 1.0, 1000.0]),
            size: [30.0, 5.0, 60.0],
        },
    );
    // Pocket 2 mm deep right above the web: the web face stays whole.
    detail(
        &mut project,
        DetailKind::BoxCut {
            part: id,
            origin: Point3([-20.0, h / 2.0 - 2.0, 1500.0]),
            size: [40.0, 10.0, 50.0],
        },
    );
    assert!(4.0 < tf);
    let holes =
        vec![json!({"face": "o", "x": 500.0, "y": r(25.0 + b / 2.0), "d": 12.0, "depth": 3.0})];
    let slots = vec![
        l_hole("o", [850.0, b - 20.0], 0.0, 3.0, 100.0, 40.0, 0.0),
        l_hole("o", [1525.0, b / 2.0], 0.0, 2.0, 50.0, 40.0, 0.0),
        l_hole("u", [1030.0, 25.0], 0.0, 4.0, 60.0, 30.0, 0.0),
    ];
    Case {
        name: "beam_blind_hole_pockets".into(),
        source: "crates/nc/tests/cuts.rs: pockets through part of a flange (#104), web band (#105)"
            .into(),
        expected: expected(
            member_header(&project, id, 3000.0, [0.0; 4]),
            holes,
            slots,
            Vec::new(),
        ),
        project,
        part: id,
        mark: "K1".into(),
        quantity: 1,
    }
}

fn rotated_pocket_case() -> Case {
    let mut project = Project::default();
    let outline = vec![[0.0, 0.0], [400.0, 0.0], [400.0, 200.0], [0.0, 200.0]];
    let id = sheet(&mut project, outline.clone(), 12.0);
    let (s, c) = 30f64.to_radians().sin_cos();
    let rect = [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)]
        .map(|(x, y)| [x * c - y * s, x * s + y * c])
        .to_vec();
    detail(
        &mut project,
        DetailKind::PrismCut {
            part: id,
            frame: Frame {
                origin: Point3([200.0, 100.0, 10.0]),
                ..Default::default()
            },
            contour: rect,
            length: 5.0,
        },
    );
    Case {
        name: "plate_rotated_pocket".into(),
        source: "crates/nc/tests/cuts.rs: rotated_rectangular_pocket_in_a_plate_keeps_its_angle"
            .into(),
        expected: expected(
            json!({"code": "B", "length": 400.0, "height": 200.0, "width": 12.0, "flange": 12.0, "web": 12.0}),
            Vec::new(),
            vec![l_hole("v", [200.0, 100.0], 0.0, 2.0, 40.0, 20.0, 30.0)],
            vec![contour("v", false, outline)],
        ),
        project,
        part: id,
        mark: "P2".into(),
        quantity: 1,
    }
}

/// Bent plate per `docs/swept-parts.md`: legs to the tangent points, the
/// developed length on the middle surface `L1 + L2 + (R + t/2)·|angle|`.
fn bent_case(name: &str, width: f64, angle_deg: f64, holes: bool) -> Case {
    let (l1, l2, radius, t) = (200.0, 150.0, 30.0, 10.0);
    let angle = angle_deg.to_radians();
    let mut project = Project::default();
    let id = sheet(
        &mut project,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, width], [0.0, width]],
        t,
    );
    project.swept_parts.insert(
        id,
        SweptPart::BentPlate {
            width,
            first_length: l1,
            second_length: l2,
            radius,
            angle,
        },
    );
    let allowance = (radius + t / 2.0) * angle.abs();
    let developed = l1 + l2 + allowance;
    let station = l1 + allowance / 2.0;
    let mut expected_holes = Vec::new();
    if holes {
        // Leg 1 runs along +x up to the origin; leg 2 starts at
        // (R·|sin a|, ±R·(1 − cos a)) along (cos a, sin a); the material lies
        // on the right of the run, (sin a, −cos a).
        let first = [-60.0, 0.1, 40.0];
        detail(
            &mut project,
            hole(
                id,
                first,
                [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
                12.0,
                10.2,
            ),
        );
        let (s, c) = angle.sin_cos();
        let start2 = [radius * s.abs(), angle.signum() * radius * (1.0 - c)];
        let along = 50.0;
        let second = [
            start2[0] + along * c - 0.1 * s,
            start2[1] + along * s + 0.1 * c,
            55.0,
        ];
        detail(
            &mut project,
            hole(
                id,
                second,
                [[c, s, 0.0], [0.0, 0.0, 1.0], [s, -c, 0.0]],
                12.0,
                10.2,
            ),
        );
        expected_holes.push(
            json!({"face": "v", "x": r(first[0] + l1), "y": first[2], "d": 12.0, "depth": 0.0}),
        );
        expected_holes.push(json!({"face": "v", "x": r(l1 + allowance + along), "y": second[2], "d": 12.0, "depth": 0.0}));
    }
    // KA (DSTV 7, p. 18): both ends of the axis on the flat stock, the signed
    // angle and the inner radius. Stock wider than long turns a quarter.
    let (length, height, bend) = if width > developed {
        let y = developed - station;
        (width, developed, [0.0, y, width, y])
    } else {
        (developed, width, [station, 0.0, station, width])
    };
    let mut value = expected(
        json!({"code": "B", "length": r(length), "height": r(height), "width": t, "flange": t, "web": t}),
        expected_holes,
        Vec::new(),
        vec![contour(
            "v",
            false,
            vec![[0.0, 0.0], [length, 0.0], [length, height], [0.0, height]],
        )],
    );
    value["bends"] = json!([{
        "x1": r(bend[0]), "y1": r(bend[1]), "x2": r(bend[2]), "y2": r(bend[3]),
        "angle": angle_deg, "radius": radius,
    }]);
    Case {
        name: name.into(),
        source: "crates/nc/tests/swept.rs: bent plate 100 × 10, legs 200 and 150, R 30".into(),
        expected: value,
        project,
        part: id,
        mark: "G1".into(),
        quantity: 1,
    }
}

/// Channel and rectangular tube with holes on every wall: header codes U
/// and M, faces v, o, u and h.
fn section_case(name: &str, shape: ProfileShape) -> Case {
    let mut project = Project::default();
    let profile = project.allocate_id().unwrap();
    project.profiles.insert(
        profile,
        Profile {
            id: profile,
            name: format!("{name} profile"),
            shape: shape.clone(),
            source: "test".into(),
            standard: None,
            area_mm2: None,
        },
    );
    let id = add_element(
        &mut project,
        "Profil",
        ElementShape::Member {
            member_kind: MemberKind::Beam,
            profile,
            length: LengthMm::new(2000.0).unwrap(),
            frame: Frame::default(),
            position: Default::default(),
        },
    );
    let (h, b) = match shape {
        ProfileShape::Channel { height, width, .. }
        | ProfileShape::RectangularHollow { height, width, .. } => (height, width),
        _ => unreachable!(),
    };
    let tube = matches!(shape, ProfileShape::RectangularHollow { .. });
    // (origin, hole axis) with the axis entering the wall from outside.
    let mut placed: Vec<([f64; 3], [f64; 3])> = vec![
        ([-b / 2.0 - 1.0, 30.0, 300.0], [1.0, 0.0, 0.0]),
        ([b / 2.0 - 25.0, h / 2.0 + 1.0, 700.0], [0.0, -1.0, 0.0]),
        ([-b / 2.0 + 30.0, -h / 2.0 - 1.0, 1100.0], [0.0, 1.0, 0.0]),
    ];
    if tube {
        placed.push(([b / 2.0 + 1.0, -20.0, 1500.0], [-1.0, 0.0, 0.0]));
    }
    let mut holes = Vec::new();
    for (origin, axis) in placed {
        let side = [axis[1].abs(), axis[0].abs(), 0.0];
        let first = [
            side[1] * axis[2] - side[2] * axis[1],
            side[2] * axis[0] - side[0] * axis[2],
            side[0] * axis[1] - side[1] * axis[0],
        ];
        detail(
            &mut project,
            hole(id, origin, [side, first, axis], 18.0, 16.0),
        );
        holes.push(member_hole(&shape, origin, axis, 18.0).unwrap());
    }
    Case {
        name: name.into(),
        source: "holes on every wall of a channel / rectangular tube".into(),
        expected: expected(
            member_header(&project, id, 2000.0, [0.0; 4]),
            holes,
            Vec::new(),
            Vec::new(),
        ),
        project,
        part: id,
        mark: name.to_uppercase(),
        quantity: 1,
    }
}

fn cases() -> Vec<Case> {
    let mut all = release_cases();
    all.push(skew_case());
    all.push(cope_case());
    all.push(section_case(
        "channel_holes",
        ProfileShape::Channel {
            height: 200.0,
            width: 75.0,
            web: 6.0,
            flange: 10.0,
        },
    ));
    all.push(section_case(
        "rhs_holes",
        ProfileShape::RectangularHollow {
            height: 150.0,
            width: 100.0,
            thickness: 6.0,
        },
    ));
    all.push(slot_case());
    all.push(pocket_case());
    all.push(rotated_pocket_case());
    all.push(bent_case("bent_plate_holes", 100.0, 90.0, true));
    all.push(bent_case("bent_plate_negative", 100.0, -90.0, false));
    all.push(bent_case("bent_plate_wide", 1000.0, 90.0, false));
    all
}

// ------------------------------------------------------------ comparison

fn face(f: &PartFace) -> &'static str {
    match f {
        PartFace::Front => "v",
        PartFace::Top => "o",
        PartFace::Bottom => "u",
        PartFace::Behind => "h",
    }
}

fn code(c: &CodeProfile) -> &'static str {
    match c {
        CodeProfile::I => "I",
        CodeProfile::L => "L",
        CodeProfile::U => "U",
        CodeProfile::B => "B",
        CodeProfile::RU => "RU",
        CodeProfile::RO => "RO",
        CodeProfile::M => "M",
        CodeProfile::C => "C",
        CodeProfile::T => "T",
        CodeProfile::SO => "SO",
    }
}

fn num(v: &Value, key: &str) -> f64 {
    v[key]
        .as_f64()
        .unwrap_or_else(|| panic!("{key} missing in {v}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOL + 1e-9
}

/// Records read by the reader against the expected ones, as multisets.
fn same_records(what: &str, got: Vec<Vec<f64>>, want: Vec<Vec<f64>>, errors: &mut Vec<String>) {
    let mut left = got.clone();
    for w in &want {
        match left
            .iter()
            .position(|g| g.len() == w.len() && g.iter().zip(w).all(|(a, b)| near(*a, *b)))
        {
            Some(i) => {
                left.remove(i);
            }
            None => errors.push(format!("{what}: expected {w:?} not read; read {got:?}")),
        }
    }
    for g in left {
        errors.push(format!("{what}: unexpected {g:?}"));
    }
}

fn face_code(f: &str) -> f64 {
    match f {
        "v" => 0.0,
        "o" => 1.0,
        "u" => 2.0,
        _ => 3.0,
    }
}

/// Cyclic comparison of a closed contour (the reader keeps the repeated
/// first point at the end).
fn same_loop(got: &[[f64; 2]], want: &[[f64; 2]]) -> bool {
    let mut got = got.to_vec();
    if got.len() > 1
        && near(got[0][0], got[got.len() - 1][0])
        && near(got[0][1], got[got.len() - 1][1])
    {
        got.pop();
    }
    got.len() == want.len()
        && (0..got.len()).any(|shift| {
            (0..got.len()).all(|i| {
                let (g, w) = (got[(i + shift) % got.len()], want[i]);
                near(g[0], w[0]) && near(g[1], w[1])
            })
        })
}

fn check(text: &str, expected: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let dstv = match Dstv::from_str(text) {
        Ok(d) => d,
        Err(e) => return vec![format!("reader: {e:?}")],
    };
    let h = &dstv.header;
    let e = &expected["header"];
    if code(&h.code_profile) != e["code"].as_str().unwrap() {
        errors.push(format!(
            "profile code {:?} != {}",
            h.code_profile, e["code"]
        ));
    }
    for (name, got) in [
        ("length", h.length),
        ("height", h.profile_height),
        ("width", h.flange_width),
        ("flange", h.flange_thickness),
        ("web", h.web_thickness),
    ] {
        if !near(got, num(e, name)) {
            errors.push(format!(
                "header {name}: read {got}, expected {}",
                num(e, name)
            ));
        }
    }
    if let Some(m) = e.get("mass_per_m")
        && !near(h.weight_by_meter, m.as_f64().unwrap())
    {
        errors.push(format!("header mass {} != {m}", h.weight_by_meter));
    }
    if let Some(angles) = e.get("angles") {
        let got = [
            h.web_start_cut,
            h.web_end_cut,
            h.flange_start_cut,
            h.flange_end_cut,
        ];
        for (g, w) in got.iter().zip(angles.as_array().unwrap()) {
            if !near(*g, w.as_f64().unwrap()) {
                errors.push(format!("header angles {got:?} != {angles}"));
                break;
            }
        }
    }
    let (mut holes, mut slots, mut loops, mut bends, mut marks) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for element in &dstv.elements {
        match element {
            DstvElementType::Hole(o) => holes.push(vec![
                face_code(face(&o.fl_code)),
                o.x_coord,
                o.y_coord,
                o.diameter,
                o.depth,
            ]),
            DstvElementType::Slot(o) => slots.push(vec![
                face_code(face(&o.fl_code)),
                o.x_coord,
                o.y_coord,
                o.diameter,
                o.depth,
                o.slot_length,
                o.slot_width,
                o.angle,
            ]),
            DstvElementType::OuterBorder(o) => loops.push((
                face(&o.contour[0].fl_code),
                false,
                o.contour
                    .iter()
                    .map(|p| [p.x_coord, p.y_coord])
                    .collect::<Vec<_>>(),
            )),
            DstvElementType::InnerBorder(o) => loops.push((
                face(&o.contour[0].fl_code),
                true,
                o.contour
                    .iter()
                    .map(|p| [p.x_coord, p.y_coord])
                    .collect::<Vec<_>>(),
            )),
            // The crate names the six KA fields origin x, origin y, angle,
            // radius, finish x, finish y; DSTV 7 (p. 18, example) has them as
            // x1, y1, x2, y2, angle, radius. Compared by position here.
            DstvElementType::Bend(o) => bends.push(vec![
                o.origin_x, o.origin_y, o.angle, o.radius, o.finish_x, o.finish_y,
            ]),
            DstvElementType::Numeration(o) => marks.push((
                face(&o.fl_code),
                o.letterheight,
                o.text.clone(),
                o.x_coord,
                o.y_coord,
            )),
            DstvElementType::Cut(_) => errors.push("unexpected SC block".into()),
        }
    }
    same_records(
        "BO holes",
        holes,
        expected["holes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                vec![
                    face_code(v["face"].as_str().unwrap()),
                    num(v, "x"),
                    num(v, "y"),
                    num(v, "d"),
                    num(v, "depth"),
                ]
            })
            .collect(),
        &mut errors,
    );
    same_records(
        "BO slotted/rectangular holes",
        slots,
        expected["slots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                vec![
                    face_code(v["face"].as_str().unwrap()),
                    num(v, "x"),
                    num(v, "y"),
                    num(v, "d"),
                    num(v, "depth"),
                    num(v, "b"),
                    num(v, "h"),
                    num(v, "angle"),
                ]
            })
            .collect(),
        &mut errors,
    );
    same_records(
        "KA bends (by position)",
        bends,
        expected["bends"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                ["x1", "y1", "x2", "y2", "angle", "radius"]
                    .iter()
                    .map(|k| num(v, k))
                    .collect()
            })
            .collect(),
        &mut errors,
    );
    let want: Vec<(String, bool, Vec<[f64; 2]>)> = expected["contours"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["face"].as_str().unwrap().to_string(),
                c["inner"].as_bool().unwrap(),
                c["points"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect(),
            )
        })
        .collect();
    let mut left = loops.clone();
    for (f, inner, points) in &want {
        match left
            .iter()
            .position(|(g, i, p)| g == f && i == inner && same_loop(p, points))
        {
            Some(i) => {
                left.remove(i);
            }
            None => errors.push(format!(
                "{} contour on {f} {points:?} not read; read {loops:?}",
                if *inner { "IK" } else { "AK" }
            )),
        }
    }
    for l in left {
        errors.push(format!("unexpected contour {l:?}"));
    }
    // SI (DSTV 7, p. 12): one mark on face v, 10 mm letters, the part mark,
    // placed on the face (the spot itself is Open BIM's choice).
    let m = &expected["marking"];
    let fits = |(f, height, text, x, y): &(&str, f64, String, f64, f64)| {
        *f == m["face"].as_str().unwrap()
            && near(*height, num(m, "height"))
            && *text == m["text"].as_str().unwrap()
            && (0.0..=num(e, "length")).contains(x)
            && (0.0..=num(e, "height")).contains(y)
    };
    if marks.len() != 1 || !fits(&marks[0]) {
        errors.push(format!("SI {marks:?}, expected {m}"));
    }
    errors
}

fn close_values(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-6
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| close_values(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| close_values(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn corpus_is_read_by_the_dstv_crate_as_the_model_says() {
    let dir = corpus();
    let bless = std::env::var_os("OPEN_BIM_BLESS").is_some();
    if bless {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let mut names = Vec::new();
    let mut failures = Vec::new();
    for case in cases() {
        let file = part_file(&case.project, case.part, &case.mark, case.quantity).unwrap();
        let mut expected = case.expected.clone();
        // Machines often lack Cyrillic: the mark is written in Latin.
        expected["marking"] = json!({"face": "v", "height": 10.0, "text": case.mark});
        expected["source"] = json!(case.source);
        expected["file"] = json!(format!("{}.nc1", case.name));
        let nc = dir.join(format!("{}.nc1", case.name));
        let js = dir.join(format!("{}.expected.json", case.name));
        if bless {
            std::fs::write(&nc, &file.text).unwrap();
            std::fs::write(&js, serde_json::to_string_pretty(&expected).unwrap() + "\n").unwrap();
        }
        let stored = std::fs::read_to_string(&nc)
            .unwrap_or_else(|e| panic!("{}: {e}; bless with OPEN_BIM_BLESS=1", nc.display()));
        assert_eq!(
            stored,
            file.text,
            "{} is stale; bless with OPEN_BIM_BLESS=1",
            nc.display()
        );
        let stored_json: Value =
            serde_json::from_str(&std::fs::read_to_string(&js).unwrap()).unwrap();
        assert!(
            close_values(&stored_json, &expected),
            "{} is stale; bless with OPEN_BIM_BLESS=1",
            js.display()
        );
        for error in check(&stored, &expected) {
            failures.push(format!("{}: {error}", case.name));
        }
        names.push(format!("{}.nc1", case.name));
    }
    // No stray files in the corpus.
    let mut present: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".nc1"))
        .collect();
    present.sort();
    names.sort();
    assert_eq!(present, names);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_block_we_write_is_in_the_corpus() {
    let dir = corpus();
    let mut seen = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "nc1") {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                if !line.starts_with(' ') && line.len() >= 2 {
                    seen.insert(line[..2].to_string());
                }
            }
        }
    }
    for block in ["ST", "AK", "IK", "BO", "SI", "KA", "**", "EN"] {
        assert!(seen.contains(block), "{block} missing from the corpus");
    }
}

#[test]
fn dstv_crate_names_the_ka_fields_differently_from_the_standard() {
    // DSTV 7, p. 18, example of the KA block: bend K1 at x = 25 across a
    // 100 mm wide plate, −90°, R 15. The crate reads the third and fourth
    // numbers as angle and radius, so KA is checked by field position only
    // and its meaning stays with the manual viewer check (VERIFICATION.md).
    let text = "ST\n  1\n  1\n  1\n  1\n  S235\n  1\n  PL10\n  B\n  400\n  100\n  10\n  10\n  10\n  0\n  7.85\n  0.2\n  0\n  0\n  0\n  0\n  -\n  -\n  -\n  -\nKA\n      25.0 0.0 25.0 100.0 -90.0 15.0\nEN\n";
    let dstv = Dstv::from_str(text).unwrap();
    let bend = dstv
        .elements
        .iter()
        .find_map(|e| match e {
            DstvElementType::Bend(b) => Some(b),
            _ => None,
        })
        .unwrap();
    assert_eq!((bend.origin_x, bend.origin_y), (25.0, 0.0));
    assert_eq!((bend.angle, bend.radius), (25.0, 100.0));
    assert_eq!((bend.finish_x, bend.finish_y), (-90.0, 15.0));
}
