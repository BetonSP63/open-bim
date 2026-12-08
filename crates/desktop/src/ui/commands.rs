//! Command registry: every main command has a Russian label, a category, an
//! optional keyboard shortcut and search keywords for the command palette.
use eframe::egui::{Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cmd {
    NewProject,
    OpenProject,
    SaveProject,
    SaveProjectAs,
    ExampleFrame,
    Undo,
    Redo,
    ModeModel,
    ModeDrawings,
    ModeReports,
    Palette,
    Help,
    Fit,
    ViewIso,
    DisplayWireframe,
    DisplayTransparent,
    DisplayShaded,
    ViewFront,
    ViewTop,
    ViewRight,
    ToolAxis,
    ToolBeam,
    ToolCurvedBeam,
    ToolPolyBeam,
    ToolBentPlate,
    ToolTwin,
    ToolColumn,
    ToolPlate,
    ConcreteColumn,
    ConcreteBeam,
    ConcretePanel,
    ConcreteSlab,
    ConcreteFooting,
    ConcreteStripFooting,
    ConcreteRaft,
    ConcreteOpening,
    ConcreteRecess,
    CastUnit,
    PrecastUnit,
    PourObjects,
    PourBreak,
    PourBreakHorizontal,
    CalculatePours,
    RebarStirrup,
    RebarLongitudinal,
    RebarFace,
    RebarGuide,
    RebarMore,
    RebarVisibility,
    RebarGroup,
    RebarSingle,
    FormworkPanels,
    FormworkProps,
    FormworkSchedule,
    FormworkDrawing,
    Item,
    Families,
    AddedMaterial,
    ConvertToItem,
    CreateShape,
    ToolGusset,
    ToolStiffener,
    ToolBolt,
    ToolWeld,
    ToolWeldPolygon,
    ToolWeldOnPart,
    GridDialog,
    DrawDimension,
    DrawLine,
    DrawPolyline,
    DrawRectangle,
    DrawCircle,
    DrawHatch,
    DrawWipeout,
    DrawText,
    DrawNode,
    DrawView,
    DrawSection,
    AssemblyCreate,
    AssemblyAdd,
    AssemblyRemove,
    AssemblySetMain,
    AssemblyExplode,
    ConstructionPoint,
    PointsOnLine,
    ConstructionLine,
    ConstructionCircle,
    ModelDimension,
    FitEnd,
    CutLine,
    CutPart,
    CutPolygon,
    SplitPart,
    CombineParts,
    ExtendTo,
    DocumentInfo,
    MoveByPicks,
    CopyByPicks,
    MirrorByPicks,
    RotateByPicks,
    CopySpecial,
    MoveSpecial,
    SelectPrevious,
    ToggleRollover,
    ToggleComponentSymbols,
    SelectionFilter,
    ToggleDragDrop,
    FitSelected,
    ShowOnlySelected,
    ToggleDirectModification,
    SelectAll,
    UndoPick,
    CycleFocus,
    FocusSearch,
    ComponentCatalog,
    ComponentEditor,
    SectionEditor,
    AutoConnections,
    FitToProfile,
    GridViews,
    PanelViews,
    PlaneOr3d,
    ToggleContextual,
    Measure,
    MeasureAngle,
    InquireObject,
    CompareParts,
    ClipPlanePick,
    ObjectRepresentation,
    ControlNumbers,
    ClipPlaneRemove,
    CreateElement,
    CancelTool,
    FinishPicks,
    ToggleOrtho,
    PanelProperties,
    PanelEdit,
    PanelDetailing,
    PanelConnections,
    PanelClash,
    ModelCheck,
    PanelModelTree,
    DeleteSelected,
    ToggleProjection,
    ShowAll,
    HideSelected,
    ToggleSection,
    ToggleWorkArea,
    ToggleTheme,
    ToggleExpandedWorkspace,
    WorkPlaneThreePoints,
    WorkPlaneReset,
    EditProperty,
    ApplyProperty,
    NumberAndCheck,
    ExportIfc,
    ExportIfc43,
    ExportNc,
    ImportIfc,
    ReferenceModels,
    BcfTopics,
    ImportBcf,
    ExportBcf,
    DocumentManager,
    DrawingWizard,
    Plugins,
    Sharing,
    PublishShared,
    CopyToClipboard,
    Paste,
    BatchEditor,
    ViewProperties,
    EdgeChamfer,
    DrawingProperties,
    DrawingPrototypes,
    ChangeNumber,
    Surfaces,
    LayoutManager,
    ConvertIfc,
    MultiDrawing,
    MultiAssemblyDrawing,
    Visualizer,
    AnalysisModels,
    LoadGroups,
    AddLoad,
    AnalysisNode,
    RigidLink,
    MergeNodes,
    AnalysisPart,
    LoadProperties,
    ResetAnalysis,
    CopyAnalysis,
    NodeNumbers,
    BarNumbers,
    Parametric,
    Paint,
    Redraw,
    ZoomIn,
    ZoomOut,
    PreviousView,
    RotationCentre,
    Fly,
    Screenshot,
    Phases,
    Lots,
    Sequences,
    Locks,
    Tasks,
    ProjectStatus,
    BuildingHierarchy,
    PartDrawing,
    AssemblyDrawing,
    GeneralDrawing,
    RebarDrawing,
    PrecastDrawing,
    GeneralData,
    UpdateDrawing,
    ExportPdf,
    ExportDxf,
    ExportDwg,
    RefreshReports,
    AutoAssemblies,
    ExportCsv,
    IssueSet,
    RecordChange,
    ExportPackage,
    ReleaseSet,
    CancelJob,
}

const CMD: Modifiers = Modifiers::COMMAND;
const SHIFT_CMD: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::COMMAND
};
const ALT: Modifiers = Modifiers::ALT;
const SHIFT_ALT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::ALT
};
/// The usual detailing shortcuts use Ctrl; on macOS this is the Control key,
/// distinct from ⌘ (system clipboard, window commands).
const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const NONE: Modifiers = Modifiers::NONE;
const SHIFT_CTRL: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};
// Command and Control are separate keys on Mac but the same key on Windows.
// Keep the familiar file/search shortcuts and move colliding CAD commands.
const CAD_CTRL: Modifiers = if cfg!(target_os = "macos") {
    CTRL
} else {
    SHIFT_CTRL
};
const REDO: Option<KeyboardShortcut> = if cfg!(target_os = "macos") {
    s(SHIFT_CMD, Key::Z)
} else {
    s(CTRL, Key::Y)
};
pub const MODEL_CLIPBOARD_MARKER: &str = "Open BIM: объекты модели";

pub struct Spec {
    pub cmd: Cmd,
    pub label: &'static str,
    pub category: &'static str,
    pub shortcut: Option<KeyboardShortcut>,
    pub keywords: &'static str,
}

const fn s(modifiers: Modifiers, key: Key) -> Option<KeyboardShortcut> {
    Some(KeyboardShortcut::new(modifiers, key))
}

pub const ALL: &[Spec] = &[
    Spec {
        cmd: Cmd::NewProject,
        label: "Новый проект",
        category: "Файл",
        shortcut: s(CMD, Key::N),
        keywords: "создать пустой new",
    },
    Spec {
        cmd: Cmd::OpenProject,
        label: "Открыть проект",
        category: "Файл",
        shortcut: s(CMD, Key::O),
        keywords: "загрузить obim open",
    },
    Spec {
        cmd: Cmd::SaveProject,
        label: "Сохранить проект",
        category: "Файл",
        shortcut: s(CMD, Key::S),
        keywords: "записать save",
    },
    Spec {
        cmd: Cmd::SaveProjectAs,
        label: "Сохранить как…",
        category: "Файл",
        shortcut: s(SHIFT_CMD, Key::S),
        keywords: "копия файл другое имя save as",
    },
    Spec {
        cmd: Cmd::ExampleFrame,
        label: "Открыть контрольный каркас",
        category: "Файл",
        shortcut: None,
        keywords: "пример example",
    },
    Spec {
        cmd: Cmd::ExportIfc,
        label: "Экспорт IFC4",
        category: "Файл",
        shortcut: s(CMD, Key::E),
        keywords: "ifc обмен выгрузить",
    },
    Spec {
        cmd: Cmd::ExportIfc43,
        label: "Экспорт IFC4.3",
        category: "Файл",
        shortcut: None,
        keywords: "ifc ifc4x3 4.3 обмен выгрузить мосты инфраструктура",
    },
    Spec {
        cmd: Cmd::ExportNc,
        label: "Экспорт NC (DSTV)",
        category: "Файл",
        shortcut: None,
        keywords: "nc dstv nc1 станок чпу производство",
    },
    Spec {
        cmd: Cmd::ImportIfc,
        label: "Импорт IFC (IFC2x3, IFC4, IFC4.3)",
        category: "Файл",
        shortcut: s(CMD, Key::I),
        keywords: "ifc обмен загрузить импорт модели внешних программ ifc2x3 ifc4x3",
    },
    Spec {
        cmd: Cmd::BcfTopics,
        label: "Замечания (BCF)",
        category: "Обмен",
        shortcut: None,
        keywords: "bcf замечания комментарии к модели коллизии ракурс импорт экспорт bcfzip",
    },
    Spec {
        cmd: Cmd::ImportBcf,
        label: "Импорт BCF",
        category: "Обмен",
        shortcut: None,
        keywords: "bcfzip загрузить замечания",
    },
    Spec {
        cmd: Cmd::ExportBcf,
        label: "Экспорт BCF",
        category: "Обмен",
        shortcut: None,
        keywords: "bcfzip сохранить замечания",
    },
    Spec {
        cmd: Cmd::ReferenceModels,
        label: "Опорные модели",
        category: "Обмен",
        shortcut: None,
        keywords: "связь ссылка связанный reference IFC обновить общие координаты",
    },
    Spec {
        cmd: Cmd::Undo,
        label: "Отменить",
        category: "Правка",
        shortcut: s(CMD, Key::Z),
        keywords: "undo назад",
    },
    Spec {
        cmd: Cmd::Redo,
        label: "Повторить",
        category: "Правка",
        shortcut: REDO,
        keywords: "redo вперёд",
    },
    Spec {
        cmd: Cmd::EditProperty,
        label: "Изменить свойство выбранных",
        category: "Правка",
        shortcut: s(CMD, Key::L),
        keywords: "свойство марка атрибут property",
    },
    Spec {
        cmd: Cmd::ApplyProperty,
        label: "Применить свойство",
        category: "Правка",
        shortcut: None,
        keywords: "свойство применить",
    },
    Spec {
        cmd: Cmd::ModeModel,
        label: "Режим: 3D модель",
        category: "Вид",
        shortcut: s(NONE, Key::F2),
        keywords: "модель 3d",
    },
    Spec {
        cmd: Cmd::ModeDrawings,
        label: "Режим: чертежи",
        category: "Вид",
        shortcut: s(NONE, Key::F3),
        keywords: "чертёж лист",
    },
    Spec {
        cmd: Cmd::ModeReports,
        label: "Режим: ведомости",
        category: "Вид",
        shortcut: s(NONE, Key::F4),
        keywords: "отчёт спецификация",
    },
    Spec {
        cmd: Cmd::Fit,
        label: "Вписать модель",
        category: "Вид",
        shortcut: s(NONE, Key::Home),
        keywords: "zoom fit показать всё",
    },
    Spec {
        cmd: Cmd::ViewIso,
        label: "Вид: изометрия",
        category: "Вид",
        shortcut: s(NONE, Key::Num1),
        keywords: "изометрия",
    },
    Spec {
        cmd: Cmd::ViewFront,
        label: "Вид: спереди",
        category: "Вид",
        shortcut: s(NONE, Key::Num2),
        keywords: "фасад",
    },
    Spec {
        cmd: Cmd::ViewTop,
        label: "Вид: сверху",
        category: "Вид",
        shortcut: s(NONE, Key::Num3),
        keywords: "план",
    },
    Spec {
        cmd: Cmd::DisplayWireframe,
        label: "Отображение: каркас",
        category: "Вид",
        shortcut: s(CTRL, Key::Num1),
        keywords: "рёбра линии wireframe",
    },
    Spec {
        cmd: Cmd::DisplayTransparent,
        label: "Отображение: полупрозрачный",
        category: "Вид",
        shortcut: s(CTRL, Key::Num2),
        keywords: "прозрачность прозрачный",
    },
    Spec {
        cmd: Cmd::DisplayShaded,
        label: "Отображение: тонированный",
        category: "Вид",
        shortcut: s(CTRL, Key::Num4),
        keywords: "заливка shaded",
    },
    Spec {
        cmd: Cmd::ViewRight,
        label: "Вид: справа",
        category: "Вид",
        shortcut: s(NONE, Key::Num4),
        keywords: "боковой",
    },
    Spec {
        cmd: Cmd::Palette,
        label: "Поиск команд",
        category: "Справка",
        shortcut: s(CMD, Key::P),
        keywords: "команда найти palette",
    },
    Spec {
        cmd: Cmd::Help,
        label: "Горячие клавиши",
        category: "Справка",
        shortcut: s(NONE, Key::F1),
        keywords: "справка помощь клавиши",
    },
    Spec {
        cmd: Cmd::ToolAxis,
        label: "Инструмент: ось",
        category: "Моделирование",
        shortcut: s(ALT, Key::A),
        keywords: "сетка axis",
    },
    Spec {
        cmd: Cmd::ToolBeam,
        label: "Инструмент: балка",
        category: "Моделирование",
        shortcut: s(ALT, Key::B),
        keywords: "beam",
    },
    Spec {
        cmd: Cmd::ToolCurvedBeam,
        label: "Гнутая балка",
        category: "Металл",
        shortcut: None,
        keywords: "балка дуга радиус три точки",
    },
    Spec {
        cmd: Cmd::ToolPolyBeam,
        label: "Полибалка",
        category: "Металл",
        shortcut: None,
        keywords: "балка ломаная скругление",
    },
    Spec {
        cmd: Cmd::ToolBentPlate,
        label: "Гнутый лист",
        category: "Металл",
        shortcut: None,
        keywords: "лист сгиб развёртка",
    },
    Spec {
        cmd: Cmd::ToolTwin,
        label: "Сдвоенный профиль",
        category: "Моделирование",
        shortcut: None,
        keywords: "сдвоенный парный два уголка швеллера спаренный twin profile",
    },
    Spec {
        cmd: Cmd::ConcreteColumn,
        label: "Железобетонная колонна",
        category: "Бетон",
        shortcut: None,
        keywords: "колонна жб бетон монолит",
    },
    Spec {
        cmd: Cmd::ConcreteBeam,
        label: "Железобетонная балка",
        category: "Бетон",
        shortcut: None,
        keywords: "балка ригель жб бетон",
    },
    Spec {
        cmd: Cmd::ConcretePanel,
        label: "Панель",
        category: "Бетон",
        shortcut: None,
        keywords: "стена панель жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteSlab,
        label: "Перекрытие",
        category: "Бетон",
        shortcut: None,
        keywords: "плита перекрытие жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteFooting,
        label: "Столбчатый фундамент",
        category: "Бетон",
        shortcut: None,
        keywords: "фундамент столбчатый подошва подколонник подушка ростверк жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteStripFooting,
        label: "Ленточный фундамент",
        category: "Бетон",
        shortcut: None,
        keywords: "фундамент ленточный лента жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteRaft,
        label: "Фундаментная плита",
        category: "Бетон",
        shortcut: None,
        keywords: "фундамент плита плитный ростверк жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteOpening,
        label: "Проём",
        category: "Бетон",
        shortcut: None,
        keywords: "проём отверстие окно дверь плита стена жб бетон",
    },
    Spec {
        cmd: Cmd::ConcreteRecess,
        label: "Ниша",
        category: "Бетон",
        shortcut: None,
        keywords: "ниша углубление штраба плита стена жб бетон",
    },
    Spec {
        cmd: Cmd::CastUnit,
        label: "ЖБ элемент",
        category: "Бетон",
        shortcut: None,
        keywords: "сборка бетон монолит литой элемент",
    },
    Spec {
        cmd: Cmd::PrecastUnit,
        label: "Сборный ЖБ элемент",
        category: "Бетон",
        shortcut: None,
        keywords: "сборный элемент сборка бетон литой",
    },
    Spec {
        cmd: Cmd::PourObjects,
        label: "Захватки бетонирования",
        category: "Бетон",
        shortcut: None,
        keywords: "захватка бетонирование объём объекты",
    },
    Spec {
        cmd: Cmd::PourBreak,
        label: "Шов бетонирования",
        category: "Бетон",
        shortcut: None,
        keywords: "шов захватка разрез бетонирование",
    },
    Spec {
        cmd: Cmd::PourBreakHorizontal,
        label: "Горизонтальный шов",
        category: "Бетон",
        shortcut: None,
        keywords: "шов горизонтальный захватка ярус отметка бетонирование",
    },
    Spec {
        cmd: Cmd::CalculatePours,
        label: "Рассчитать единицы бетонирования",
        category: "Бетон",
        shortcut: None,
        keywords: "единицы бетонирования расчёт объём",
    },
    Spec {
        cmd: Cmd::RebarStirrup,
        label: "Поперечная арматура",
        category: "Армирование",
        shortcut: None,
        keywords: "хомуты поперечные стержни армирование",
    },
    Spec {
        cmd: Cmd::RebarLongitudinal,
        label: "Продольная арматура",
        category: "Армирование",
        shortcut: None,
        keywords: "продольные стержни армирование",
    },
    Spec {
        cmd: Cmd::RebarFace,
        label: "Арматура по грани",
        category: "Армирование",
        shortcut: None,
        keywords: "сетка грань плита стена армирование",
    },
    Spec {
        cmd: Cmd::RebarGuide,
        label: "Стержень по направляющим",
        category: "Армирование",
        shortcut: None,
        keywords: "гнутый стержень полилиния армирование",
    },
    Spec {
        cmd: Cmd::RebarMore,
        label: "Свойства арматуры и ведомость",
        category: "Армирование",
        shortcut: None,
        keywords: "ещё ведомость расход стали диаметр класс эскиз детали позиция",
    },
    Spec {
        cmd: Cmd::RebarVisibility,
        label: "Видимость арматуры",
        category: "Армирование",
        shortcut: None,
        keywords: "показать скрыть арматура",
    },
    Spec {
        cmd: Cmd::RebarGroup,
        label: "Группа стержней",
        category: "Армирование",
        shortcut: None,
        keywords: "раскладка шаг стержни",
    },
    Spec {
        cmd: Cmd::RebarSingle,
        label: "Один стержень",
        category: "Армирование",
        shortcut: None,
        keywords: "стержень арматура",
    },
    Spec {
        cmd: Cmd::FormworkPanels,
        label: "Щиты опалубки",
        category: "Опалубка",
        shortcut: None,
        keywords: "опалубка щиты площадь",
    },
    Spec {
        cmd: Cmd::FormworkProps,
        label: "Опоры опалубки",
        category: "Опалубка",
        shortcut: None,
        keywords: "стойки опоры подпорки перекрытие",
    },
    Spec {
        cmd: Cmd::FormworkDrawing,
        label: "Чертёж опалубки",
        category: "Опалубка",
        shortcut: None,
        keywords: "чертёж опалубка схема раскладка щиты стойки formwork",
    },
    Spec {
        cmd: Cmd::FormworkSchedule,
        label: "Ведомость опалубки",
        category: "Опалубка",
        shortcut: None,
        keywords: "ведомость опалубка площадь щиты опоры",
    },
    Spec {
        cmd: Cmd::Item,
        label: "Элемент",
        category: "Построения",
        shortcut: None,
        keywords: "элемент форма вставить каталог форм",
    },
    Spec {
        cmd: Cmd::Families,
        label: "Семейства",
        category: "Построения",
        shortcut: None,
        keywords: "семейство параметрическое типоразмер каталог разместить столик стремянка",
    },
    Spec {
        cmd: Cmd::AddedMaterial,
        label: "Добавленный материал",
        category: "Построения",
        shortcut: None,
        keywords: "добавить материал наплавка пластина",
    },
    Spec {
        cmd: Cmd::ConvertToItem,
        label: "Преобразовать деталь в элемент",
        category: "Построения",
        shortcut: None,
        keywords: "элемент форма преобразовать",
    },
    Spec {
        cmd: Cmd::CreateShape,
        label: "Создать форму из геометрии",
        category: "Построения",
        shortcut: None,
        keywords: "форма каталог геометрия",
    },
    Spec {
        cmd: Cmd::ToolColumn,
        label: "Инструмент: колонна",
        category: "Моделирование",
        shortcut: s(ALT, Key::C),
        keywords: "column стойка",
    },
    Spec {
        cmd: Cmd::ToolPlate,
        label: "Инструмент: контурная плита",
        category: "Моделирование",
        shortcut: s(SHIFT_ALT, Key::P),
        keywords: "пластина plate лист",
    },
    Spec {
        cmd: Cmd::ToolGusset,
        label: "Инструмент: косынка",
        category: "Моделирование",
        shortcut: s(ALT, Key::G),
        keywords: "фасонка gusset",
    },
    Spec {
        cmd: Cmd::ToolStiffener,
        label: "Инструмент: ребро жёсткости",
        category: "Моделирование",
        shortcut: s(ALT, Key::S),
        keywords: "ребро stiffener",
    },
    Spec {
        cmd: Cmd::ToolBolt,
        label: "Болт по двум точкам",
        category: "Моделирование",
        shortcut: None,
        keywords: "болт болтовая группа bolt отверстия",
    },
    Spec {
        cmd: Cmd::ToolWeld,
        label: "Сварной шов между деталями",
        category: "Моделирование",
        shortcut: None,
        keywords: "шов сварка weld",
    },
    Spec {
        cmd: Cmd::ToolWeldPolygon,
        label: "Сварной шов по ломаной",
        category: "Моделирование",
        shortcut: None,
        keywords: "шов сварка ломаная многоугольник точки polygon weld",
    },
    Spec {
        cmd: Cmd::ToolWeldOnPart,
        label: "Сварной шов на детали",
        category: "Моделирование",
        shortcut: None,
        keywords: "шов сварка на детали труба продольный weld on part",
    },
    Spec {
        cmd: Cmd::MoveByPicks,
        label: "Переместить по точкам",
        category: "Правка",
        shortcut: s(CTRL, Key::M),
        keywords: "переместить сдвинуть move",
    },
    Spec {
        cmd: Cmd::CopyByPicks,
        label: "Копировать по точкам",
        category: "Правка",
        shortcut: if cfg!(target_os = "macos") {
            s(CTRL, Key::C)
        } else {
            s(SHIFT_CTRL, Key::D)
        },
        keywords: "копировать копия copy",
    },
    Spec {
        cmd: Cmd::MirrorByPicks,
        label: "Зеркально по двум точкам",
        category: "Правка",
        shortcut: None,
        keywords: "зеркало отразить mirror",
    },
    Spec {
        cmd: Cmd::RotateByPicks,
        label: "Повернуть по точкам",
        category: "Правка",
        shortcut: None,
        keywords: "повернуть поворот rotate",
    },
    Spec {
        cmd: Cmd::CopySpecial,
        label: "Копировать — специальное",
        category: "Правка",
        shortcut: None,
        keywords: "копировать специальное линейно поворот зеркало плоскость массив copy special",
    },
    Spec {
        cmd: Cmd::MoveSpecial,
        label: "Переместить — специальное",
        category: "Правка",
        shortcut: None,
        keywords: "переместить специальное линейно поворот зеркало плоскость move special",
    },
    Spec {
        cmd: Cmd::SelectPrevious,
        label: "Предыдущий выбор",
        category: "Выбор",
        shortcut: s(ALT, Key::P),
        keywords: "предыдущий выбор select previous",
    },
    Spec {
        cmd: Cmd::ToggleRollover,
        label: "Подсветка под курсором",
        category: "Выбор",
        shortcut: s(NONE, Key::H),
        keywords: "подсветка наведение rollover highlight",
    },
    Spec {
        cmd: Cmd::ToggleComponentSymbols,
        label: "Символы узлов",
        category: "Выбор",
        shortcut: None,
        keywords: "символ узла компонент состояние соединение component symbol",
    },
    Spec {
        cmd: Cmd::SelectionFilter,
        label: "Фильтр выбора",
        category: "Выбор",
        shortcut: s(CTRL, Key::G),
        keywords: "фильтр выбора профиль материал имя класс filter",
    },
    Spec {
        cmd: Cmd::ToggleDragDrop,
        label: "Перетаскивание",
        category: "Выбор",
        shortcut: None,
        keywords: "перетаскивание drag drop переместить мышью",
    },
    Spec {
        cmd: Cmd::FitSelected,
        label: "Вписать выбранные",
        category: "Вид",
        shortcut: s(SHIFT, Key::Space),
        keywords: "масштаб выбранные zoom selected",
    },
    Spec {
        cmd: Cmd::ShowOnlySelected,
        label: "Показать только выбранные",
        category: "Вид",
        shortcut: None,
        keywords: "показать только выбранные изолировать",
    },
    Spec {
        cmd: Cmd::ToggleDirectModification,
        label: "Прямое изменение (ручки)",
        category: "Правка",
        shortcut: s(NONE, Key::D),
        keywords: "прямое изменение ручки direct modification",
    },
    Spec {
        cmd: Cmd::SelectAll,
        label: "Выбрать все",
        category: "Правка",
        shortcut: s(CTRL, Key::A),
        keywords: "выбрать все select all",
    },
    Spec {
        cmd: Cmd::GridViews,
        label: "Виды по линиям сетки",
        category: "Вид",
        shortcut: None,
        keywords: "виды планы фасады сетка",
    },
    Spec {
        cmd: Cmd::PanelViews,
        label: "Панель: виды модели",
        category: "Вид",
        shortcut: s(CAD_CTRL, Key::I),
        keywords: "виды модели список",
    },
    Spec {
        cmd: Cmd::PlaneOr3d,
        label: "Переключить 3D / плоский вид",
        category: "Вид",
        shortcut: if cfg!(target_os = "macos") {
            s(CTRL, Key::P)
        } else {
            s(SHIFT_CTRL, Key::Num3)
        },
        keywords: "3d план плоский вид",
    },
    Spec {
        cmd: Cmd::ToggleContextual,
        label: "Контекстная панель",
        category: "Вид",
        shortcut: s(CAD_CTRL, Key::K),
        keywords: "контекстная панель свойства у курсора",
    },
    Spec {
        cmd: Cmd::Measure,
        label: "Измерить расстояние",
        category: "Вид",
        shortcut: s(NONE, Key::F),
        keywords: "измерить расстояние рулетка measure",
    },
    Spec {
        cmd: Cmd::MeasureAngle,
        label: "Измерить угол",
        category: "Вид",
        shortcut: None,
        keywords: "измерить угол градусы angle measure",
    },
    Spec {
        cmd: Cmd::InquireObject,
        label: "Запросить объект",
        category: "Вид",
        shortcut: None,
        keywords: "запрос свойства сведения масса площадь inquire",
    },
    Spec {
        cmd: Cmd::CompareParts,
        label: "Сравнить детали",
        category: "Вид",
        shortcut: None,
        keywords: "сравнить детали позиции отличия нумерация compare",
    },
    Spec {
        cmd: Cmd::ControlNumbers,
        label: "Контрольные номера…",
        category: "Моделирование",
        shortcut: None,
        keywords: "контрольные номера монтаж порядок сборки erection control number",
    },
    Spec {
        cmd: Cmd::ObjectRepresentation,
        label: "Представление объектов…",
        category: "Вид",
        shortcut: None,
        keywords: "представление объектов группы цвет прозрачность скрыть object representation",
    },
    Spec {
        cmd: Cmd::ClipPlanePick,
        label: "Секущая плоскость по точке",
        category: "Вид",
        shortcut: None,
        keywords: "секущая плоскость разрез отсечь clip plane",
    },
    Spec {
        cmd: Cmd::ClipPlaneRemove,
        label: "Убрать секущую плоскость",
        category: "Вид",
        shortcut: None,
        keywords: "секущая плоскость убрать удалить clip plane",
    },
    Spec {
        cmd: Cmd::GridDialog,
        label: "Сетка осей…",
        category: "Моделирование",
        shortcut: None,
        keywords: "сетка оси grid уровни",
    },
    Spec {
        cmd: Cmd::CreateElement,
        label: "Создать элемент по полям инструмента",
        category: "Моделирование",
        shortcut: s(CMD, Key::Enter),
        keywords: "создать построить",
    },
    Spec {
        cmd: Cmd::CycleFocus,
        label: "Следующая область окна",
        category: "Вид",
        shortcut: s(NONE, Key::F6),
        keywords: "фокус область панель клавиатура f6",
    },
    Spec {
        cmd: Cmd::FocusSearch,
        label: "Поиск в модели",
        category: "Правка",
        shortcut: s(CMD, Key::F),
        keywords: "поиск найти объект",
    },
    Spec {
        cmd: Cmd::ComponentCatalog,
        label: "Каталог компонентов…",
        category: "Детали",
        shortcut: s(CAD_CTRL, Key::F),
        keywords: "компоненты узлы соединения каталог пластина шарнир база",
    },
    Spec {
        cmd: Cmd::ComponentEditor,
        label: "Редактор компонентов…",
        category: "Детали",
        shortcut: None,
        keywords: "компонент свой создать редактор узел шаблон мои компоненты изменить",
    },
    Spec {
        cmd: Cmd::SectionEditor,
        label: "Редактор сечений…",
        category: "Детали",
        shortcut: None,
        keywords: "сечение профиль параметрический сварной лист пользовательский контур двутавр коробка",
    },
    Spec {
        cmd: Cmd::AutoConnections,
        label: "Автосоединения",
        category: "Детали",
        shortcut: None,
        keywords: "автосоединения автоматически узлы соединения правила все балки база",
    },
    Spec {
        cmd: Cmd::FitToProfile,
        label: "Подобрать узлы по профилю",
        category: "Детали",
        shortcut: None,
        keywords: "подбор размеры узла по профилю сечению автоумолчания болт толщина пластины",
    },
    Spec {
        cmd: Cmd::UndoPick,
        label: "Убрать последнюю точку",
        category: "Моделирование",
        shortcut: s(NONE, Key::Backspace),
        keywords: "отменить точку назад backspace",
    },
    Spec {
        cmd: Cmd::FinishPicks,
        label: "Завершить контур / повторить команду",
        category: "Моделирование",
        shortcut: s(NONE, Key::Enter),
        keywords: "enter завершить повторить",
    },
    Spec {
        cmd: Cmd::PanelProperties,
        label: "Панель: свойства",
        category: "Панели",
        shortcut: None,
        keywords: "свойства параметры",
    },
    Spec {
        cmd: Cmd::PanelEdit,
        label: "Панель: правка выбранных",
        category: "Панели",
        shortcut: None,
        keywords: "переместить копировать повернуть зеркало",
    },
    Spec {
        cmd: Cmd::PanelDetailing,
        label: "Панель: болты, отверстия и швы",
        category: "Панели",
        shortcut: None,
        keywords: "болт отверстие сварка деталировка",
    },
    Spec {
        cmd: Cmd::PanelConnections,
        label: "Панель: узлы",
        category: "Панели",
        shortcut: None,
        keywords: "узел соединение база торцевая уголок",
    },
    Spec {
        cmd: Cmd::PanelClash,
        label: "Панель: нумерация и коллизии",
        category: "Панели",
        shortcut: None,
        keywords: "коллизии отчёт позиции",
    },
    Spec {
        cmd: Cmd::ModelCheck,
        label: "Проверка модели",
        category: "Панели",
        shortcut: None,
        keywords: "свободный конец дубль болт лист уровень",
    },
    Spec {
        cmd: Cmd::PanelModelTree,
        label: "Панель: дерево модели",
        category: "Панели",
        shortcut: None,
        keywords: "дерево список объекты",
    },
    Spec {
        cmd: Cmd::DeleteSelected,
        label: "Удалить выбранные",
        category: "Правка",
        shortcut: s(NONE, Key::Delete),
        keywords: "удалить delete",
    },
    Spec {
        cmd: Cmd::ToggleProjection,
        label: "Перспектива / ортогональная проекция",
        category: "Вид",
        shortcut: s(NONE, Key::P),
        keywords: "перспектива орто проекция",
    },
    Spec {
        cmd: Cmd::ShowAll,
        label: "Показать все объекты",
        category: "Вид",
        shortcut: None,
        keywords: "показать видимость",
    },
    Spec {
        cmd: Cmd::HideSelected,
        label: "Скрыть выбранные",
        category: "Вид",
        shortcut: None,
        keywords: "скрыть видимость",
    },
    Spec {
        cmd: Cmd::ToggleSection,
        label: "Сечение по высоте",
        category: "Вид",
        shortcut: None,
        keywords: "сечение отсечение клип",
    },
    Spec {
        cmd: Cmd::ToggleWorkArea,
        label: "Рабочая область",
        category: "Вид",
        shortcut: None,
        keywords: "рабочая область габарит рамка",
    },
    Spec {
        cmd: Cmd::ViewProperties,
        label: "Свойства вида",
        category: "Вид",
        shortcut: None,
        keywords: "свойства вида имя проекция глубина вида",
    },
    Spec {
        cmd: Cmd::Paint,
        label: "Окрасить",
        category: "Вид",
        shortcut: None,
        keywords: "окрасить цвет выделить временно",
    },
    Spec {
        cmd: Cmd::Redraw,
        label: "Перечертить",
        category: "Вид",
        shortcut: None,
        keywords: "перечертить обновить вид перерисовать",
    },
    Spec {
        cmd: Cmd::ZoomIn,
        label: "Увеличить",
        category: "Вид",
        shortcut: None,
        keywords: "масштаб увеличить приблизить",
    },
    Spec {
        cmd: Cmd::ZoomOut,
        label: "Уменьшить",
        category: "Вид",
        shortcut: None,
        keywords: "масштаб уменьшить отдалить",
    },
    Spec {
        cmd: Cmd::PreviousView,
        label: "Предыдущий вид",
        category: "Вид",
        shortcut: None,
        keywords: "масштаб предыдущий вид назад камера",
    },
    Spec {
        cmd: Cmd::RotationCentre,
        label: "Центр вращения",
        category: "Вид",
        shortcut: None,
        keywords: "центр вращения точка поворота переход",
    },
    Spec {
        cmd: Cmd::Fly,
        label: "Облёт",
        category: "Вид",
        shortcut: None,
        keywords: "облёт полёт навигация вперёд",
    },
    Spec {
        cmd: Cmd::Screenshot,
        label: "Снимок экрана",
        category: "Вид",
        shortcut: None,
        keywords: "снимок экрана картинка png изображение",
    },
    Spec {
        cmd: Cmd::ToggleExpandedWorkspace,
        label: "Развернуть рабочую область",
        category: "Вид",
        shortcut: s(NONE, Key::F11),
        keywords: "полноэкранный режим скрыть панели вернуть панели",
    },
    Spec {
        cmd: Cmd::ToggleTheme,
        label: "Светлая / тёмная тема",
        category: "Вид",
        shortcut: None,
        keywords: "тема светлая тёмная",
    },
    Spec {
        cmd: Cmd::WorkPlaneThreePoints,
        label: "Рабочая плоскость по трём точкам",
        category: "Правка",
        shortcut: None,
        keywords: "рабочая плоскость 3 точки",
    },
    Spec {
        cmd: Cmd::WorkPlaneReset,
        label: "Рабочая плоскость: глобальная XY",
        category: "Правка",
        shortcut: None,
        keywords: "рабочая плоскость сброс начало",
    },
    Spec {
        cmd: Cmd::ToggleOrtho,
        label: "Ортогонально (углы 45°)",
        category: "Привязки",
        shortcut: s(NONE, Key::O),
        keywords: "орто ortho угол 90",
    },
    Spec {
        cmd: Cmd::CancelTool,
        label: "Прервать",
        category: "Моделирование",
        shortcut: s(NONE, Key::Escape),
        keywords: "escape выход",
    },
    Spec {
        cmd: Cmd::NumberAndCheck,
        label: "Нумерация и проверка коллизий",
        category: "Проверка",
        shortcut: s(CMD, Key::K),
        keywords: "коллизии позиции марки clash",
    },
    Spec {
        cmd: Cmd::CopyToClipboard,
        label: "Копировать в буфер",
        category: "Правка",
        shortcut: s(CMD, Key::C),
        keywords: "буфер обмена копировать вставить",
    },
    Spec {
        cmd: Cmd::Paste,
        label: "Вставить",
        category: "Правка",
        shortcut: s(CMD, Key::V),
        keywords: "вставить буфер обмена paste",
    },
    Spec {
        cmd: Cmd::BatchEditor,
        label: "Пакетный редактор",
        category: "Правка",
        shortcut: None,
        keywords: "пакетный групповой изменить свойство заменить имя массово",
    },
    Spec {
        cmd: Cmd::Phases,
        label: "Стадии",
        category: "Управление",
        shortcut: None,
        keywords: "стадия этап очередь текущая назначить",
    },
    Spec {
        cmd: Cmd::Lots,
        label: "Партии",
        category: "Управление",
        shortcut: None,
        keywords: "партия поставка отгрузка лот",
    },
    Spec {
        cmd: Cmd::Sequences,
        label: "Последовательности",
        category: "Управление",
        shortcut: None,
        keywords: "последовательность монтаж порядок номер",
    },
    Spec {
        cmd: Cmd::Locks,
        label: "Блокировки",
        category: "Управление",
        shortcut: None,
        keywords: "блокировать заблокировать запрет изменения",
    },
    Spec {
        cmd: Cmd::Tasks,
        label: "Задания",
        category: "Управление",
        shortcut: None,
        keywords: "задание график сроки начало окончание план",
    },
    Spec {
        cmd: Cmd::ProjectStatus,
        label: "Статус проекта",
        category: "Управление",
        shortcut: None,
        keywords: "статус дата выполнено в работе запланировано визуализация",
    },
    Spec {
        cmd: Cmd::BuildingHierarchy,
        label: "Иерархия здания",
        category: "Управление",
        shortcut: None,
        keywords: "площадка здание этаж уровень ifc структура",
    },
    Spec {
        cmd: Cmd::Sharing,
        label: "Совместная работа",
        category: "Управление",
        shortcut: None,
        keywords: "общая модель папка сеть ревизия",
    },
    Spec {
        cmd: Cmd::PublishShared,
        label: "Сохранить в общую модель",
        category: "Управление",
        shortcut: s(SHIFT_CMD, Key::M),
        keywords: "совместная работа публикация ревизия",
    },
    Spec {
        cmd: Cmd::Plugins,
        label: "Плагины",
        category: "Моделирование",
        shortcut: None,
        keywords: "плагин расширение макрос программа ряд колонн",
    },
    Spec {
        cmd: Cmd::DrawingProperties,
        label: "Свойства чертежа",
        category: "Чертежи",
        shortcut: None,
        keywords: "свойства чертежа формат лист масштаб кратность ориентация",
    },
    Spec {
        cmd: Cmd::DrawingPrototypes,
        label: "Каталог чертежей-прототипов",
        category: "Чертежи",
        shortcut: None,
        keywords: "прототип образец каталог клонировать шаблон чертежа",
    },
    Spec {
        cmd: Cmd::ChangeNumber,
        label: "Изменить номер",
        category: "Чертежи",
        shortcut: None,
        keywords: "изменить номер марка позиция нумерация вручную",
    },
    Spec {
        cmd: Cmd::Surfaces,
        label: "Поверхности",
        category: "Свойства",
        shortcut: None,
        keywords: "поверхность покрытие окраска цинкование огнезащита площадь обработка",
    },
    Spec {
        cmd: Cmd::LayoutManager,
        label: "Диспетчер разбивок",
        category: "Управление",
        shortcut: None,
        keywords: "разбивка разбивочные точки координаты узлы сетки геодезия csv",
    },
    Spec {
        cmd: Cmd::ConvertIfc,
        label: "Преобразовать объекты IFC",
        category: "Файл",
        shortcut: None,
        keywords: "ifc преобразовать конвертировать импорт объекты guid опорная модель",
    },
    Spec {
        cmd: Cmd::DrawingWizard,
        label: "Мастер чертежей",
        category: "Чертежи",
        shortcut: None,
        keywords: "автоматически чертежи марки клонирование образец правила",
    },
    Spec {
        cmd: Cmd::DocumentManager,
        label: "Менеджер документов",
        category: "Чертежи",
        shortcut: s(CAD_CTRL, Key::L),
        keywords: "список чертежей документы выдать обновить комплект",
    },
    Spec {
        cmd: Cmd::PartDrawing,
        label: "Чертёж детали",
        category: "Чертежи",
        shortcut: s(CMD, Key::D),
        keywords: "кмд деталь",
    },
    Spec {
        cmd: Cmd::MultiDrawing,
        label: "Комплексный чертёж деталей",
        category: "Чертежи",
        shortcut: None,
        keywords: "комплексный чертёж несколько деталей на листе кмд multi",
    },
    Spec {
        cmd: Cmd::MultiAssemblyDrawing,
        label: "Комплексный чертёж сборок",
        category: "Чертежи",
        shortcut: None,
        keywords: "комплексный чертёж несколько сборок на листе кмд multi",
    },
    Spec {
        cmd: Cmd::Visualizer,
        label: "Визуализатор",
        category: "Вид",
        shortcut: None,
        keywords: "визуализация рендер изображение тени солнце фотореалистичный png",
    },
    Spec {
        cmd: Cmd::AnalysisModels,
        label: "Расчётные и проектные модели",
        category: "Анализ",
        shortcut: None,
        keywords: "расчётная модель анализ узлы элементы экспорт csv",
    },
    Spec {
        cmd: Cmd::LoadGroups,
        label: "Группы нагрузок",
        category: "Анализ",
        shortcut: None,
        keywords: "нагрузки группы загружения постоянная снег ветер коэффициент",
    },
    Spec {
        cmd: Cmd::AddLoad,
        label: "Загрузить",
        category: "Анализ",
        shortcut: None,
        keywords: "нагрузка сосредоточенная линейная по площади загрузить",
    },
    Spec {
        cmd: Cmd::AnalysisNode,
        label: "Узел расчётной модели",
        category: "Анализ",
        shortcut: None,
        keywords: "узел расчётная модель точка",
    },
    Spec {
        cmd: Cmd::RigidLink,
        label: "Жёсткая связь",
        category: "Анализ",
        shortcut: None,
        keywords: "жёсткая связь узлы абсолютно жёсткое тело",
    },
    Spec {
        cmd: Cmd::MergeNodes,
        label: "Объединить узлы",
        category: "Анализ",
        shortcut: None,
        keywords: "объединить узлы слить совместить",
    },
    Spec {
        cmd: Cmd::AnalysisPart,
        label: "Свойства детали в расчётах",
        category: "Анализ",
        shortcut: None,
        keywords: "шарнир ферменный стержень не учитывать смещение оси",
    },
    Spec {
        cmd: Cmd::LoadProperties,
        label: "Свойства нагрузки",
        category: "Анализ",
        shortcut: None,
        keywords: "нагрузка изменить удалить величина группа",
    },
    Spec {
        cmd: Cmd::ResetAnalysis,
        label: "Сбросить изменения",
        category: "Анализ",
        shortcut: None,
        keywords: "сбросить расчётные свойства по умолчанию",
    },
    Spec {
        cmd: Cmd::CopyAnalysis,
        label: "Получить расчётные свойства",
        category: "Анализ",
        shortcut: None,
        keywords: "скопировать расчётные свойства образец",
    },
    Spec {
        cmd: Cmd::NodeNumbers,
        label: "Номера узлов",
        category: "Анализ",
        shortcut: None,
        keywords: "номера узлов расчётная модель",
    },
    Spec {
        cmd: Cmd::BarNumbers,
        label: "Номера элементов",
        category: "Анализ",
        shortcut: None,
        keywords: "номера элементов стержней расчётная модель",
    },
    Spec {
        cmd: Cmd::Parametric,
        label: "Параметрическое моделирование",
        category: "Построения",
        shortcut: None,
        keywords: "параметры переменные формула связать размер пролёт высота",
    },
    Spec {
        cmd: Cmd::AssemblyDrawing,
        label: "Чертёж сборки",
        category: "Чертежи",
        shortcut: None,
        keywords: "кмд сборка",
    },
    Spec {
        cmd: Cmd::GeneralDrawing,
        label: "Общий вид A1",
        category: "Чертежи",
        shortcut: None,
        keywords: "км общий вид",
    },
    Spec {
        cmd: Cmd::PrecastDrawing,
        label: "Схема сборных элементов",
        category: "Чертежи",
        shortcut: s(SHIFT_CMD, Key::J),
        keywords: "кж схема расположения сборные элементы спецификация",
    },
    Spec {
        cmd: Cmd::RebarDrawing,
        label: "Чертёж КЖ",
        category: "Чертежи",
        shortcut: None,
        keywords: "кж армирование плита балка колонна стена сетка каркас ведомость деталей разрез",
    },
    Spec {
        cmd: Cmd::GeneralData,
        label: "Общие данные",
        category: "Чертежи",
        shortcut: None,
        keywords: "ведомость рабочих чертежей общие указания первый лист",
    },
    Spec {
        cmd: Cmd::UpdateDrawing,
        label: "Обновить чертёж по модели",
        category: "Чертежи",
        shortcut: s(CMD, Key::U),
        keywords: "актуализировать устарел",
    },
    Spec {
        cmd: Cmd::ExportPdf,
        label: "Экспорт чертежа в PDF",
        category: "Чертежи",
        shortcut: s(SHIFT_CMD, Key::P),
        keywords: "pdf печать",
    },
    Spec {
        cmd: Cmd::ExportDwg,
        label: "Экспорт DWG",
        category: "Чертежи",
        shortcut: None,
        keywords: "выгрузка чертежа autocad dwg",
    },
    Spec {
        cmd: Cmd::ExportDxf,
        label: "Экспорт чертежа в DXF",
        category: "Чертежи",
        shortcut: None,
        keywords: "dxf cad",
    },
    Spec {
        cmd: Cmd::RefreshReports,
        label: "Сформировать ведомости",
        category: "Ведомости",
        shortcut: s(CMD, Key::R),
        keywords: "спецификация масса",
    },
    Spec {
        cmd: Cmd::AutoAssemblies,
        label: "Сборки по заводским швам",
        category: "Ведомости",
        shortcut: None,
        keywords: "сборка марка",
    },
    Spec {
        cmd: Cmd::IssueSet,
        label: "Выдать комплект",
        category: "Чертежи",
        shortcut: None,
        keywords: "выпуск выдача комплект км кмд",
    },
    Spec {
        cmd: Cmd::RecordChange,
        label: "Записать изменение комплекта",
        category: "Чертежи",
        shortcut: None,
        keywords: "изменение изм разрешение зам нов аннул",
    },
    Spec {
        cmd: Cmd::ExportPackage,
        label: "Выпустить пакет ПДЭ",
        category: "Чертежи",
        shortcut: None,
        keywords: "пакет электронных документов удостоверяющий лист ул обложка титульный",
    },
    Spec {
        cmd: Cmd::ExportCsv,
        label: "Экспорт ведомостей CSV",
        category: "Ведомости",
        shortcut: None,
        keywords: "csv excel",
    },
    Spec {
        cmd: Cmd::ConstructionPoint,
        label: "Точка",
        category: "Построения",
        shortcut: None,
        keywords: "точки построение вспомогательная точка",
    },
    Spec {
        cmd: Cmd::PointsOnLine,
        label: "Точки на линии",
        category: "Построения",
        shortcut: None,
        keywords: "точки деление отрезка равные части",
    },
    Spec {
        cmd: Cmd::ConstructionLine,
        label: "Вспомогательная линия",
        category: "Построения",
        shortcut: None,
        keywords: "построение линия вспомогательная",
    },
    Spec {
        cmd: Cmd::ConstructionCircle,
        label: "Вспомогательная окружность",
        category: "Построения",
        shortcut: None,
        keywords: "построение окружность круг",
    },
    Spec {
        cmd: Cmd::ModelDimension,
        label: "Размер в модели",
        category: "Построения",
        shortcut: None,
        keywords: "размер измерить расстояние",
    },
    Spec {
        cmd: Cmd::FitEnd,
        label: "Подогнать торец",
        category: "Подгонка",
        shortcut: None,
        keywords: "подгонка торец обрезать fit",
    },
    Spec {
        cmd: Cmd::CutLine,
        label: "Разрезать линией",
        category: "Подгонка",
        shortcut: None,
        keywords: "рез линия обрезать",
    },
    Spec {
        cmd: Cmd::CutPart,
        label: "Разрезать деталью",
        category: "Подгонка",
        shortcut: None,
        keywords: "рез деталью вырез",
    },
    Spec {
        cmd: Cmd::CutPolygon,
        label: "Разрезать многоугольником",
        category: "Подгонка",
        shortcut: None,
        keywords: "рез контур многоугольник вырез",
    },
    Spec {
        cmd: Cmd::EdgeChamfer,
        label: "Фаска кромки",
        category: "Подгонка",
        shortcut: None,
        keywords: "фаска кромки скос разделка под сварку срезать ребро",
    },
    Spec {
        cmd: Cmd::SplitPart,
        label: "Разделить",
        category: "Подгонка",
        shortcut: None,
        keywords: "разделить разбить split",
    },
    Spec {
        cmd: Cmd::CombineParts,
        label: "Объединить",
        category: "Подгонка",
        shortcut: None,
        keywords: "объединить соединить combine",
    },
    Spec {
        cmd: Cmd::ExtendTo,
        label: "Удлинить до точки",
        category: "Подгонка",
        shortcut: None,
        keywords: "удлинить продлить extend",
    },
    Spec {
        cmd: Cmd::AssemblyCreate,
        label: "Создать сборку",
        category: "Сборка",
        shortcut: None,
        keywords: "сборка создать из выбранных assembly",
    },
    Spec {
        cmd: Cmd::AssemblyAdd,
        label: "Добавить в сборку",
        category: "Сборка",
        shortcut: None,
        keywords: "сборка добавить деталь",
    },
    Spec {
        cmd: Cmd::AssemblyRemove,
        label: "Удалить из сборки",
        category: "Сборка",
        shortcut: None,
        keywords: "сборка удалить исключить деталь",
    },
    Spec {
        cmd: Cmd::AssemblySetMain,
        label: "Сделать главной деталью",
        category: "Сборка",
        shortcut: None,
        keywords: "сборка главная деталь",
    },
    Spec {
        cmd: Cmd::AssemblyExplode,
        label: "Разбить сборку",
        category: "Сборка",
        shortcut: None,
        keywords: "сборка разбить разобрать",
    },
    Spec {
        cmd: Cmd::DrawDimension,
        label: "Чертёж: размер по точкам",
        category: "Чертежи",
        shortcut: None,
        keywords: "размер чертёж цепь",
    },
    Spec {
        cmd: Cmd::DrawLine,
        label: "Чертёж: линия",
        category: "Чертежи",
        shortcut: None,
        keywords: "линия чертёж",
    },
    Spec {
        cmd: Cmd::DrawPolyline,
        label: "Чертёж: полилиния",
        category: "Чертежи",
        shortcut: None,
        keywords: "полилиния ломаная",
    },
    Spec {
        cmd: Cmd::DrawRectangle,
        label: "Чертёж: прямоугольник",
        category: "Чертежи",
        shortcut: None,
        keywords: "прямоугольник рамка",
    },
    Spec {
        cmd: Cmd::DrawCircle,
        label: "Чертёж: окружность",
        category: "Чертежи",
        shortcut: None,
        keywords: "окружность круг",
    },
    Spec {
        cmd: Cmd::DrawHatch,
        label: "Чертёж: штриховка",
        category: "Чертежи",
        shortcut: None,
        keywords: "штриховка разрез сечение",
    },
    Spec {
        cmd: Cmd::DrawWipeout,
        label: "Чертёж: маскировка",
        category: "Чертежи",
        shortcut: None,
        keywords: "маскировка скрыть wipeout",
    },
    Spec {
        cmd: Cmd::DrawText,
        label: "Чертёж: текст",
        category: "Чертежи",
        shortcut: None,
        keywords: "текст надпись примечание",
    },
    Spec {
        cmd: Cmd::DrawNode,
        label: "Чертёж: узел",
        category: "Чертежи",
        shortcut: None,
        keywords: "узел выносной элемент фрагмент",
    },
    Spec {
        cmd: Cmd::DrawView,
        label: "Чертёж: новый вид",
        category: "Чертежи",
        shortcut: None,
        keywords: "вид создать спереди сверху снизу слева справа сзади проекция",
    },
    Spec {
        cmd: Cmd::DrawSection,
        label: "Чертёж: разрез",
        category: "Чертежи",
        shortcut: None,
        keywords: "разрез сечение секущая плоскость вид",
    },
    Spec {
        cmd: Cmd::DocumentInfo,
        label: "Сведения о документе",
        category: "Чертежи",
        shortcut: None,
        keywords: "основная надпись штамп гост обозначение организация разраб подпись",
    },
    Spec {
        cmd: Cmd::ReleaseSet,
        label: "Выпустить комплект",
        category: "Ведомости",
        shortcut: s(SHIFT_CMD, Key::R),
        keywords: "комплект pdf выпуск",
    },
    Spec {
        cmd: Cmd::CancelJob,
        label: "Отменить длительную операцию",
        category: "Справка",
        shortcut: None,
        keywords: "стоп прервать",
    },
];

pub fn spec(cmd: Cmd) -> &'static Spec {
    ALL.iter().find(|s| s.cmd == cmd).unwrap_or(&ALL[0])
}

/// Shortcut text using the operating system's key names.
pub fn shortcut_text(cmd: Cmd) -> String {
    let Some(sc) = spec(cmd).shortcut else {
        return String::new();
    };
    if !cfg!(target_os = "macos") {
        let mut text = String::new();
        if sc.modifiers.command || sc.modifiers.ctrl {
            text.push_str("Ctrl+");
        }
        if sc.modifiers.alt {
            text.push_str("Alt+");
        }
        if sc.modifiers.shift {
            text.push_str("Shift+");
        }
        text.push_str(match sc.logical_key {
            Key::Enter => "Enter",
            Key::Escape => "Esc",
            Key::Space => "Пробел",
            key => key.name(),
        });
        return text;
    }
    let mut text = String::new();
    if sc.modifiers.alt {
        // The bundled fonts have no ⌥ glyph; Option is labelled «Alt».
        text.push_str("Alt+");
    }
    if sc.modifiers.ctrl && !sc.modifiers.command {
        text.push_str("Ctrl+");
    }
    if sc.modifiers.shift {
        text.push('⇧');
    }
    if sc.modifiers.command {
        text.push('⌘');
    }
    let key = match sc.logical_key {
        Key::Enter => "↩".to_string(),
        Key::Escape => "Esc".to_string(),
        Key::Num1 => "1".into(),
        Key::Num2 => "2".into(),
        Key::Num3 => "3".into(),
        Key::Num4 => "4".into(),
        Key::Space => "Пробел".into(),
        other => other.name().to_string(),
    };
    super::platform::text(&(text + &key)).into_owned()
}

/// Quiet status line after a ribbon click: «Быстрее: Alt+B».
pub fn faster_hint(cmd: Cmd) -> Option<String> {
    let shortcut = shortcut_text(cmd);
    (!shortcut.is_empty()).then(|| format!("Быстрее: {shortcut}"))
}

/// Button caption with the shortcut, e.g. «Сохранить проект · ⌘S».
pub fn caption(cmd: Cmd) -> String {
    let shortcut = shortcut_text(cmd);
    if shortcut.is_empty() {
        spec(cmd).label.into()
    } else {
        format!("{} · {shortcut}", spec(cmd).label)
    }
}

/// Case-insensitive search over label, category and keywords; every word
/// of the query must match.
pub fn search(query: &str) -> Vec<Cmd> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    ALL.iter()
        .filter(|s| {
            let hay = format!(
                "{} {} {} {}",
                s.label,
                s.category,
                s.keywords,
                shortcut_text(s.cmd)
            )
            .to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .map(|s| s.cmd)
        .collect()
}

/// Shortcuts pressed this frame. Single keys without modifiers are ignored
/// while a text field has keyboard focus, so typing never triggers commands.
pub fn pressed(ctx: &eframe::egui::Context) -> Vec<Cmd> {
    let typing = ctx.egui_wants_keyboard_input();
    let popup_open = eframe::egui::Popup::is_any_open(ctx);
    let mut result = Vec::new();
    // Native integrations translate Ctrl+C/V (also Ctrl+Insert and
    // Shift+Insert on Windows) into clipboard events instead of key events.
    // Text edits keep those events; model paste only accepts our marker.
    if !typing {
        ctx.input_mut(|input| {
            input.events.retain(|event| match event {
                eframe::egui::Event::Copy => {
                    result.push(Cmd::CopyToClipboard);
                    false
                }
                eframe::egui::Event::Paste(text) if text == MODEL_CLIPBOARD_MARKER => {
                    result.push(Cmd::Paste);
                    false
                }
                _ => true,
            })
        });
    }
    // Consume this alternate redo before Ctrl+Z can claim the same event.
    if !cfg!(target_os = "macos")
        && !typing
        && ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(SHIFT_CMD, Key::Z)))
    {
        result.push(Cmd::Redo);
    }
    // Longer modifier sets first, so ⇧⌘Z is not also read as ⌘Z.
    let mut specs: Vec<&Spec> = ALL.iter().filter(|s| s.shortcut.is_some()).collect();
    specs.sort_by_key(|s| {
        let m = s.shortcut.map(|k| k.modifiers).unwrap_or_default();
        std::cmp::Reverse(m.shift as u8 + m.command as u8 + m.alt as u8 + m.ctrl as u8)
    });
    for spec in specs {
        let Some(sc) = spec.shortcut else { continue };
        // A text edit owns its clipboard, select-all and undo shortcuts.
        if typing
            && matches!(
                spec.cmd,
                Cmd::CopyToClipboard
                    | Cmd::Paste
                    | Cmd::SelectAll
                    | Cmd::Undo
                    | Cmd::Redo
                    | Cmd::DeleteSelected
                    | Cmd::UndoPick
            )
        {
            continue;
        }
        // The popup owns Escape first. Consuming it here would also cancel
        // the underlying selection/tool before the list can close itself.
        if popup_open && sc.logical_key == Key::Escape {
            continue;
        }
        let plain = sc.modifiers.is_none()
            && !matches!(
                sc.logical_key,
                Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F6 | Key::F11 | Key::Escape
            );
        if typing && plain {
            continue;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&sc)) {
            result.push(spec.cmd);
        }
    }
    result
}
