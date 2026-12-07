//! Vector icons drawn with egui shapes (original artwork, no external files).
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Column,
    Beam,
    CurvedBeam,
    PolyBeam,
    TwinBeam,
    Plate,
    Gusset,
    Stiffener,
    BentPlate,
    Bolt,
    Weld,
    BoltDetail,
    Assembly,
    AssemblyAdd,
    AssemblyRemove,
    AssemblyMain,
    AssemblySplit,
    Component,
    ConcreteColumn,
    ConcreteBeam,
    Panel,
    Slab,
    Footing,
    Rebar,
    Move,
    Copy,
    Paste,
    Measure,
    Axis,
    Mirror,
    Rotate,
    Delete,
    WorkPlane,
    View3d,
    Grid,
    WorkArea,
    Show,
    Drawing,
    Report,
    Numbering,
    Clash,
    Ifc,
    Properties,
    Catalog,
    Search,
    Save,
    Undo,
    Redo,
    Help,
    History,
    Folder,
    Layers,
    Select,
    SnapEnd,
    SnapMid,
    SnapIntersection,
    SnapPerpendicular,
    SnapNearest,
    SnapReference,
    SnapCenter,
    SnapParallel,
    SnapExtension,
    SnapLine,
    Ortho,
    SelectParts,
    SelectAssemblies,
    SelectBolts,
    SelectWelds,
    SelectComponents,
    SelectGrid,
    SelectLevels,
}

/// Toolbar icon of a snap switch.
pub fn snap(kind: crate::interaction::snap::SnapKind) -> Icon {
    use crate::interaction::snap::SnapKind::*;
    match kind {
        Reference => Icon::SnapReference,
        EndPoint => Icon::SnapEnd,
        Center => Icon::SnapCenter,
        MidPoint => Icon::SnapMid,
        Intersection => Icon::SnapIntersection,
        Perpendicular => Icon::SnapPerpendicular,
        Parallel => Icon::SnapParallel,
        Extension => Icon::SnapExtension,
        Line => Icon::SnapLine,
        Nearest | Free => Icon::SnapNearest,
    }
}

/// Map a unit-square point (0..1) into the icon rect.
fn at(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.min.x + x * r.width(), r.min.y + y * r.height())
}

fn poly(p: &egui::Painter, r: Rect, points: &[(f32, f32)], fill: Color32, stroke: Stroke) {
    let pts: Vec<Pos2> = points.iter().map(|(x, y)| at(r, *x, *y)).collect();
    p.add(egui::Shape::convex_polygon(pts, fill, stroke));
}

fn line(p: &egui::Painter, r: Rect, a: (f32, f32), b: (f32, f32), stroke: Stroke) {
    p.line_segment([at(r, a.0, a.1), at(r, b.0, b.1)], stroke);
}

/// I-section silhouette inside a sub-rect.
fn i_section(p: &egui::Painter, r: Rect, fill: Color32, stroke: Stroke) {
    poly(
        p,
        r,
        &[(0.1, 0.0), (0.9, 0.0), (0.9, 0.18), (0.1, 0.18)],
        fill,
        stroke,
    );
    poly(
        p,
        r,
        &[(0.42, 0.18), (0.58, 0.18), (0.58, 0.82), (0.42, 0.82)],
        fill,
        stroke,
    );
    poly(
        p,
        r,
        &[(0.1, 0.82), (0.9, 0.82), (0.9, 1.0), (0.1, 1.0)],
        fill,
        stroke,
    );
}

pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, enabled: bool) {
    let ink = if enabled {
        color
    } else {
        color.gamma_multiply(0.45)
    };
    let steel = if enabled {
        Color32::from_rgb(120, 140, 165)
    } else {
        Color32::from_gray(190)
    };
    let accent = if enabled {
        Color32::from_rgb(30, 110, 200)
    } else {
        Color32::from_gray(185)
    };
    let s = Stroke::new((rect.width() / 18.).max(1.2), ink);
    let thin = Stroke::new((rect.width() / 32.).max(0.8), ink);
    let r = rect.shrink(rect.width() * 0.08);
    // Command glyphs use a shared 24-unit grid and one optical stroke weight.
    let glyph_stroke = Stroke::new((rect.width() / 14.).max(1.25), ink);
    let path = |points: &[(f32, f32)]| {
        let points = points
            .iter()
            .map(|&(x, y)| at(rect, x / 24., y / 24.))
            .collect();
        painter.add(egui::Shape::line(points, glyph_stroke));
    };
    let dot = |x: f32, y: f32, radius: f32| {
        painter.circle_stroke(
            at(rect, x / 24., y / 24.),
            rect.width() * radius / 24.,
            glyph_stroke,
        );
    };
    let p = painter;
    match icon {
        Icon::Column => {
            path(&[(8., 21.), (8., 6.), (12., 3.), (16., 6.), (16., 21.)]);
            path(&[(8., 6.), (12., 9.), (16., 6.)]);
            path(&[(12., 9.), (12., 21.)]);
            path(&[(5., 21.), (19., 21.)]);
        }
        Icon::Beam => {
            path(&[
                (3., 9.),
                (14., 4.),
                (21., 7.),
                (10., 12.),
                (3., 9.),
                (3., 13.),
                (10., 16.),
                (21., 11.),
                (21., 7.),
            ]);
            path(&[(10., 12.), (10., 16.), (10., 20.), (21., 15.), (21., 11.)]);
        }
        Icon::CurvedBeam => {
            path(&[
                (3., 16.),
                (5., 11.),
                (8., 7.),
                (12., 5.),
                (16., 5.),
                (21., 7.),
            ]);
            path(&[
                (3., 16.),
                (6., 19.),
                (8., 14.),
                (11., 10.),
                (15., 8.),
                (21., 10.),
                (21., 7.),
            ]);
        }
        Icon::PolyBeam => {
            path(&[
                (3., 12.),
                (10., 5.),
                (21., 11.),
                (21., 15.),
                (10., 9.),
                (3., 16.),
                (3., 12.),
            ]);
            path(&[(10., 5.), (10., 9.)]);
        }
        Icon::TwinBeam => {
            path(&[(3., 9.), (21., 4.), (21., 8.), (3., 13.), (3., 9.)]);
            path(&[(3., 16.), (21., 11.), (21., 15.), (3., 20.), (3., 16.)]);
        }
        Icon::Plate => {
            path(&[
                (3., 11.),
                (12., 6.),
                (21., 11.),
                (12., 16.),
                (3., 11.),
                (3., 14.),
                (12., 19.),
                (21., 14.),
                (21., 11.),
            ]);
        }
        Icon::Gusset => {
            path(&[(5., 4.), (5., 19.), (20., 19.), (5., 4.)]);
            dot(8., 15., 0.9);
            dot(12., 16., 0.9);
        }
        Icon::Stiffener => {
            path(&[
                (4., 5.),
                (20., 5.),
                (20., 8.),
                (14., 8.),
                (14., 16.),
                (20., 16.),
                (20., 19.),
                (4., 19.),
                (4., 16.),
                (10., 16.),
                (10., 8.),
                (4., 8.),
                (4., 5.),
            ]);
            path(&[(17., 8.), (17., 16.)]);
        }
        Icon::BentPlate => {
            path(&[
                (3., 12.),
                (10., 16.),
                (20., 6.),
                (21., 9.),
                (10., 20.),
                (3., 16.),
                (3., 12.),
            ]);
            path(&[(10., 16.), (10., 20.)]);
        }
        Icon::Bolt => {
            path(&[(6., 4.), (18., 4.), (18., 8.), (6., 8.), (6., 4.)]);
            path(&[(9., 8.), (9., 20.), (15., 20.), (15., 8.)]);
            path(&[(9., 14.), (15., 12.)]);
            path(&[(9., 17.), (15., 15.)]);
        }
        Icon::Weld => {
            path(&[(3., 17.), (21., 17.)]);
            path(&[(7., 17.), (7., 8.), (17., 17.)]);
        }
        Icon::BoltDetail => {
            path(&[(4., 6.), (20., 6.), (20., 18.), (4., 18.), (4., 6.)]);
            path(&[(4., 12.), (20., 12.)]);
            dot(9., 9., 0.8);
            dot(15., 15., 0.8);
        }
        Icon::Assembly => {
            path(&[
                (3., 7.),
                (8., 4.),
                (13., 7.),
                (13., 13.),
                (8., 16.),
                (3., 13.),
                (3., 7.),
            ]);
            path(&[
                (13., 10.),
                (16., 8.),
                (21., 11.),
                (21., 17.),
                (16., 20.),
                (11., 17.),
                (11., 14.),
            ]);
            path(&[(3., 7.), (8., 10.), (13., 7.)]);
            path(&[(8., 10.), (8., 16.)]);
        }
        Icon::AssemblyAdd | Icon::AssemblyRemove | Icon::AssemblyMain | Icon::AssemblySplit => {
            path(&[
                (3., 6.),
                (8., 3.),
                (13., 6.),
                (13., 12.),
                (8., 15.),
                (3., 12.),
                (3., 6.),
            ]);
            path(&[(3., 6.), (8., 9.), (13., 6.)]);
            path(&[(8., 9.), (8., 15.)]);
            match icon {
                Icon::AssemblyAdd => {
                    path(&[(12., 17.), (21., 17.)]);
                    path(&[(16.5, 12.5), (16.5, 21.5)]);
                }
                Icon::AssemblyRemove => path(&[(12., 17.), (21., 17.)]),
                Icon::AssemblyMain => path(&[(12., 17.), (15., 20.), (21., 14.)]),
                Icon::AssemblySplit => {
                    path(&[(12., 20.), (21., 11.)]);
                    path(&[(16., 11.), (21., 11.), (21., 16.)]);
                }
                _ => unreachable!(),
            }
        }
        Icon::Component => {
            path(&[
                (4., 5.),
                (20., 5.),
                (20., 8.),
                (14., 8.),
                (14., 16.),
                (20., 16.),
                (20., 19.),
                (4., 19.),
                (4., 16.),
                (10., 16.),
                (10., 8.),
                (4., 8.),
                (4., 5.),
            ]);
            dot(18., 12., 1.);
        }
        Icon::ConcreteColumn | Icon::ConcreteBeam => {
            let beam = icon == Icon::ConcreteBeam;
            let (left, top, right, bottom) = if beam {
                (3., 8., 21., 16.)
            } else {
                (8., 3., 16., 21.)
            };
            path(&[
                (left, top),
                (right, top),
                (right, bottom),
                (left, bottom),
                (left, top),
            ]);
            if beam {
                path(&[(6., 12.), (18., 12.)]);
            } else {
                path(&[(12., 6.), (12., 18.)]);
            }
        }
        Icon::Panel => {
            path(&[
                (4., 7.),
                (16., 3.),
                (20., 5.),
                (20., 17.),
                (8., 21.),
                (4., 19.),
                (4., 7.),
            ]);
            path(&[(4., 7.), (8., 9.), (20., 5.)]);
            path(&[(8., 9.), (8., 21.)]);
        }
        Icon::Slab => {
            path(&[
                (3., 10.),
                (12., 5.),
                (21., 10.),
                (21., 15.),
                (12., 20.),
                (3., 15.),
                (3., 10.),
            ]);
            path(&[(3., 10.), (12., 15.), (21., 10.)]);
            path(&[(12., 15.), (12., 20.)]);
        }
        Icon::Footing => {
            path(&[
                (9., 4.),
                (15., 4.),
                (15., 13.),
                (20., 16.),
                (20., 20.),
                (4., 20.),
                (4., 16.),
                (9., 13.),
                (9., 4.),
            ]);
            path(&[(4., 16.), (20., 16.)]);
        }
        Icon::Rebar => {
            path(&[(5., 15.), (5., 7.), (19., 7.), (19., 17.), (8., 17.)]);
            path(&[(8., 10.), (16., 10.), (16., 14.), (8., 14.)]);
        }
        Icon::Move => {
            path(&[(12., 3.), (12., 21.)]);
            path(&[(3., 12.), (21., 12.)]);
            path(&[(9., 6.), (12., 3.), (15., 6.)]);
            path(&[(9., 18.), (12., 21.), (15., 18.)]);
            path(&[(6., 9.), (3., 12.), (6., 15.)]);
            path(&[(18., 9.), (21., 12.), (18., 15.)]);
        }
        Icon::Copy => {
            path(&[(8., 8.), (20., 8.), (20., 20.), (8., 20.), (8., 8.)]);
            path(&[(4., 16.), (4., 4.), (16., 4.)]);
        }
        Icon::Paste => {
            path(&[
                (8., 6.),
                (4., 6.),
                (4., 21.),
                (20., 21.),
                (20., 6.),
                (16., 6.),
            ]);
            path(&[(8., 4.), (16., 4.), (16., 8.), (8., 8.), (8., 4.)]);
            path(&[(8., 13.), (16., 13.)]);
            path(&[(8., 17.), (16., 17.)]);
        }
        Icon::Measure => {
            path(&[(3., 15.), (15., 3.), (21., 9.), (9., 21.), (3., 15.)]);
            path(&[(7., 11.), (9., 13.)]);
            path(&[(11., 7.), (13., 9.)]);
            path(&[(15., 11.), (17., 13.)]);
        }
        Icon::Axis => {
            path(&[(5., 20.), (5., 5.), (8., 8.)]);
            path(&[(5., 20.), (20., 20.), (17., 17.)]);
            path(&[(2., 8.), (5., 5.)]);
        }
        Icon::Mirror => {
            path(&[(12., 3.), (12., 21.)]);
            path(&[(9., 6.), (4., 17.), (9., 17.), (9., 6.)]);
            path(&[(15., 6.), (20., 17.), (15., 17.), (15., 6.)]);
        }
        Icon::Rotate => {
            path(&[
                (20., 10.),
                (18., 6.),
                (15., 4.),
                (10., 4.),
                (6., 7.),
                (4., 11.),
                (5., 16.),
                (8., 19.),
                (13., 20.),
                (17., 18.),
                (20., 14.),
            ]);
            path(&[(15., 10.), (20., 10.), (20., 5.)]);
        }
        Icon::Delete => {
            path(&[(4., 7.), (20., 7.)]);
            path(&[(9., 7.), (9., 4.), (15., 4.), (15., 7.)]);
            path(&[(6., 7.), (7., 20.), (17., 20.), (18., 7.)]);
            path(&[(10., 11.), (10., 16.)]);
            path(&[(14., 11.), (14., 16.)]);
        }
        Icon::WorkPlane => {
            path(&[(3., 14.), (12., 9.), (21., 14.), (12., 19.), (3., 14.)]);
            path(&[(12., 14.), (12., 4.)]);
            path(&[(9., 7.), (12., 4.), (15., 7.)]);
        }
        Icon::View3d => {
            path(&[
                (12., 3.),
                (20., 7.5),
                (20., 16.5),
                (12., 21.),
                (4., 16.5),
                (4., 7.5),
                (12., 3.),
            ]);
            path(&[(4., 7.5), (12., 12.), (20., 7.5)]);
            path(&[(12., 12.), (12., 21.)]);
        }
        Icon::Grid => {
            for x in [5., 12., 19.] {
                path(&[(x, 3.), (x, 21.)]);
                path(&[(3., x), (21., x)]);
            }
        }
        Icon::WorkArea => {
            for (x, y, dx, dy) in [
                (4., 4., 1., 1.),
                (20., 4., -1., 1.),
                (4., 20., 1., -1.),
                (20., 20., -1., -1.),
            ] {
                path(&[(x + dx * 5., y), (x, y), (x, y + dy * 5.)]);
            }
        }
        Icon::Show => {
            path(&[
                (3., 12.),
                (7., 8.),
                (12., 6.),
                (17., 8.),
                (21., 12.),
                (17., 16.),
                (12., 18.),
                (7., 16.),
                (3., 12.),
            ]);
            dot(12., 12., 2.2);
        }
        Icon::Drawing => {
            path(&[
                (6., 3.),
                (14., 3.),
                (19., 8.),
                (19., 21.),
                (6., 21.),
                (6., 3.),
            ]);
            path(&[(14., 3.), (14., 8.), (19., 8.)]);
            path(&[(9., 12.), (16., 12.)]);
            path(&[(9., 16.), (16., 16.)]);
        }
        Icon::Report => {
            path(&[(4., 5.), (20., 5.), (20., 19.), (4., 19.), (4., 5.)]);
            path(&[(4., 10.), (20., 10.)]);
            path(&[(4., 15.), (20., 15.)]);
            path(&[(10., 5.), (10., 19.)]);
        }
        Icon::Numbering => {
            path(&[(9., 4.), (6., 20.)]);
            path(&[(17., 4.), (14., 20.)]);
            path(&[(5., 9.), (20., 9.)]);
            path(&[(4., 15.), (19., 15.)]);
        }
        Icon::Clash => {
            path(&[(4., 5.), (14., 5.), (14., 15.), (4., 15.), (4., 5.)]);
            path(&[(10., 10.), (20., 10.), (20., 20.), (10., 20.), (10., 10.)]);
        }
        Icon::Ifc => {
            path(&[(7., 7.), (17., 7.), (17., 17.), (7., 17.), (7., 7.)]);
            path(&[(3., 15.), (3., 3.), (15., 3.)]);
            path(&[(9., 21.), (21., 21.), (21., 9.)]);
        }
        Icon::Properties => {
            for (y, x) in [(6., 9.), (12., 15.), (18., 10.)] {
                path(&[(4., y), (20., y)]);
                path(&[(x, y - 2.), (x, y + 2.)]);
            }
        }
        Icon::Catalog => {
            for (x, y) in [(4., 4.), (14., 4.), (4., 14.), (14., 14.)] {
                path(&[(x, y), (x + 6., y), (x + 6., y + 6.), (x, y + 6.), (x, y)]);
            }
        }
        Icon::Search => {
            p.circle_stroke(at(r, 0.42, 0.42), r.width() * 0.28, s);
            line(
                p,
                r,
                (0.62, 0.62),
                (0.92, 0.92),
                Stroke::new(s.width * 1.4, ink),
            );
        }
        Icon::Save => {
            poly(
                p,
                r,
                &[(0.1, 0.1), (0.8, 0.1), (0.9, 0.2), (0.9, 0.9), (0.1, 0.9)],
                ink,
                Stroke::NONE,
            );
            poly(
                p,
                r,
                &[(0.25, 0.1), (0.7, 0.1), (0.7, 0.35), (0.25, 0.35)],
                Color32::WHITE,
                Stroke::NONE,
            );
            poly(
                p,
                r,
                &[(0.22, 0.55), (0.78, 0.55), (0.78, 0.9), (0.22, 0.9)],
                Color32::WHITE,
                Stroke::NONE,
            );
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Undo { 1.0 } else { -1.0 };
            let x = |v: f32| if flip > 0. { v } else { 1.0 - v };
            let c = at(r, 0.5, 0.6);
            let radius = r.width() * 0.3;
            let pts: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 16.;
                    c + vec2(-flip * a.cos(), a.sin()) * radius
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
            poly(
                p,
                r,
                &[(x(0.05), 0.45), (x(0.35), 0.45), (x(0.2), 0.7)],
                ink,
                Stroke::NONE,
            );
        }
        Icon::History => {
            let c = at(r, 0.5, 0.5);
            p.circle_stroke(c, r.width() * 0.38, s);
            line(p, r, (0.5, 0.5), (0.5, 0.25), s);
            line(p, r, (0.5, 0.5), (0.68, 0.6), s);
        }
        Icon::Help => {
            p.circle_filled(at(r, 0.5, 0.5), r.width() * 0.45, accent);
            p.text(
                at(r, 0.5, 0.52),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(r.height() * 0.7),
                Color32::WHITE,
            );
        }
        Icon::Folder => {
            let points = [
                (0.10, 0.26),
                (0.40, 0.26),
                (0.51, 0.38),
                (0.90, 0.38),
                (0.90, 0.80),
                (0.10, 0.80),
                (0.10, 0.26),
            ];
            for pair in points.windows(2) {
                line(p, r, pair[0], pair[1], s);
            }
        }
        Icon::Layers => {
            poly(
                p,
                r,
                &[(0.08, 0.40), (0.50, 0.16), (0.92, 0.40), (0.50, 0.64)],
                Color32::TRANSPARENT,
                s,
            );
            line(p, r, (0.08, 0.61), (0.50, 0.85), s);
            line(p, r, (0.50, 0.85), (0.92, 0.61), s);
        }
        Icon::Select => poly(
            p,
            r,
            &[
                (0.2, 0.05),
                (0.8, 0.6),
                (0.5, 0.62),
                (0.65, 0.95),
                (0.55, 0.98),
                (0.4, 0.65),
                (0.2, 0.85),
            ],
            ink,
            Stroke::NONE,
        ),
        Icon::SnapEnd => poly(
            p,
            r,
            &[(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)],
            Color32::TRANSPARENT,
            s,
        ),
        Icon::SnapMid => poly(
            p,
            r,
            &[(0.5, 0.15), (0.88, 0.82), (0.12, 0.82)],
            Color32::TRANSPARENT,
            s,
        ),
        Icon::SnapIntersection => {
            line(p, r, (0.15, 0.15), (0.85, 0.85), s);
            line(p, r, (0.85, 0.15), (0.15, 0.85), s);
        }
        Icon::SnapPerpendicular => {
            line(p, r, (0.15, 0.85), (0.85, 0.85), s);
            line(p, r, (0.5, 0.15), (0.5, 0.85), s);
            poly(
                p,
                r,
                &[(0.5, 0.7), (0.65, 0.7), (0.65, 0.85), (0.5, 0.85)],
                Color32::TRANSPARENT,
                thin,
            );
        }
        Icon::SnapNearest => {
            line(p, r, (0.1, 0.8), (0.9, 0.2), s);
            p.circle_stroke(at(r, 0.5, 0.5), r.width() * 0.15, s);
        }
        Icon::SnapReference => {
            p.circle_stroke(at(r, 0.5, 0.5), r.width() * 0.32, s);
            line(p, r, (0.5, 0.05), (0.5, 0.95), thin);
            line(p, r, (0.05, 0.5), (0.95, 0.5), thin);
        }
        Icon::SnapCenter => {
            p.circle_stroke(at(r, 0.5, 0.5), r.width() * 0.35, s);
            p.circle_filled(at(r, 0.5, 0.5), r.width() * 0.08, ink);
        }
        Icon::SnapParallel => {
            line(p, r, (0.1, 0.65), (0.6, 0.15), s);
            line(p, r, (0.4, 0.85), (0.9, 0.35), s);
        }
        Icon::SnapExtension => {
            line(p, r, (0.1, 0.9), (0.45, 0.55), s);
            for k in 0..3 {
                let a = 0.55 + k as f32 * 0.13;
                line(p, r, (a, 1. - a), (a + 0.07, 0.93 - a), thin);
            }
        }
        Icon::SnapLine => {
            line(p, r, (0.05, 0.5), (0.95, 0.5), s);
            line(p, r, (0.5, 0.3), (0.5, 0.7), thin);
        }
        Icon::Ortho => {
            line(p, r, (0.15, 0.85), (0.85, 0.85), s);
            line(p, r, (0.15, 0.85), (0.15, 0.15), s);
            line(p, r, (0.15, 0.85), (0.7, 0.3), thin);
        }
        Icon::SelectParts => i_section(p, r.shrink(r.width() * 0.1), steel, thin),
        Icon::SelectAssemblies => {
            i_section(
                p,
                Rect::from_min_max(at(r, 0.0, 0.0), at(r, 0.55, 0.55)),
                steel,
                thin,
            );
            i_section(
                p,
                Rect::from_min_max(at(r, 0.45, 0.45), at(r, 1.0, 1.0)),
                steel,
                thin,
            );
        }
        Icon::SelectBolts => {
            for x in [0.3, 0.7] {
                poly(
                    p,
                    r,
                    &[
                        (x - 0.12, 0.2),
                        (x + 0.12, 0.2),
                        (x + 0.12, 0.35),
                        (x - 0.12, 0.35),
                    ],
                    steel,
                    thin,
                );
                line(p, r, (x, 0.35), (x, 0.9), s);
            }
        }
        Icon::SelectWelds => {
            for k in 0..4 {
                let x = 0.12 + k as f32 * 0.2;
                line(p, r, (x, 0.75), (x + 0.1, 0.35), s);
                line(p, r, (x + 0.1, 0.35), (x + 0.2, 0.75), s);
            }
        }
        Icon::SelectComponents => {
            // Two parts meeting at a component symbol.
            line(p, r, (0.1, 0.8), (0.9, 0.8), thin);
            line(p, r, (0.5, 0.8), (0.5, 0.1), thin);
            p.circle_stroke(at(r, 0.5, 0.55), r.width() * 0.16, s);
        }
        Icon::SelectGrid => {
            line(p, r, (0.3, 0.05), (0.3, 0.95), Stroke::new(thin.width, ink));
            line(p, r, (0.05, 0.6), (0.95, 0.6), thin);
            p.circle_stroke(at(r, 0.3, 0.12), r.width() * 0.1, thin);
        }
        Icon::SelectLevels => {
            // Two level lines with the level mark triangle.
            line(p, r, (0.05, 0.35), (0.95, 0.35), thin);
            line(p, r, (0.05, 0.8), (0.95, 0.8), thin);
            poly(
                p,
                r,
                &[(0.2, 0.15), (0.4, 0.15), (0.3, 0.35)],
                Color32::TRANSPARENT,
                thin,
            );
            poly(
                p,
                r,
                &[(0.2, 0.6), (0.4, 0.6), (0.3, 0.8)],
                Color32::TRANSPARENT,
                thin,
            );
        }
    }
}

fn command_glyph(
    ui: &egui::Ui,
    tile: Rect,
    icon: Icon,
    response: &egui::Response,
    selected: bool,
    radius: f32,
    enabled: bool,
) {
    let v = ui.visuals();
    let accent = super::theme::accent(v);
    let pressed = response.is_pointer_button_down_on();
    let fill = if !enabled {
        v.faint_bg_color
    } else if selected || pressed {
        accent
    } else if response.hovered() {
        super::theme::selected_fill(v)
    } else {
        v.window_fill
    };
    let border = if selected || pressed || response.hovered() {
        accent
    } else if v.dark_mode {
        Color32::from_rgb(63, 73, 91)
    } else {
        Color32::from_rgb(217, 224, 236)
    };
    let ink = if enabled && (selected || pressed) {
        if v.dark_mode {
            Color32::from_rgb(14, 25, 42)
        } else {
            Color32::WHITE
        }
    } else {
        accent
    };
    ui.painter().rect(
        tile,
        radius,
        fill,
        Stroke::new(1., border),
        egui::StrokeKind::Inside,
    );
    let size = tile.height() - if tile.height() >= 30. { 6. } else { 3. };
    paint(
        ui.painter(),
        Rect::from_center_size(tile.center(), vec2(size, size)),
        icon,
        ink,
        enabled,
    );
}

fn button_ink(ui: &egui::Ui, rect: Rect, response: &egui::Response, selected: bool) -> Color32 {
    let v = ui.visuals();
    if selected || response.hovered() || response.has_focus() {
        let focused = response.has_focus();
        let fill = if selected {
            super::theme::selected_fill(v)
        } else {
            v.widgets.hovered.weak_bg_fill
        };
        let outline = if focused {
            Stroke::new(2., super::theme::accent(v))
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, 7., fill, outline, egui::StrokeKind::Inside);
    }
    if selected {
        super::theme::accent(v)
    } else {
        v.text_color()
    }
}

/// Small ribbon button: 16 px icon and the caption on one line (the ribbon
/// stacks three of them in a column).
pub fn small_button(
    ui: &mut egui::Ui,
    icon: Icon,
    name: &str,
    tooltip: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    compact_button(ui, icon, name, tooltip, enabled, selected, false)
}

pub fn small_command(
    ui: &mut egui::Ui,
    icon: Icon,
    name: &str,
    tooltip: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    compact_button(ui, icon, name, tooltip, enabled, selected, true)
}

fn compact_button(
    ui: &mut egui::Ui,
    icon: Icon,
    name: &str,
    tooltip: &str,
    enabled: bool,
    selected: bool,
    command: bool,
) -> egui::Response {
    // Long captions wrap onto two lines so three buttons still stack under
    // one large button and the ribbon stays narrow.
    let caption = two_lines(ui, name, &egui::FontId::proportional(12.), 90.);
    let font = egui::FontId::proportional(if caption.contains('\n') { 11. } else { 12. });
    let galley = ui
        .painter()
        .layout_no_wrap(caption.clone(), font.clone(), Color32::BLACK);
    let (rect, response) = ui.allocate_exact_size(
        vec2(galley.size().x + 28., galley.size().y.max(16.) + 4.),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let response = response.on_hover_text(tooltip);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, name)
    });
    if ui.is_rect_visible(rect) {
        let ink = button_ink(ui, rect, &response, selected);
        let icon_rect =
            Rect::from_min_size(pos2(rect.min.x + 4., rect.center().y - 8.), vec2(16., 16.));
        if command {
            command_glyph(
                ui,
                icon_rect.expand(1.),
                icon,
                &response,
                selected,
                5.,
                enabled,
            );
        } else {
            paint(ui.painter(), icon_rect, icon, ink, enabled);
        }
        let color = if enabled {
            ink
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().text(
            pos2(rect.min.x + 24., rect.center().y),
            egui::Align2::LEFT_CENTER,
            caption,
            font,
            color,
        );
    }
    response
}

/// The caption, broken at the space nearest its middle when it is wider
/// than `max` points.
pub fn two_lines(ui: &egui::Ui, text: &str, font: &egui::FontId, max: f32) -> String {
    let width = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_string(), font.clone(), Color32::BLACK)
            .size()
            .x
    };
    if width(text) <= max || !text.contains(' ') {
        return text.to_string();
    }
    let middle = text.chars().count() / 2;
    let split = text
        .char_indices()
        .filter(|(_, c)| *c == ' ')
        .min_by_key(|(i, _)| text[..*i].chars().count().abs_diff(middle))
        .map(|(i, _)| i)
        .unwrap_or(0);
    format!("{}\n{}", &text[..split], &text[split + 1..])
}

/// Icon-only (or icon + caption) button with an accessible name and tooltip.
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    caption: Option<&str>,
    name: &str,
    tooltip: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let caption = caption.map(|c| two_lines(ui, c, &font, 70.));
    let caption = caption.as_deref();
    let caption_size = caption.map(|c| {
        ui.painter()
            .layout_no_wrap(c.to_string(), font.clone(), Color32::BLACK)
            .size()
    });
    let width = caption_size.map_or(size + 8., |s| (s.x + 10.).max(size + 8.));
    let height = if caption.is_some() {
        size + 40.
    } else {
        size + 6.
    };
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let response = response.on_hover_text(tooltip);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, name)
    });
    if ui.is_rect_visible(rect) {
        let ink = button_ink(ui, rect, &response, selected);
        let icon_rect = Rect::from_min_size(
            pos2(rect.center().x - size / 2., rect.min.y + 3.),
            vec2(size, size),
        );
        if let Some(c) = caption {
            let tile = Rect::from_center_size(icon_rect.center(), vec2(size + 6., size + 2.));
            command_glyph(ui, tile, icon, &response, selected, 8., enabled);
            let color = if enabled {
                ink
            } else {
                ui.visuals().weak_text_color()
            };
            ui.painter().text(
                pos2(rect.center().x, icon_rect.max.y + 2.),
                egui::Align2::CENTER_TOP,
                c,
                font,
                color,
            );
        } else {
            paint(ui.painter(), icon_rect, icon, ink, enabled);
        }
    }
    response
}
