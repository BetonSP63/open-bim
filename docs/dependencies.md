# Источники и лицензии

Проект: Apache-2.0, полный текст в LICENSE. Прямая зависимость eframe 0.36.2: MIT OR Apache-2.0. Собственные geometry/model: Apache-2.0. Cargo.lock фиксирует граф.

[Инвентарь](dependency-inventory.csv) получен из cargo metadata --locked для aarch64-apple-darwin. В нём записаны версии, SPDX, источник и upstream прямых и транзитивных зависимостей. При обновлении графа инвентарь регенерируется.

MIT/Apache-2.0/BSD/ISC/Zlib/Unlicense разрешают распространение при соблюдении требований уведомлений. В выражениях OR выбирается совместимая разрешительная лицензия; slash-обозначения MIT/Apache-2.0 в старых manifest трактуются согласно текстам upstream. Unicode-3.0 относится к данным Unicode; OFL-1.1 и Ubuntu-font-1.0 — к шрифтам. Шрифты распространяются без модификации и с соответствующими уведомлениями. Зависимость с Apache-2.0 OR GPL-2.0-only используется по Apache-2.0.

Проверка окончательных notices выполняется при упаковке этапа 18; инвентарь не заменяет тексты лицензий. Проприетарных каталогов на этапе 1 нет. Тестовые профили будут аналитическими с документированным происхождением.

## Особенность текущего macOS-хоста

Системный линкер не читает архитектуру arm64e.x1 из SDK 27. Для локальной сборки проверяется установленный SDK 26.5 через SDKROOT. Это локальная настройка процесса, без изменения системного SDK или исходников зависимостей.

Геометрические зависимости этапа 2: truck-modeling 0.6.0, truck-topology 0.6.0, truck-meshalgo 0.4.0, truck-shapeops 0.4.0 — Apache-2.0. Последняя имеет документированный локальный patch; см. vendor/truck-shapeops/PATCH.md. Инвентарь обновлён по конечному графу этапа 2.

Этапы 3–5 используют serde/serde_json (MIT OR Apache-2.0) и sha2 0.11.0 (MIT OR Apache-2.0). Полный инвентарь обновлён до графа этапа 5; выбран Apache-2.0 там, где доступен.

Этап 6: glam 0.34.1 (MIT OR Apache-2.0) для f64-камеры; egui/egui-wgpu 0.36.2 и wgpu 30.0.1 (MIT OR Apache-2.0) для GPU; image 0.25.10 (MIT OR Apache-2.0) для PNG framebuffer. Прямые версии закреплены; инвентарь обновлён из cargo metadata --locked.

## Обновление этапа 18

Инвентарь пересобран из `cargo metadata --locked --filter-platform aarch64-apple-darwin`
(247 пакетов графа). Новые прямые зависимости этапов 10–18: parry3d-f64 0.31.1
(Apache-2.0), skrifa 0.44.0 и epaint_default_fonts 0.36.2 (шрифт Ubuntu Light,
Ubuntu Font Licence 1.0 — допускает встраивание в PDF), flate2 1.1.10, sha2 0.11.0.
Лицензия «Apache-2.0 OR GPL-2.0-only» используется по Apache-2.0. Средства
независимой проверки (ezdxf, pypdf, IfcOpenShell, matplotlib) установлены только в
`work/verify-venv` и не входят в поставку.

## Импорт моделей

rfd 0.17.2 (MIT) — системное окно выбора файла для импорта IFC. На macOS оно
работает через AppKit (objc2 уже в графе), новых транзитивных зависимостей для
aarch64-apple-darwin нет.

## Экспорт DWG

`acadrust = "=0.6.8"` (MPL-2.0) используется без изменений в
`open-bim-drawing-export`. MPL действует на файлы самой зависимости,
исходники Open BIM распространяются по Apache-2.0. Исходный код зависимости
доступен в [репозитории acadrust](https://github.com/hakanaktt/acadrust/tree/0.6.8)
и в [crates.io](https://crates.io/crates/acadrust/0.6.8). GNU LibreDWG (GPL) и
ezdxf используются внешними командами для проверки и не входят в поставку.

## Проверка NC/DSTV

`dstv = "=0.8.0"` (MIT, © 2022 Thomas Luijken, без зависимостей) — только
dev-dependency `open-bim-nc` для теста `independent_reader`; в поставку и в
[инвентарь](dependency-inventory.csv) не входит. Python-пакет `dstvparser`
0.1.2 (MIT по README; файла LICENSE в пакете нет) ставится скриптом
`tests/nc_flow/verify.py` с PyPI во временное окружение `tests/nc_flow/.venv`
и в репозитории не хранится. Код импортёра NC1 DraftCraft (Apache-2.0 / MIT)
прочитан как свидетельство трактовки DSTV и не копируется. Подробности —
`tests/nc_flow/VERIFICATION.md`.

## Замечания BCF

`open-bim-bcf`: `zip = "=9.9.0"` (MIT, только Deflate через существующую `flate2 = "=1.1.10"`
с прежним Rust-бэкендом; сжатие PDF не меняется),
`roxmltree = "=0.21.2"` (MIT OR Apache-2.0) и `quick-xml = "=0.41.0"` (MIT),
для чтения и записи XML без DTD. В desktop `uuid = "=1.28.0"` (MIT OR
Apache-2.0) выдаёт UUID v4, `jiff = "=1.1.0"` (Unlicense OR MIT) записывает
UTC. Независимая сверка схем и внешнего примера не входит в поставку:
[установка и команда проверки](help/bcf.md#независимая-сверка-xsd-и-внешнего-образца).
