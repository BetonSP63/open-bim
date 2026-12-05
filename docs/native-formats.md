# Собственные форматы коммерческих программ

Решение владельца от 19 ноября 2026 года ([issue #117](https://github.com/BetonSP63/open-bim/issues/117)):
собственные (закрытые) форматы коммерческих программ — файлы моделей и проектов
Tekla, Revit и других коммерческих средств BIM и деталировки — **не входят в
выпуск 1.0**. Строка `native-formats` в [матрице паритета](parity.csv) имеет
`release=post-1.0` и `status=open`: решение принято, поддержка форматов не
реализована и не проверялась.

Обмен с такими программами в 1.0 идёт через открытые форматы: IFC 4.3
(ISO 16739-1), импорт IFC2X3 и IFC4, DXF и DWG для чертежей, DSTV `.nc1` для
станков, BVBS для арматуры, CSV и PDF. Причина: структура собственных форматов
не опубликована, а доступные средства чтения обычно поставляются только как
SDK производителя, условия которых несовместимы с распространением Open BIM
по Apache-2.0. Обратная разработка создаёт юридический и эксплуатационный риск.
IFC4.3 уже закрывает обмен моделью с проверенными результатами.

К вопросу вернутся только если производитель опубликует открытую спецификацию
или SDK, совместимый с Apache-2.0.

## Разрешённые форматы обмена в 1.0

Каждый формат покрыт существующим тестом. Новых импортёров и экспортёров
закрытых форматов эта страница не добавляет.

| Формат | Роль в 1.0 | Покрытие |
|---|---|---|
| IFC2X3 | импорт файлов других программ | `crates/ifc/tests/foreign.rs` |
| IFC4 | импорт и экспорт | `crates/ifc/tests/roundtrip.rs`, `tests/fixtures/ifc/verify.py` |
| IFC4.3 | импорт и экспорт (основной обмен моделью) | `crates/ifc/tests/ifc43.rs`, `tests/fixtures/ifc/ifc4x3/verify.py` |
| DXF | экспорт чертежей | `crates/drawing_export/tests/exports.rs` |
| DWG | экспорт чертежей (AutoCAD 2004, AC1018) | `crates/drawing_export/tests/exports.rs` (`dwg_control_set_matches_dxf_layers_and_text`) |
| DSTV `.nc1` | выгрузка на станок | `crates/nc/tests/nc1.rs` |
| BVBS | выгрузка арматуры | `crates/reports/tests/rebar.rs` |
| CSV | ведомости выпуска | `crates/reports/tests/release.rs` |
| PDF | листы и электронный пакет комплекта | `crates/drawing_export/tests/exports.rs`, `crates/reports/tests/gost_release.rs` |

Подробности по IFC — в [ifc-support.md](ifc-support.md).

## Как перенести модель из другой программы

Путь для пользователя один: в исходной программе сохранить модель как IFC, в
Open BIM — импортировать этот файл («Файл» → «Импорт IFC»). Настройки выгрузки
и то, что переносится, описаны в справке
[help/model-import.md](help/model-import.md).

## Корпус совместимости IFC

Корпус лежит в `tests/fixtures/ifc/` (включая `ifc4x3/`) и в тестах импорта
файлов «других программ».

Файлы в `tests/fixtures/ifc/` — это выгрузки самого Open BIM, по ним
проверяются схема, геометрия и круглый обмен:

| Файл | Схема | Источник |
|---|---|---|
| `tests/fixtures/ifc/steel-frame.ifc` | IFC4 | Open BIM |
| `tests/fixtures/ifc/connections.ifc` | IFC4 | Open BIM |
| `tests/fixtures/ifc/drawing-control.ifc` | IFC4 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/steel-frame.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/connections.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/drawing-control.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/curved.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/rebar-slab.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/types.ifc` | IFC4.3 | Open BIM |
| `tests/fixtures/ifc/ifc4x3/types-as-ifc4.ifc` | IFC4 (снижение типов 4.3) | Open BIM |

Файлы коммерческих программ в корпусе не хранятся. Импорт «чужих» конструкций
проверяется синтетическими примерами в стиле других программ; исходная
программа в заголовке файла не указана:

- `crates/ifc/tests/foreign.rs` — IFC2X3 в метрах: иностранные обозначения
  сечений, контур, общая (mapped) геометрия, сборка, список материалов.
- `crates/ifc/tests/ifc43.rs` (`foreign_ifc4x3_bridge_file_is_imported`) —
  синтетический IFC4.3 с `IfcBridge` и связанными элементами.
