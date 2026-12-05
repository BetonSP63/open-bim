#!/usr/bin/env python3
"""Write data/reference/coverage/<csv>.txt from the transcriptions.

Usage: coverage.py

Every designation of the standard's table (as transcribed in primary/) is
listed, under the name the CSV uses when the CSV has it. Designations of the
standard the CSV does not carry get `| исключено: <reason>` (reasons in
EXCLUDED); CSV rows that the primary source does not have get a leading `+`
and `| не подтверждено: <reason>` (reasons in UNCONFIRMED). The Rust test
crates/model/tests/reference_tables.rs checks the CSVs against these lists.
Python 3 standard library only.
"""
import csv
import os
import re

import compare

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.dirname(HERE)
OUT = os.path.join(REF, "coverage")

SOURCES = {
    "angles_bent_gost_19771_93": ("ГОСТ 19771-93, табл. 1 (табл. 2 — для спокойной стали)", "g19771"),
    "angles_equal_gost_8509_93": ("ГОСТ 8509-93, табл. 1", "g8509"),
    "angles_unequal_gost_8510_86": ("ГОСТ 8510-86* (переиздание с Изм. № 1), табл. 1", "g8510"),
    "channels_bent_gost_8278_83": ("ГОСТ 8278-83* (с Изм. № 1, 2), табл. 1 (табл. 2 — для спокойной стали)", "g8278"),
    "channels_gost_8240_97": ("ГОСТ 8240-97, табл. 1–5 (серии У, П, Э, Л, С)", "g8240"),
    "checker_plates_gost_8568_77": ("ГОСТ 8568-77 (с Изм. 1–4), табл. 1", "g8568"),
    "flats_gost_103_2006": ("ГОСТ 103-2006, табл. 1 (сочетания a × b с массой)", "g103"),
    "hollow_sections_gost_30245_2003": ("ГОСТ 30245-2003, табл. 1 и 2", "g30245"),
    "i_beams_gost_26020_83": ("ГОСТ 26020-83, табл. 1 (серии Б, Ш, К и дополнительная Д)", "g26020"),
    "i_beams_gost_8239_89": ("ГОСТ 8239-89, табл. 1", "g8239"),
    "i_beams_gost_r_57837_2017": ("ГОСТ Р 57837-2017 с Изм. № 1, табл. 1; та же таблица в ГОСТ 35087-2024", "g57837"),
    "i_beams_sto_ascm_20_93": ("СТО АСЧМ 20-93, табл. 1", "sto_rosmet"),
    "pipes_round_gost_10704_91": ("ГОСТ 10704-91 (переиздание 1996 г.), табл. 1", "g10704"),
    "pipes_water_gas_gost_3262_75": ("ГОСТ 3262-75 (переиздание с Изм. № 1–6), табл. 1", "g3262"),
    "plates_gost_19903_2015": ("ГОСТ 19903-2015, табл. 1 (номинальные толщины)", "g19903"),
    "steel_grades": ("СП 16.13330.2017, табл. В.3–В.5: текст Изм. № 3 и сводная редакция от 09.12.2024", "sp16ed"),
}
EXTRA_URLS = {
    "i_beams_gost_r_57837_2017": ["g35087"],
    "i_beams_sto_ascm_20_93": ["sto_clo"],
    "pipes_round_gost_10704_91": ["https://MetallobazaV.ru/docs/gost_10704-91.pdf"],
    "steel_grades": ["sp16i3"],
}
# Transcription used for the list when it is not <csv>.csv.
LIST_FROM = {"steel_grades": "steel_grades@sp16-2024"}

SERIES = "новое семейство профилей вне объёма #103, в каталог 1.0 не входит"


def excluded(name, row):
    if name == "channels_gost_8240_97" and row.get("series") in ("Э", "Л", "С"):
        return f"исключено: серия {row['series']} — {SERIES}"
    if name == "i_beams_gost_26020_83" and "Д" in row["designation"]:
        return f"исключено: дополнительная серия Д — {SERIES}"
    if row.get("table") == "2":
        return ("исключено: размер есть только в табл. 2 (спокойная сталь, другие радиусы); "
                "каталог следует табл. 1")
    return None


UNCONFIRMED = {
    "pipes_round_gost_10704_91": (
        "не подтверждено: диаметра нет в табл. 1 переиздания 1996 г. (обе копии), "
        "строка из gdl_macro; возможно, из Изм. № 1/2, которые не получены"),
}


def main():
    import transcribe
    os.makedirs(OUT, exist_ok=True)
    for name, (title, page) in SOURCES.items():
        src_name = LIST_FROM.get(name, name)
        with open(os.path.join(HERE, "primary", src_name + ".csv"), encoding="utf-8") as f:
            src = list(csv.DictReader(f))
        with open(os.path.join(REF, name + ".csv"), encoding="utf-8") as f:
            ours = list(csv.DictReader(f))
        raw = {compare.key(name, r): rust_key(name, r) for r in ours}
        lines, seen = [], set()
        for r in src:
            k = compare.key(name, r)
            if k in seen:
                continue
            seen.add(k)
            if k in raw:
                lines.append(raw[k])
            else:
                reason = excluded(name, r)
                if reason is None:
                    raise SystemExit(f"{name}: {k} is in the standard but neither in the CSV "
                                     "nor excluded")
                lines.append(f"{k} | {reason}")
        for k, shown in raw.items():
            if k not in seen:
                lines.append(f"+{shown} | {UNCONFIRMED[name]}")
        urls = [transcribe.PAGES[page]] + [transcribe.PAGES.get(u, u) for u in EXTRA_URLS.get(name, [])]
        head = [f"# {title}",
                *[f"# источник: {u}" for u in urls],
                "# Транскрипция: data/reference/tools/primary/" + src_name + ".csv",
                "# Формат: обозначение | исключено: причина | +обозначение | не подтверждено: причина",
                f"# Строк в стандарте: {len(seen)}; в CSV: {len(ours)}"]
        with open(os.path.join(OUT, name + ".txt"), "w", encoding="utf-8") as f:
            f.write("\n".join(head + lines) + "\n")
        print(name, len(seen), len(ours))


def rust_key(name, r):
    """The key crates/model/tests/reference_tables.rs builds from a CSV row."""
    if name == "steel_grades":
        lt = "<" if r["thickness_from_inclusive"] == "no" else ""
        return (f"{r['grade']} {r['sp16_table']} {r['thickness_from_mm']}{lt}.."
                f"{r['thickness_to_mm']}")
    if name == "plates_gost_19903_2015":
        return r["t"]
    if name == "checker_plates_gost_8568_77":
        return f"{r['pattern']} {r['t']}"
    return r["designation"]


if __name__ == "__main__":
    main()
