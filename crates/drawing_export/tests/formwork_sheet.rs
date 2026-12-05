use open_bim_drawing_export::{dxf, font::Font, pdf};
use open_bim_drawings::{formwork_drawing, generate};
use open_bim_model::{FormPanel, ObjectId, Point3, Prop, example_steel_frame};
use std::io::Read;

#[test]
fn dxf_and_pdf_contain_both_schedules_and_marks() {
    let mut p = example_steel_frame().unwrap();
    let host = *p.elements.keys().next().unwrap();
    p.concrete.forms.push(FormPanel {
        host,
        origin: Point3([0., 0., 2400.]),
        u: [1., 0., 0.],
        v: [0., 1., 0.],
        width: 1200.,
        height: 1000.,
        source_size_mm: Some([1200., 3000.]),
    });
    p.concrete.props.push(Prop {
        host,
        base: Point3([600., 500., 0.]),
        top: Point3([600., 500., 2400.]),
    });
    let d = formwork_drawing(&p, ObjectId(p.next_id), vec![host], "КЖ-1").unwrap();
    let sheet = generate(&p, &d).unwrap();
    let lines = dxf::read(&dxf::render(&sheet)).unwrap();
    let dxf_text = lines.texts.join("\n");
    let file = pdf::render(&[sheet], "КЖ-1").unwrap();
    let start = file
        .windows(8)
        .rposition(|bytes| bytes == b"\nstream\n")
        .unwrap()
        + 8;
    let mut content = String::new();
    flate2::read::ZlibDecoder::new(&file[start..])
        .read_to_string(&mut content)
        .unwrap();
    let font = Font::load().unwrap();
    for text in [
        "Ведомость щитов",
        "Ведомость стоек",
        "Щ1",
        "СТ1",
        "2400",
        "1,20",
        "ГОСТ 34329-2017",
    ] {
        assert!(dxf_text.contains(text), "{text}");
        let encoded = text
            .chars()
            .map(|ch| format!("{:04X}", font.glyph(ch)))
            .collect::<String>();
        if text == "ГОСТ 34329-2017" {
            let note = "Общие указания: ГОСТ 34329-2017."
                .chars()
                .map(|ch| format!("{:04X}", font.glyph(ch)))
                .collect::<String>();
            assert!(content.contains(&format!("<{note}> Tj")));
        } else {
            assert!(content.contains(&format!("<{encoded}> Tj")), "{text}");
        }
    }
}
