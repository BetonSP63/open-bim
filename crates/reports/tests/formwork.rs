use open_bim_drawings::{formwork_drawing, generate};
use open_bim_model::{FormPanel, ObjectId, Point3, Prop, example_steel_frame};
use open_bim_reports::{csv, release};
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn release_csv_matches_the_sheet_registers() {
    let mut p = example_steel_frame().unwrap();
    let host = *p.elements.keys().next().unwrap();
    for x in [0., 1200.] {
        p.concrete.forms.push(FormPanel {
            host,
            origin: Point3([x, 0., 2400.]),
            u: [1., 0., 0.],
            v: [0., 1., 0.],
            width: 1200.,
            height: 1000.,
            source_size_mm: Some([1200., 3000.]),
        });
        p.concrete.props.push(Prop {
            host,
            base: Point3([x + 600., 500., 0.]),
            top: Point3([x + 600., 500., 2400.]),
        });
    }
    let other = *p.elements.keys().nth(1).unwrap();
    let mut elsewhere = p.concrete.forms[0].clone();
    elsewhere.host = other;
    p.concrete.forms.push(elsewhere);
    let id = ObjectId(p.next_id);
    p.next_id += 1;
    let d = formwork_drawing(&p, id, vec![host], "КЖ-1").unwrap();
    let sheet = generate(&p, &d).unwrap();
    let got = csv::formwork(&p, &[host]);
    assert_ne!(got, csv::formwork(&p, &[]));
    assert_eq!(
        got,
        format!(
            concat!(
                "\u{feff}Ведомость щитов\r\nМарка;Размер, мм;Кол-во;Площадь 1 шт., м²;Площадь, м²\r\n",
                "Щ1;1200×1000;2;1,20;2,40\r\n",
                "Ведомость стоек\r\nМарка;Длина, мм;Кол-во\r\nСТ1;2400;2\r\n",
                "Площадь опалубки по деталям\r\nДеталь;Площадь, м²\r\n#{};2,40\r\nИтого;2,40\r\n",
            ),
            host.0
        )
    );
    for cell in [
        "Щ1",
        "1200×1000",
        "2",
        "1,20",
        "2,40",
        "СТ1",
        "2400",
        "Итого",
    ] {
        assert!(
            sheet.labels.iter().any(|label| label.text == cell),
            "{cell}"
        );
    }
    p.drawings.insert(id, d);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("open-bim-formwork-{}-{stamp}", std::process::id()));
    let summary = release::export(&p, &dir).unwrap();
    assert!(summary.files.contains(&"ведомость-опалубки.csv".to_owned()));
    assert_eq!(
        std::fs::read_to_string(dir.join("ведомость-опалубки.csv")).unwrap(),
        got
    );
    std::fs::remove_dir_all(dir).unwrap();
}
