//! Ribbon tabs and command groups. Shift+click opens tool properties.
use super::chrome::{SidePanel, tooltip};
use super::icons::{self, Icon};
use super::{Cmd, Mode, Request, Workbench, commands, theme};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RibbonTab {
    #[default]
    Steel,
    Concrete,
    Rebar,
    Edit,
    View,
    Drawings,
    Manage,
    Analysis,
    Formwork,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 9] = [
        Self::Steel,
        Self::Concrete,
        Self::Rebar,
        Self::Edit,
        Self::View,
        Self::Drawings,
        Self::Manage,
        Self::Analysis,
        Self::Formwork,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Steel => "Металл",
            Self::Concrete => "Бетон",
            Self::Rebar => "Арматура",
            Self::Edit => "Правка",
            Self::View => "Вид",
            Self::Drawings => "Чертежи и отчёты",
            Self::Manage => "Управление",
            Self::Analysis => "Анализ",
            Self::Formwork => "Опалубка",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Self::Steel => Icon::Beam,
            Self::Concrete => Icon::ConcreteColumn,
            Self::Rebar => Icon::Rebar,
            Self::Edit => Icon::Move,
            Self::View => Icon::View3d,
            Self::Drawings => Icon::Drawing,
            Self::Manage => Icon::Properties,
            Self::Analysis => Icon::Clash,
            Self::Formwork => Icon::Panel,
        }
    }

    /// Tabs whose every button is still a future tool are drawn dimmed.
    pub fn available(self) -> bool {
        groups(self)
            .iter()
            .flat_map(|(_, items)| items)
            .any(|i| i.cmd.is_some())
    }
}

/// Which groups fold into a single button so the ribbon fits `available`
/// points: the rightmost groups go first, as in the usual ribbon. Groups not
/// measured yet (width 0) count as expanded.
pub fn collapse(widths: &[f32], available: f32) -> Vec<bool> {
    const FOLDED: f32 = 96.;
    let mut collapsed = vec![false; widths.len()];
    let total = |c: &[bool]| -> f32 {
        widths
            .iter()
            .zip(c)
            .map(|(w, f)| if *f { FOLDED } else { *w } + 8.)
            .sum()
    };
    for i in (0..widths.len()).rev() {
        if total(&collapsed) <= available {
            break;
        }
        if widths[i] > FOLDED {
            collapsed[i] = true;
        }
    }
    collapsed
}

/// A ribbon button: command (None = not available in this release).
#[derive(Clone, Copy)]
pub struct Item {
    pub cmd: Option<Cmd>,
    pub icon: Icon,
    pub label: &'static str,
    /// Drawn as a small button, three to a column.
    pub small: bool,
}

const fn item(cmd: Cmd, icon: Icon, label: &'static str) -> Item {
    Item {
        cmd: Some(cmd),
        icon,
        label,
        small: false,
    }
}
const fn small(cmd: Cmd, icon: Icon, label: &'static str) -> Item {
    Item {
        cmd: Some(cmd),
        icon,
        label,
        small: true,
    }
}

pub const UNAVAILABLE: &str = "Будет в следующем выпуске";

/// Ribbon content: groups of buttons per tab, in the order of the usual
/// steel detailing workflow. Buttons without a command are tools of a later
/// release: shown disabled with a tooltip so the layout stays complete.
pub fn groups(tab: RibbonTab) -> Vec<(&'static str, Vec<Item>)> {
    match tab {
        // Modeling path, left to right. Same order as
        // `interaction::workflow::STEEL_GROUP_ORDER`. Grid and axes stay on
        // «ПРАВКА» as well: that tab is where construction tools live.
        RibbonTab::Steel => vec![
            (
                "Оси и уровни",
                vec![
                    item(Cmd::GridDialog, Icon::Grid, "Сетка"),
                    small(Cmd::ToolAxis, Icon::Axis, "Ось"),
                ],
            ),
            (
                "Колонны и балки",
                vec![
                    item(Cmd::ToolColumn, Icon::Column, "Колонна"),
                    item(Cmd::ToolBeam, Icon::Beam, "Балка"),
                    small(Cmd::ToolCurvedBeam, Icon::CurvedBeam, "Гнутая балка"),
                    small(Cmd::ToolPolyBeam, Icon::PolyBeam, "Полибалка"),
                    small(Cmd::ToolTwin, Icon::TwinBeam, "Сдвоенный профиль"),
                ],
            ),
            (
                "Пластины",
                vec![
                    item(Cmd::ToolPlate, Icon::Plate, "Пластина"),
                    small(Cmd::ToolGusset, Icon::Gusset, "Косынка"),
                    small(Cmd::ToolStiffener, Icon::Stiffener, "Ребро"),
                    small(Cmd::ToolBentPlate, Icon::BentPlate, "Гнутый лист"),
                    small(Cmd::Item, Icon::Plate, "Элемент"),
                    small(Cmd::Families, Icon::Component, "Семейства"),
                ],
            ),
            (
                "Узлы",
                vec![
                    item(Cmd::ComponentCatalog, Icon::Catalog, "Компоненты"),
                    small(Cmd::PanelConnections, Icon::Component, "Узлы"),
                    small(Cmd::AutoConnections, Icon::Component, "Автосоединения"),
                    small(Cmd::FitToProfile, Icon::Component, "Узлы по профилю"),
                    item(Cmd::ToolBolt, Icon::Bolt, "Болт"),
                    item(Cmd::ToolWeld, Icon::Weld, "Сварной шов"),
                    small(
                        Cmd::PanelDetailing,
                        Icon::BoltDetail,
                        "Детали болтового соединения",
                    ),
                    small(Cmd::ToolWeldPolygon, Icon::Weld, "Шов по ломаной"),
                    small(Cmd::ToolWeldOnPart, Icon::Weld, "Шов на детали"),
                ],
            ),
            (
                "Сборка",
                vec![
                    small(Cmd::AssemblyCreate, Icon::Assembly, "Сборка"),
                    small(Cmd::AssemblyAdd, Icon::AssemblyAdd, "Добавить в сборку"),
                    small(
                        Cmd::AssemblyRemove,
                        Icon::AssemblyRemove,
                        "Удалить из сборки",
                    ),
                    small(Cmd::AssemblySetMain, Icon::AssemblyMain, "Главная деталь"),
                    small(Cmd::AssemblyExplode, Icon::AssemblySplit, "Разбить сборку"),
                    small(Cmd::AutoAssemblies, Icon::Assembly, "Сборки по швам"),
                ],
            ),
        ],
        RibbonTab::Concrete => vec![
            (
                "Детали",
                vec![
                    item(Cmd::ConcreteColumn, Icon::ConcreteColumn, "Колонна"),
                    item(Cmd::ConcreteBeam, Icon::ConcreteBeam, "Балка"),
                    item(Cmd::ConcretePanel, Icon::Panel, "Панель"),
                    item(Cmd::ConcreteSlab, Icon::Slab, "Перекрытие"),
                ],
            ),
            (
                "Фундаменты",
                vec![
                    item(Cmd::ConcreteFooting, Icon::Footing, "Столбчатый"),
                    small(Cmd::ConcreteStripFooting, Icon::Footing, "Ленточный"),
                    small(Cmd::ConcreteRaft, Icon::Slab, "Плита"),
                ],
            ),
            (
                "Проёмы",
                vec![
                    small(Cmd::ConcreteOpening, Icon::Delete, "Проём"),
                    small(Cmd::ConcreteRecess, Icon::Delete, "Ниша"),
                ],
            ),
            (
                "Элементы",
                vec![
                    small(Cmd::Item, Icon::Assembly, "Элемент"),
                    small(Cmd::Families, Icon::Component, "Семейства"),
                    small(Cmd::CastUnit, Icon::Assembly, "ЖБ элемент"),
                    small(Cmd::PrecastUnit, Icon::Assembly, "Сборный ЖБ элемент"),
                ],
            ),
            (
                "Бетонирование",
                vec![
                    small(Cmd::PourObjects, Icon::Slab, "Захватки бетонирования"),
                    small(Cmd::PourBreak, Icon::Slab, "Шов бетонирования"),
                    small(Cmd::PourBreakHorizontal, Icon::Slab, "Горизонтальный шов"),
                    small(
                        Cmd::CalculatePours,
                        Icon::Slab,
                        "Рассчитать единицы бетонирования",
                    ),
                ],
            ),
        ],
        RibbonTab::Rebar => vec![
            (
                "Армирование",
                vec![
                    small(Cmd::RebarStirrup, Icon::Rebar, "Поперечные"),
                    small(Cmd::RebarLongitudinal, Icon::Rebar, "Продольные"),
                    small(Cmd::RebarFace, Icon::Rebar, "По грани"),
                    small(Cmd::RebarGuide, Icon::Rebar, "По направляющим"),
                ],
            ),
            (
                "Стержни",
                vec![
                    item(Cmd::RebarMore, Icon::Rebar, "Ещё"),
                    item(Cmd::RebarVisibility, Icon::Show, "Видимость"),
                    item(Cmd::RebarGroup, Icon::Rebar, "Группа стержней"),
                    item(Cmd::RebarSingle, Icon::Rebar, "Один стержень"),
                ],
            ),
        ],
        RibbonTab::Edit => vec![
            (
                "Резка и подгонка",
                vec![
                    small(Cmd::CutPolygon, Icon::Delete, "Вырез по многоугольнику"),
                    small(Cmd::CutLine, Icon::Delete, "Срез по линии"),
                    small(Cmd::CutPart, Icon::Delete, "Вырез по детали"),
                    small(Cmd::FitEnd, Icon::Move, "Подогнать торец детали"),
                    small(Cmd::SplitPart, Icon::Move, "Разбить"),
                    small(Cmd::CombineParts, Icon::Move, "Объединить"),
                    small(Cmd::ExtendTo, Icon::Move, "Удлинить"),
                    small(Cmd::EdgeChamfer, Icon::Plate, "Фаска кромки"),
                    small(Cmd::AddedMaterial, Icon::Plate, "Добавленный материал"),
                ],
            ),
            (
                "Элементы и проверка",
                vec![
                    small(
                        Cmd::ConvertToItem,
                        Icon::Assembly,
                        "Преобразовать деталь в элемент",
                    ),
                    small(
                        Cmd::CreateShape,
                        Icon::Assembly,
                        "Создать форму из геометрии",
                    ),
                    small(
                        Cmd::ComponentEditor,
                        Icon::Component,
                        "Редактор компонентов",
                    ),
                    small(Cmd::SectionEditor, Icon::Component, "Редактор сечений"),
                    small(Cmd::Surfaces, Icon::Plate, "Поверхности"),
                    small(Cmd::CompareParts, Icon::Properties, "Сравнить"),
                    small(Cmd::InquireObject, Icon::Properties, "Запросить"),
                ],
            ),
            (
                "Изменить",
                vec![
                    item(Cmd::Measure, Icon::Measure, "Измерить"),
                    item(Cmd::CopyByPicks, Icon::Copy, "Копировать"),
                    item(Cmd::Paste, Icon::Paste, "Вставить"),
                    small(Cmd::CopyToClipboard, Icon::Copy, "Копировать в буфер"),
                    item(Cmd::MoveByPicks, Icon::Move, "Переместить"),
                    small(Cmd::CopySpecial, Icon::Copy, "Копировать специально"),
                    small(Cmd::MoveSpecial, Icon::Move, "Переместить специально"),
                    small(Cmd::MeasureAngle, Icon::Rotate, "Измерить угол"),
                    small(Cmd::MirrorByPicks, Icon::Mirror, "Зеркало"),
                    small(Cmd::RotateByPicks, Icon::Rotate, "Повернуть"),
                    small(Cmd::DeleteSelected, Icon::Delete, "Удалить"),
                    small(Cmd::PanelEdit, Icon::Properties, "Изменить числами"),
                    small(Cmd::BatchEditor, Icon::Properties, "Пакетный редактор"),
                ],
            ),
            (
                "Построения",
                vec![
                    item(Cmd::GridDialog, Icon::Grid, "Сетка"),
                    small(Cmd::ToolAxis, Icon::Axis, "Ось"),
                    small(Cmd::ConstructionPoint, Icon::SnapEnd, "Точка"),
                    small(Cmd::PointsOnLine, Icon::SnapEnd, "Точки на линии"),
                    small(Cmd::Parametric, Icon::Grid, "Параметрическое моделирование"),
                    small(Cmd::ConstructionLine, Icon::Grid, "Вспомогательная линия"),
                    small(
                        Cmd::ConstructionCircle,
                        Icon::Grid,
                        "Вспомогательная окружность",
                    ),
                    small(Cmd::ModelDimension, Icon::Grid, "Размер"),
                ],
            ),
        ],
        RibbonTab::View => vec![
            (
                "Виды",
                vec![
                    item(Cmd::PanelViews, Icon::View3d, "Виды модели"),
                    small(Cmd::ViewIso, Icon::View3d, "3D"),
                    small(Cmd::ViewFront, Icon::View3d, "Спереди"),
                    small(Cmd::ViewTop, Icon::View3d, "Сверху"),
                    small(Cmd::ViewRight, Icon::View3d, "Справа"),
                    small(Cmd::GridViews, Icon::Grid, "По сетке"),
                    small(Cmd::PlaneOr3d, Icon::View3d, "3D/плоскость"),
                    small(Cmd::ToggleProjection, Icon::View3d, "Перспектива"),
                    small(Cmd::ViewProperties, Icon::Properties, "Свойства вида"),
                ],
            ),
            (
                "Отсечение",
                vec![
                    item(Cmd::ClipPlanePick, Icon::WorkArea, "Отсечение"),
                    small(Cmd::ClipPlaneRemove, Icon::WorkArea, "Убрать отсечение"),
                    small(Cmd::ToggleSection, Icon::WorkArea, "Сечение"),
                    small(Cmd::ToggleWorkArea, Icon::WorkArea, "Рабочая область"),
                    item(
                        Cmd::WorkPlaneThreePoints,
                        Icon::WorkPlane,
                        "Рабочая плоскость",
                    ),
                    small(Cmd::WorkPlaneReset, Icon::WorkPlane, "Глобальная XY"),
                    small(Cmd::Redraw, Icon::View3d, "Перечертить"),
                ],
            ),
            (
                "Визуализация",
                vec![
                    small(Cmd::DisplayWireframe, Icon::View3d, "Каркас"),
                    small(Cmd::DisplayTransparent, Icon::View3d, "Прозрачный"),
                    small(Cmd::DisplayShaded, Icon::View3d, "Тонированный"),
                    small(Cmd::ObjectRepresentation, Icon::Show, "Представление"),
                    small(Cmd::Paint, Icon::Show, "Окрасить"),
                    small(Cmd::Visualizer, Icon::View3d, "Визуализатор"),
                    small(Cmd::ShowAll, Icon::Show, "Показать все"),
                    small(Cmd::HideSelected, Icon::Show, "Скрыть выбранные"),
                    small(Cmd::ShowOnlySelected, Icon::Show, "Только выбранные"),
                ],
            ),
            (
                "Навигация",
                vec![
                    small(Cmd::Fit, Icon::WorkArea, "Вписать"),
                    small(Cmd::FitSelected, Icon::WorkArea, "Вписать выбранные"),
                    small(Cmd::ToggleTheme, Icon::Show, "Тема"),
                    small(
                        Cmd::ToggleExpandedWorkspace,
                        Icon::WorkArea,
                        "Развернуть экран",
                    ),
                    small(Cmd::ZoomIn, Icon::Search, "Увеличить"),
                    small(Cmd::ZoomOut, Icon::Search, "Уменьшить"),
                    small(Cmd::PreviousView, Icon::Search, "Предыдущий вид"),
                    small(Cmd::RotationCentre, Icon::View3d, "Центр вращения"),
                    small(Cmd::Fly, Icon::View3d, "Облёт"),
                    small(Cmd::Screenshot, Icon::View3d, "Снимок экрана"),
                ],
            ),
        ],
        RibbonTab::Drawings => vec![
            (
                "Чертежи",
                vec![
                    item(Cmd::DocumentManager, Icon::Drawing, "Диспетчер документов"),
                    small(Cmd::PartDrawing, Icon::Drawing, "Чертёж детали"),
                    small(Cmd::AssemblyDrawing, Icon::Drawing, "Чертёж сборки"),
                    small(Cmd::GeneralDrawing, Icon::Drawing, "Чертёж общего вида"),
                    small(Cmd::RebarDrawing, Icon::Drawing, "Чертёж КЖ"),
                    small(Cmd::FormworkDrawing, Icon::Drawing, "Чертёж опалубки"),
                    small(
                        Cmd::PrecastDrawing,
                        Icon::Drawing,
                        "Схема сборных элементов",
                    ),
                    small(Cmd::DrawingWizard, Icon::Drawing, "Мастер чертежей"),
                    small(Cmd::ModeDrawings, Icon::Drawing, "Список чертежей"),
                    small(Cmd::DrawingProperties, Icon::Properties, "Свойства чертежа"),
                    small(
                        Cmd::DrawingPrototypes,
                        Icon::Catalog,
                        "Каталог чертежей-прототипов",
                    ),
                    small(Cmd::MultiDrawing, Icon::Drawing, "Комплексный чертёж"),
                    small(Cmd::UpdateDrawing, Icon::Drawing, "Обновить"),
                    small(Cmd::ExportPdf, Icon::Drawing, "PDF"),
                    small(Cmd::ExportDxf, Icon::Drawing, "DXF"),
                    small(Cmd::ExportDwg, Icon::Drawing, "DWG"),
                ],
            ),
            (
                "Нумерация",
                vec![
                    item(Cmd::NumberAndCheck, Icon::Numbering, "Выполнить нумерацию"),
                    small(Cmd::PanelClash, Icon::Numbering, "Настройки нумерации"),
                    small(Cmd::ControlNumbers, Icon::Numbering, "Контрольные номера"),
                    small(Cmd::ChangeNumber, Icon::Numbering, "Изменить номер"),
                ],
            ),
            (
                "Отчёты и выпуск",
                vec![
                    item(Cmd::ModeReports, Icon::Report, "Отчёты"),
                    small(Cmd::RefreshReports, Icon::Report, "Сформировать"),
                    small(Cmd::ExportCsv, Icon::Report, "CSV"),
                    small(Cmd::GeneralData, Icon::Drawing, "Общие данные"),
                    small(Cmd::DocumentInfo, Icon::Drawing, "Основная надпись"),
                    small(Cmd::ReleaseSet, Icon::Report, "Выпустить комплект"),
                    small(Cmd::IssueSet, Icon::Report, "Выдать комплект"),
                    small(Cmd::RecordChange, Icon::Report, "Записать изменение"),
                    small(Cmd::ExportPackage, Icon::Report, "Пакет ПДЭ"),
                ],
            ),
            (
                "Графика",
                vec![
                    small(Cmd::DrawDimension, Icon::Drawing, "Размер"),
                    small(Cmd::DrawLine, Icon::Drawing, "Линия"),
                    small(Cmd::DrawPolyline, Icon::Drawing, "Полилиния"),
                    small(Cmd::DrawRectangle, Icon::Drawing, "Прямоугольник"),
                    small(Cmd::DrawCircle, Icon::Drawing, "Окружность"),
                    small(Cmd::DrawHatch, Icon::Drawing, "Штриховка"),
                    small(Cmd::DrawWipeout, Icon::Drawing, "Маскировка"),
                    small(Cmd::DrawText, Icon::Drawing, "Текст"),
                    small(Cmd::DrawNode, Icon::Drawing, "Узел"),
                ],
            ),
        ],
        RibbonTab::Manage => vec![
            (
                "Проект",
                vec![
                    item(Cmd::PanelModelTree, Icon::Grid, "Организатор"),
                    small(Cmd::BuildingHierarchy, Icon::Grid, "Иерархия здания"),
                    small(Cmd::Phases, Icon::Assembly, "Стадии"),
                    small(Cmd::PanelClash, Icon::Clash, "Проверка на коллизии"),
                    small(Cmd::ModelCheck, Icon::Clash, "Проверка модели"),
                ],
            ),
            (
                "Обмен",
                vec![
                    small(Cmd::ExportIfc, Icon::Ifc, "Экспорт IFC"),
                    small(Cmd::ExportIfc43, Icon::Ifc, "Экспорт IFC4.3"),
                    small(Cmd::ImportIfc, Icon::Ifc, "Импорт IFC"),
                    small(Cmd::ReferenceModels, Icon::Ifc, "Опорные модели"),
                    small(Cmd::BcfTopics, Icon::Clash, "Замечания (BCF)"),
                    small(Cmd::ImportBcf, Icon::Ifc, "Импорт BCF"),
                    small(Cmd::ExportBcf, Icon::Ifc, "Экспорт BCF"),
                    small(Cmd::ConvertIfc, Icon::Ifc, "Преобразовать объекты IFC"),
                    small(Cmd::ExportNc, Icon::Ifc, "Экспорт NC"),
                    small(Cmd::Plugins, Icon::Component, "Плагины"),
                    small(Cmd::Sharing, Icon::Component, "Совместная работа"),
                ],
            ),
            (
                "Планирование",
                vec![
                    small(Cmd::LayoutManager, Icon::Grid, "Диспетчер разбивок"),
                    small(Cmd::Locks, Icon::Properties, "Блокировки"),
                    small(Cmd::Tasks, Icon::Report, "Задания"),
                    small(Cmd::Sequences, Icon::Numbering, "Последовательности"),
                    small(Cmd::Lots, Icon::Assembly, "Партии"),
                    small(Cmd::ProjectStatus, Icon::Report, "Статус проекта"),
                ],
            ),
        ],
        RibbonTab::Analysis => vec![
            (
                "Расчётная модель",
                vec![
                    item(
                        Cmd::AnalysisModels,
                        Icon::Assembly,
                        "Расчётные и проектные модели",
                    ),
                    item(Cmd::LoadGroups, Icon::Properties, "Группы нагрузок"),
                    item(Cmd::AddLoad, Icon::Move, "Загрузить"),
                ],
            ),
            (
                "Узлы",
                vec![
                    item(Cmd::AnalysisNode, Icon::Component, "Узел"),
                    small(Cmd::RigidLink, Icon::Component, "Жёсткая связь"),
                    small(Cmd::MergeNodes, Icon::Component, "Объединить узлы"),
                ],
            ),
            (
                "Свойства",
                vec![
                    small(
                        Cmd::AnalysisPart,
                        Icon::Properties,
                        "Свойства детали в расчётах",
                    ),
                    small(Cmd::LoadProperties, Icon::Properties, "Свойства нагрузки"),
                    small(Cmd::ResetAnalysis, Icon::Properties, "Сбросить изменения"),
                    small(
                        Cmd::CopyAnalysis,
                        Icon::Properties,
                        "Получить расчётные свойства",
                    ),
                    small(Cmd::NodeNumbers, Icon::Numbering, "Номера узлов"),
                    small(Cmd::BarNumbers, Icon::Numbering, "Номера элементов"),
                ],
            ),
        ],
        RibbonTab::Formwork => vec![(
            "Опалубка",
            vec![
                item(Cmd::FormworkPanels, Icon::Panel, "Щиты опалубки"),
                item(Cmd::FormworkProps, Icon::Column, "Опоры"),
                small(Cmd::FormworkSchedule, Icon::Report, "Ведомость опалубки"),
                small(Cmd::FormworkDrawing, Icon::Drawing, "Чертёж опалубки"),
            ],
        )],
    }
}

impl Workbench {
    pub(super) fn select_ribbon_tab(&mut self, tab: RibbonTab) {
        self.ribbon_tab = tab;
        if tab != RibbonTab::Drawings {
            self.mode = Mode::Model;
        }
    }

    fn design_menu(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        use Cmd::*;
        let flows: &[(&str, &[(&str, Cmd)])] = &[
            (
                "КМ",
                &[
                    ("Оси и уровни", GridDialog),
                    ("Виды по осям", GridViews),
                    ("Колонны", ToolColumn),
                    ("Балки и связи", ToolBeam),
                    ("Семейства", Families),
                    ("Узлы", ComponentCatalog),
                    ("Общий вид", GeneralDrawing),
                ],
            ),
            (
                "КМД",
                &[
                    ("Подогнать торец", FitEnd),
                    ("Ребро жёсткости", ToolStiffener),
                    ("Болты", ToolBolt),
                    ("Сварка", ToolWeld),
                    ("Создать сборку", AssemblyCreate),
                    ("Нумерация", NumberAndCheck),
                    ("Прототипы чертежей", DrawingPrototypes),
                    ("Сборочный чертёж", AssemblyDrawing),
                    ("Деталь", PartDrawing),
                    ("Экспорт NC", ExportNc),
                ],
            ),
            (
                "КЖ",
                &[
                    ("Фундамент", ConcreteFooting),
                    ("Колонна", ConcreteColumn),
                    ("Балка", ConcreteBeam),
                    ("Плита", ConcreteSlab),
                    ("Проём", ConcreteOpening),
                    ("Группа стержней", RebarGroup),
                    ("Хомуты", RebarStirrup),
                    ("Видимость арматуры", RebarVisibility),
                    ("Опалубка", FormworkPanels),
                    ("Ведомость опалубки", FormworkSchedule),
                    ("Чертёж КЖ", RebarDrawing),
                    ("Чертёж опалубки", FormworkDrawing),
                ],
            ),
            (
                "Выпуск",
                &[
                    ("Проверка модели", ModelCheck),
                    ("Коллизии", PanelClash),
                    ("Общие данные", GeneralData),
                    ("Диспетчер документов", DocumentManager),
                    ("Мастер чертежей", DrawingWizard),
                    ("Обновить чертёж", UpdateDrawing),
                    ("Отчёты", ModeReports),
                    ("Выпустить комплект", ReleaseSet),
                    ("PDF", ExportPdf),
                    ("DXF", ExportDxf),
                    ("DWG", ExportDwg),
                ],
            ),
        ];
        for &(title, items) in flows {
            ui.menu_button(title, |ui| {
                for &(label, cmd) in items {
                    if ui
                        .add_enabled(!self.busy(), egui::Button::new(label))
                        .on_hover_text(tooltip(cmd))
                        .clicked()
                    {
                        ui.close();
                        self.run(cmd, requests);
                    }
                }
            });
        }
    }

    pub(super) fn ribbon(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        egui::Panel::top("ribbon tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                self.file_menu(ui, requests);
                ui.separator();
                let compact = ui.available_width() < 800.;
                egui::ScrollArea::horizontal()
                    .id_salt("ribbon tabs scroll")
                    .max_height(42.)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.;
                            self.design_menu(ui, requests);
                            ui.separator();
                            for tab in RibbonTab::ALL {
                                let available = tab.available();
                                let selected = self.ribbon_tab == tab;
                                let tip = if available { tab.title() } else { UNAVAILABLE };
                                let response = if compact && !selected {
                                    icons::button(
                                        ui,
                                        tab.icon(),
                                        16.,
                                        None,
                                        tab.title(),
                                        tip,
                                        available,
                                        false,
                                    )
                                } else {
                                    icons::small_button(
                                        ui,
                                        tab.icon(),
                                        tab.title(),
                                        tip,
                                        available,
                                        selected,
                                    )
                                };
                                if tab == self.ribbon_tab
                                    && self.focus_target == Some(super::FocusArea::Ribbon)
                                {
                                    self.focus_target = None;
                                    response.request_focus();
                                }
                                if self.keytips == super::keytips::KeyTips::Tabs
                                    && let Some(tip) = super::keytips::tab_tip(tab)
                                {
                                    super::keytips::badge(ui.ctx(), response.rect, tip);
                                }
                                if response.clicked() {
                                    self.select_ribbon_tab(tab);
                                }
                            }
                        });
                    });
            });
        });
        let fill = theme::ribbon_bg(ui.visuals());
        egui::Panel::top("ribbon")
            .frame(egui::Frame::side_top_panel(ui.style()).fill(fill))
            .show(ui, |ui| {
                let tab = self.ribbon_tab;
                let leading_id = egui::Id::new(("ribbon leading width", tab.title()));
                let leading = ui.data(|d| d.get_temp::<f32>(leading_id)).unwrap_or(46.);
                let available = ui.available_width() - leading;
                let groups = groups(tab);
                // Widths of the expanded groups, measured on earlier frames.
                let widths_id = egui::Id::new(("ribbon group widths", tab.title()));
                let mut widths: Vec<f32> = ui
                    .data(|d| d.get_temp(widths_id))
                    .unwrap_or_else(|| vec![0.; groups.len()]);
                widths.resize(groups.len(), 0.);
                let height_id = widths_id.with("group height");
                let previous_height = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(70.);
                let mut group_height = 70_f32;
                let collapsed = collapse(&widths, available);
                let all = super::keytips::tab_items(tab);
                let tips = super::keytips::button_tips(&all.iter().collect::<Vec<_>>());
                let mut k = 0;
                egui::ScrollArea::horizontal()
                    .id_salt("ribbon scroll")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let row_start = ui.cursor().left();
                            ui.set_min_height(92.);
                            self.select_tools(ui, requests);
                            ui.separator();
                            let leading = ui.cursor().left() - row_start;
                            ui.data_mut(|d| d.insert_temp(leading_id, leading));
                            for (i, (name, items)) in groups.iter().enumerate() {
                                if collapsed[i] {
                                    // Too narrow a window: the group folds into one
                                    // button that lists its tools.
                                    let response = icons::button(
                                        ui,
                                        items[0].icon,
                                        30.,
                                        Some(name),
                                        name,
                                        name,
                                        true,
                                        false,
                                    );
                                    egui::Popup::menu(&response).show(|ui| {
                                        ui.vertical(|ui| {
                                            for it in items {
                                                let item = Item { small: true, ..*it };
                                                self.ribbon_button(
                                                    ui, &item, &tips, &mut k, requests,
                                                );
                                            }
                                        });
                                    });
                                    // Keep the KeyTip numbering of the folded tools.
                                    k = k.max(groups[..=i].iter().map(|(_, it)| it.len()).sum());
                                    ui.separator();
                                    continue;
                                }
                                let group_start = ui.cursor().left();
                                ui.vertical(|ui| {
                                    let row = ui.horizontal(|ui| {
                                        ui.set_min_height(70.);
                                        // Large buttons in a row, small ones in columns of three.
                                        let mut column: Vec<&Item> = Vec::new();
                                        let mut cells: Vec<Vec<&Item>> = Vec::new();
                                        for it in items {
                                            if it.small {
                                                column.push(it);
                                                if column.len() == 3 {
                                                    cells.push(std::mem::take(&mut column));
                                                }
                                            } else {
                                                if !column.is_empty() {
                                                    cells.push(std::mem::take(&mut column));
                                                }
                                                cells.push(vec![it]);
                                            }
                                        }
                                        if !column.is_empty() {
                                            cells.push(column);
                                        }
                                        for cell in cells {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.;
                                                for it in cell {
                                                    self.ribbon_button(
                                                        ui, it, &tips, &mut k, requests,
                                                    );
                                                }
                                            });
                                        }
                                    });
                                    let height = row.response.rect.height();
                                    group_height = group_height.max(height);
                                    // Align captions without growing the ribbon beyond its tallest group.
                                    ui.add_space((previous_height - height).max(0.));
                                    ui.label(egui::RichText::new(*name).small().weak());
                                });
                                ui.separator();
                                // collapse() adds eight points per group. Keep
                                // the remaining separator and spacing here.
                                widths[i] = (ui.cursor().left() - group_start - 8.).max(0.);
                            }
                        })
                    });
                ui.data_mut(|d| {
                    d.insert_temp(widths_id, widths);
                    d.insert_temp(height_id, group_height);
                });
            });
    }

    fn file_menu(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        let response = icons::small_button(
            ui,
            Icon::Folder,
            "Файл",
            "Создать, открыть, сохранить, импортировать или экспортировать",
            true,
            false,
        );
        egui::Popup::menu(&response).show(|ui| {
            for cmd in [
                Cmd::NewProject,
                Cmd::OpenProject,
                Cmd::SaveProject,
                Cmd::SaveProjectAs,
                Cmd::ExampleFrame,
                Cmd::ExportIfc,
                Cmd::ExportIfc43,
                Cmd::ImportIfc,
                Cmd::ReleaseSet,
            ] {
                if ui.button(commands::caption(cmd)).clicked() {
                    ui.close();
                    self.run(cmd, requests);
                }
            }
        });
    }

    /// Select (arrow) and inquire (?) buttons at the start of every ribbon
    /// tab, each opening its list of commands.
    fn select_tools(&mut self, ui: &mut egui::Ui, requests: &mut Vec<Request>) {
        ui.vertical(|ui| {
            for (icon, name, cmds) in [
                (
                    Icon::Select,
                    "Выбор",
                    &[Cmd::SelectAll, Cmd::SelectPrevious, Cmd::SelectionFilter][..],
                ),
                (
                    Icon::Help,
                    "Запрос",
                    &[
                        Cmd::InquireObject,
                        Cmd::Measure,
                        Cmd::MeasureAngle,
                        Cmd::CompareParts,
                    ][..],
                ),
            ] {
                let response = icons::button(ui, icon, 22., None, name, name, !self.busy(), false);
                egui::Popup::menu(&response).show(|ui| {
                    for cmd in cmds {
                        if ui.button(commands::caption(*cmd)).clicked() {
                            ui.close();
                            self.run(*cmd, requests);
                        }
                    }
                });
            }
        });
    }

    /// One ribbon button: runs its command, shows its KeyTip.
    fn ribbon_button(
        &mut self,
        ui: &mut egui::Ui,
        it: &Item,
        tips: &[Option<char>],
        k: &mut usize,
        requests: &mut Vec<Request>,
    ) {
        let enabled = it.cmd.is_some() && !self.busy();
        let tip = it.cmd.map_or(UNAVAILABLE.to_string(), tooltip);
        let selected = it.cmd.is_some_and(|c| self.ribbon_selected(c));
        let response = if it.small {
            icons::small_command(ui, it.icon, it.label, &tip, enabled, selected)
        } else {
            icons::button(
                ui,
                it.icon,
                30.,
                Some(it.label),
                it.label,
                &tip,
                enabled,
                selected,
            )
        };
        if self.keytips == super::keytips::KeyTips::Buttons
            && let Some(t) = tips.get(*k).copied().flatten()
        {
            super::keytips::badge(ui.ctx(), response.rect, t);
        }
        *k += 1;
        if response.clicked()
            && let Some(cmd) = it.cmd
        {
            self.shortcut_hint = commands::faster_hint(cmd);
            self.run(cmd, requests);
            // Shift+click a tool opens its properties.
            if ui.input(|i| i.modifiers.shift) {
                self.mode = Mode::Model;
                self.side_panel = Some(match cmd {
                    Cmd::ToolBolt | Cmd::ToolWeld | Cmd::ToolWeldPolygon | Cmd::ToolWeldOnPart => {
                        SidePanel::Detailing
                    }
                    _ => SidePanel::Properties,
                });
            }
        }
    }

    fn ribbon_selected(&self, cmd: Cmd) -> bool {
        use crate::tools::ToolKind as K;
        let tool = match cmd {
            Cmd::ToolColumn => Some(K::Column),
            Cmd::ToolBeam => Some(K::Beam),
            Cmd::ToolPlate => Some(K::Plate),
            Cmd::ToolAxis => Some(K::Axis),
            Cmd::ConcreteColumn => Some(K::ConcreteColumn),
            Cmd::ConcreteBeam => Some(K::ConcreteBeam),
            Cmd::ConcretePanel => Some(K::Panel),
            Cmd::ConcreteSlab => Some(K::Slab),
            Cmd::ConcreteFooting => Some(K::Footing),
            Cmd::ConcreteStripFooting => Some(K::StripFooting),
            Cmd::ConcreteRaft => Some(K::Raft),
            _ => None,
        };
        tool.is_some() && self.engine.tool == tool
            || cmd == Cmd::ModeDrawings && self.mode == Mode::Drawings
            || cmd == Cmd::ModeReports && self.mode == Mode::Reports
            || cmd == Cmd::ToggleSection && self.section_enabled
            || cmd == Cmd::ToolBolt
                && self.detail.tool == Some(crate::interaction::tools::DetailTool::Bolt)
            || cmd == Cmd::ToolWeld
                && self.detail.tool == Some(crate::interaction::tools::DetailTool::Weld)
            || cmd == Cmd::ToolWeldPolygon
                && self.detail.tool == Some(crate::interaction::tools::DetailTool::WeldPolygon)
            || cmd == Cmd::ToolWeldOnPart
                && self.detail.tool == Some(crate::interaction::tools::DetailTool::WeldOnPart)
            || cmd == Cmd::ToggleWorkArea && self.work_area
            || cmd == Cmd::Fly && self.view_tools.fly
            || cmd == Cmd::ToolGusset
                && self.trim.tool == Some(crate::interaction::trim::TrimTool::Gusset)
            || cmd == Cmd::ToolStiffener
                && self.trim.tool == Some(crate::interaction::trim::TrimTool::Stiffener)
    }
}
