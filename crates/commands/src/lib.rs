//! Transactional model editing with delta history and dependency-aware events.
mod patch;

use open_bim_model::{
    Element, Frame, GridAxis, ModelError, ObjectId, Point3, Project, PropertyValue,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeletePolicy {
    RejectDependencies,
    Cascade,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    CreateAssembly {
        assembly: open_bim_model::Assembly,
    },
    ReplaceAssembly {
        assembly: open_bim_model::Assembly,
    },
    /// Remove an assembly object only; its parts stay in the model.
    RemoveAssembly {
        id: ObjectId,
    },
    CreateDrawing {
        drawing: open_bim_model::Drawing,
    },
    ReplaceDrawing {
        drawing: open_bim_model::Drawing,
    },
    CreateConnection {
        connection: open_bim_model::ConnectionInstance,
    },
    ReplaceConnection {
        connection: open_bim_model::ConnectionInstance,
    },
    CreateDetail {
        detail: open_bim_model::Detail,
    },
    ReplaceDetail {
        detail: open_bim_model::Detail,
    },
    Create {
        element: Element,
    },
    /// Create a swept part together with its domain parameters.
    CreateSwept {
        element: Element,
        swept: open_bim_model::SweptPart,
    },
    ReplaceSwept {
        element: Element,
        swept: open_bim_model::SweptPart,
    },
    CreateAxis {
        axis: GridAxis,
    },
    ReplaceLevel {
        level: open_bim_model::Level,
    },
    ReplaceAxis {
        axis: GridAxis,
    },
    CreateLevel {
        level: open_bim_model::Level,
    },
    /// A profile copied from the catalogue into the project (the model
    /// keeps only the profiles it uses).
    CreateProfile {
        profile: open_bim_model::Profile,
    },
    /// A steel grade copied from the catalogue into the project.
    CreateMaterial {
        material: open_bim_model::Material,
    },
    Delete {
        id: ObjectId,
        policy: DeletePolicy,
    },
    Transform {
        ids: Vec<ObjectId>,
        rotation: Frame,
        pivot: Point3,
    },
    ChangeProperty {
        id: ObjectId,
        key: String,
        value: Option<PropertyValue>,
    },
    ReplaceElement {
        element: Element,
    },
    CreateConstruction {
        construction: open_bim_model::Construction,
    },
    CreateDimension {
        dimension: open_bim_model::ModelDimension,
    },
    /// A placed plugin: inputs, attributes and the objects it made.
    CreatePlugin {
        instance: open_bim_model::PluginInstance,
    },
    ReplacePlugin {
        instance: open_bim_model::PluginInstance,
    },
    /// Main inscription attributes of the project (ГОСТ Р 21.101, прил. Е).
    SetDocumentInfo {
        info: Box<open_bim_model::DocumentInfo>,
    },
    SetBcfTopics {
        topics: Vec<open_bim_model::bcf::Topic>,
    },
    SetReferenceModels {
        links: Vec<open_bim_model::ReferenceModel>,
    },
    SetReferenceCrs {
        crs: Box<Option<open_bim_model::ReferenceCrs>>,
    },
    SetModelViews {
        views: Vec<open_bim_model::ModelViewDefinition>,
    },
    RenameProject {
        name: String,
    },
    /// Grid colour, label size and magnetic grid planes.
    SetGridSettings {
        settings: open_bim_model::GridSettings,
    },
    /// Phases, lots and sequences («Управление»).
    SetManagement {
        management: open_bim_model::Management,
    },
    SetAnalysis {
        analysis: open_bim_model::Analysis,
    },
    SetParametric {
        parametric: open_bim_model::Parametric,
    },
    SetConcrete {
        concrete: open_bim_model::Concrete,
    },
    SetShapes {
        shapes: open_bim_model::Shapes,
    },
    /// User parametric and welded section definitions.
    SetSections {
        sections: open_bim_model::Sections,
    },
    /// Add a family to the project or replace it; its objects are built
    /// again.
    SetFamily {
        family: Box<open_bim_model::Family>,
    },
    /// Remove a family no object uses.
    RemoveFamily {
        name: String,
    },
    /// Place a family; the generator builds its parts.
    CreateFamilyInstance {
        instance: open_bim_model::FamilyInstance,
    },
    ReplaceFamilyInstance {
        instance: open_bim_model::FamilyInstance,
    },
    /// Fix the marks of a numbering run (replaces the stored marks).
    SetNumbering {
        marks: BTreeMap<ObjectId, String>,
    },
    /// Next change of a set with the drawings it reissues (ГОСТ Р 21.101,
    /// section 7): the change and the updated drawings in one step.
    RecordChange {
        change: Box<open_bim_model::Change>,
        drawings: Vec<open_bim_model::Drawing>,
    },
    /// Bind one column end to a level, or clear it (`None`). The end moves
    /// to elevation + offset in the same transaction (`settle_level_ends`).
    SetLevelEnd {
        part: ObjectId,
        end: open_bim_model::MemberEnd,
        binding: Option<open_bim_model::LevelBinding>,
    },
    /// Store a member type and rewrite every instance, leaving overridden
    /// fields alone. One undo step.
    DefineMemberType {
        member_type: open_bim_model::MemberType,
    },
    /// Point a part at a type (`None` clears it). `apply` writes the type's
    /// fields except `overrides`.
    SetMemberUse {
        part: ObjectId,
        type_id: Option<ObjectId>,
        overrides: BTreeSet<open_bim_model::TypeField>,
        apply: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    Model(ModelError),
    Dependencies(ObjectId),
    NoHistory,
    InvalidTransaction(String),
}

impl From<ModelError> for CommandError {
    fn from(value: ModelError) -> Self {
        Self::Model(value)
    }
}
impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Model(error) => error.fmt(f),
            Self::Dependencies(id) => write!(
                f,
                "Объект {id} имеет зависимости; выберите каскадное удаление"
            ),
            Self::NoHistory => f.write_str("Нет операций для отмены или повтора"),
            Self::InvalidTransaction(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for CommandError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeEvent {
    pub revision: u64,
    pub serial: u64,
    pub touched: BTreeSet<ObjectId>,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Document {
    project: Project,
    undo: Vec<patch::Patch>,
    redo: Vec<patch::Patch>,
    serial: u64,
    history_limit: usize,
    transactions: u64,
}

impl Document {
    pub fn new(mut project: Project) -> Result<Self, CommandError> {
        open_bim_model::level_ends::adopt_legacy(&mut project);
        project.validate()?;
        Ok(Self {
            project,
            undo: Vec::new(),
            redo: Vec::new(),
            serial: 0,
            history_limit: 256,
            transactions: 0,
        })
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn history_depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    /// Labels of the undo steps (oldest first) and of the redo steps (the
    /// next redo last), for the undo history list.
    pub fn history_labels(&self) -> (Vec<&str>, Vec<&str>) {
        (
            self.undo.iter().map(|p| p.label.as_str()).collect(),
            self.redo.iter().map(|p| p.label.as_str()).collect(),
        )
    }
    /// New transactions made so far (undo and redo do not count); a host
    /// compares it to notice edits it must follow up.
    pub fn transactions(&self) -> u64 {
        self.transactions
    }
    /// Objects changed by the last undo step.
    pub fn last_touched(&self) -> Option<&BTreeSet<ObjectId>> {
        self.undo.last().map(|p| &p.touched)
    }

    pub fn transact(
        &mut self,
        label: impl Into<String>,
        commands: &[Command],
    ) -> Result<ChangeEvent, CommandError> {
        let label = label.into();
        if commands.is_empty() || commands.len() > 100000 || label.len() > 16384 {
            return Err(CommandError::InvalidTransaction(
                "Недопустимая транзакция".into(),
            ));
        }
        let staged = self.staged(commands)?;
        let serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| CommandError::InvalidTransaction("Исчерпан диапазон событий".into()))?;
        let patch = patch::Patch::between(&self.project, &staged, label);
        let event = ChangeEvent {
            revision: staged.revision,
            serial,
            touched: patch.touched.clone(),
            label: patch.label.clone(),
        };
        self.project = staged;
        self.serial = serial;
        self.transactions += 1;
        self.undo.push(patch);
        self.redo.clear();
        if self.undo.len() > self.history_limit {
            self.undo.remove(0);
        }
        Ok(event)
    }

    /// Add commands to the last undo step: one undo then reverts both the
    /// step and these follow-up changes (dependent plugins run this way).
    pub fn amend(&mut self, commands: &[Command]) -> Result<ChangeEvent, CommandError> {
        if commands.is_empty() || commands.len() > 100000 {
            return Err(CommandError::InvalidTransaction(
                "Недопустимая транзакция".into(),
            ));
        }
        let last = self.undo.last().ok_or(CommandError::NoHistory)?;
        let mut before = self.project.clone();
        last.apply(&mut before, false);
        let label = last.label.clone();
        let staged = self.staged(commands)?;
        let serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| CommandError::InvalidTransaction("Исчерпан диапазон событий".into()))?;
        let patch = patch::Patch::between(&before, &staged, label);
        let event = ChangeEvent {
            revision: staged.revision,
            serial,
            touched: patch.touched.clone(),
            label: patch.label.clone(),
        };
        self.project = staged;
        self.serial = serial;
        self.undo.pop();
        self.undo.push(patch);
        self.redo.clear();
        Ok(event)
    }

    /// The project after the commands, connections rebuilt and checked.
    fn staged(&self, commands: &[Command]) -> Result<Project, CommandError> {
        let mut staged = self.project.clone();
        for command in commands {
            apply_command(&mut staged, command)?;
        }
        open_bim_model::level_ends::settle(&self.project, &mut staged)?;
        open_bim_connections::reject_generated_geometry_edits(&staged, &self.project)?;
        open_bim_connections::rebuild_base_plates(&mut staged, &self.project)?;
        open_bim_connections::rebuild_end_plates(&mut staged, &self.project)?;
        open_bim_connections::rebuild_clip_angles(&mut staged, &self.project)?;
        open_bim_connections::rebuild_fin_plates(&mut staged, &self.project)?;
        open_bim_connections::rebuild_stiffeners(&mut staged, &self.project)?;
        open_bim_connections::rebuild_beam_splices(&mut staged, &self.project)?;
        open_bim_connections::rebuild_haunches(&mut staged, &self.project)?;
        open_bim_connections::rebuild_seats(&mut staged, &self.project)?;
        open_bim_connections::rebuild_custom(&mut staged, &self.project)?;
        open_bim_connections::rebuild_gussets(&mut staged, &self.project)?;
        open_bim_model::rebuild_families(&mut staged, &self.project)?;
        open_bim_model::rebuild_rebars(&mut staged, &self.project)?;
        open_bim_connections::apply_component_classes(&mut staged);
        guard_locked_and_phase(&self.project, &mut staged)?;
        staged.validate()?;
        staged.revision = staged
            .revision
            .checked_add(1)
            .ok_or_else(|| CommandError::InvalidTransaction("Исчерпан диапазон ревизий".into()))?;
        Ok(staged)
    }

    pub fn undo(&mut self) -> Result<ChangeEvent, CommandError> {
        self.move_history(false)
    }
    pub fn redo(&mut self) -> Result<ChangeEvent, CommandError> {
        self.move_history(true)
    }

    fn move_history(&mut self, forward: bool) -> Result<ChangeEvent, CommandError> {
        let serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| CommandError::InvalidTransaction("Исчерпан диапазон событий".into()))?;
        let source = if forward {
            &mut self.redo
        } else {
            &mut self.undo
        };
        let patch = source.last().ok_or(CommandError::NoHistory)?;
        let mut staged = self.project.clone();
        patch.apply(&mut staged, forward);
        staged.validate()?;
        let event = ChangeEvent {
            revision: staged.revision,
            serial,
            touched: patch.touched.clone(),
            label: patch.label.clone(),
        };
        let patch = source.pop().ok_or(CommandError::NoHistory)?;
        self.project = staged;
        self.serial = serial;
        if forward {
            self.undo.push(patch);
        } else {
            self.redo.push(patch);
        }
        Ok(event)
    }
}

/// Locked parts refuse changes and deletion (unlocking in the same step is
/// allowed); new parts get the current phase once phases are in use.
fn guard_locked_and_phase(before: &Project, staged: &mut Project) -> Result<(), CommandError> {
    use open_bim_model::management::{LOCK_PROPERTY, PHASE_PROPERTY};
    let locked = |e: &open_bim_model::Element| {
        e.properties.get(LOCK_PROPERTY) == Some(&PropertyValue::Boolean(true))
    };
    for (id, old) in before.elements.iter().filter(|(_, e)| locked(e)) {
        match staged.elements.get(id) {
            None => {
                return Err(CommandError::InvalidTransaction(format!(
                    "Деталь «{}» заблокирована: удаление запрещено",
                    old.name
                )));
            }
            Some(new)
                if locked(new)
                    && (new != old || before.swept_parts.get(id) != staged.swept_parts.get(id)) =>
            {
                return Err(CommandError::InvalidTransaction(format!(
                    "Деталь «{}» заблокирована: снимите блокировку, чтобы изменить её",
                    old.name
                )));
            }
            _ => {}
        }
    }
    let phase = staged.management.current_phase;
    if phase != 1 {
        for (id, e) in staged.elements.iter_mut() {
            if !before.elements.contains_key(id) && !e.properties.contains_key(PHASE_PROPERTY) {
                e.properties
                    .insert(PHASE_PROPERTY.into(), PropertyValue::Number(phase as f64));
            }
        }
    }
    Ok(())
}

pub fn project_hash(project: &Project) -> Result<String, ModelError> {
    let canonical = project.to_json()?;
    Ok(Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Cache entries declare source IDs; model events invalidate entries by dependency.
#[derive(Clone, Debug)]
pub struct DependencyCache<T> {
    entries: BTreeMap<String, (BTreeSet<ObjectId>, T)>,
}

impl<T> Default for DependencyCache<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
}

impl<T> DependencyCache<T> {
    pub fn insert(&mut self, key: String, dependencies: BTreeSet<ObjectId>, value: T) {
        self.entries.insert(key, (dependencies, value));
    }
    pub fn get(&self, key: &str) -> Option<&T> {
        self.entries.get(key).map(|(_, value)| value)
    }
    pub fn invalidate(&mut self, event: &ChangeEvent) -> usize {
        let previous = self.entries.len();
        self.entries
            .retain(|_, (dependencies, _)| dependencies.is_disjoint(&event.touched));
        previous - self.entries.len()
    }
}

/// Apply commands to a scratch copy without rebuilding connections or
/// validating: lets a caller derive later commands of one transaction from
/// the state the earlier ones leave (copy special builds N copies this way).
pub fn apply_staged(project: &mut Project, commands: &[Command]) -> Result<(), CommandError> {
    for command in commands {
        apply_command(project, command)?;
    }
    Ok(())
}

fn apply_command(project: &mut Project, command: &Command) -> Result<(), CommandError> {
    match command {
        Command::CreateConnection { connection } => {
            if project.contains_id(connection.id) || connection.id.0 == 0 {
                return Err(ModelError::DuplicateId(connection.id).into());
            }
            if !connection.children.is_empty() {
                return Err(CommandError::InvalidTransaction(
                    "Новый узел не должен содержать внешние ID деталей".into(),
                ));
            }
            project.next_id =
                project
                    .next_id
                    .max(connection.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID узла".into())
                    })?);
            project
                .connections
                .insert(connection.id, connection.clone());
        }
        Command::ReplaceConnection { connection } => {
            let old = project
                .connections
                .get(&connection.id)
                .ok_or(ModelError::MissingReference(connection.id))?;
            if old.children != connection.children {
                return Err(CommandError::InvalidTransaction(
                    "ID деталей узла управляются генератором".into(),
                ));
            }
            if old.general.locked && connection.general.locked && old != connection {
                return Err(CommandError::InvalidTransaction(
                    "Узел заблокирован: снимите флажок «Заблокировано» на вкладке «Общие»".into(),
                ));
            }
            project
                .connections
                .insert(connection.id, connection.clone());
        }
        Command::CreateDetail { detail } => {
            if project.contains_id(detail.id) || detail.id.0 == 0 {
                return Err(ModelError::DuplicateId(detail.id).into());
            }
            project.next_id =
                project.next_id.max(
                    detail.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Invalid detail ID".into())
                    })?,
                );
            project.details.insert(detail.id, detail.clone());
        }
        Command::ReplaceDetail { detail } => {
            if !project.details.contains_key(&detail.id) {
                return Err(ModelError::MissingReference(detail.id).into());
            }
            project.details.insert(detail.id, detail.clone());
        }
        Command::CreateAssembly { assembly } => {
            if project.contains_id(assembly.id) || assembly.id.0 == 0 {
                return Err(ModelError::DuplicateId(assembly.id).into());
            }
            project.next_id =
                project
                    .next_id
                    .max(assembly.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID сборки".into())
                    })?);
            project.assemblies.insert(assembly.id, assembly.clone());
        }
        Command::ReplaceAssembly { assembly } => {
            if !project.assemblies.contains_key(&assembly.id) {
                return Err(ModelError::MissingReference(assembly.id).into());
            }
            project.assemblies.insert(assembly.id, assembly.clone());
        }
        Command::RemoveAssembly { id } => {
            if project.assemblies.remove(id).is_none() {
                return Err(ModelError::MissingReference(*id).into());
            }
            for a in project.assemblies.values_mut() {
                a.children.remove(id);
            }
        }
        Command::CreateConstruction { construction } => {
            let id = construction.id;
            if project.contains_id(id) || id.0 == 0 {
                return Err(ModelError::DuplicateId(id).into());
            }
            construction.validate()?;
            project.next_id = project.next_id.max(
                id.0.checked_add(1)
                    .ok_or_else(|| CommandError::InvalidTransaction("Недопустимый ID".into()))?,
            );
            project.construction.insert(id, construction.clone());
        }
        Command::CreateDimension { dimension } => {
            let id = dimension.id;
            if project.contains_id(id) || id.0 == 0 {
                return Err(ModelError::DuplicateId(id).into());
            }
            dimension.validate(project)?;
            project.next_id = project.next_id.max(
                id.0.checked_add(1)
                    .ok_or_else(|| CommandError::InvalidTransaction("Недопустимый ID".into()))?,
            );
            project.dimensions.insert(id, dimension.clone());
        }
        Command::CreatePlugin { instance } => {
            let id = instance.id;
            if project.contains_id(id) || id.0 == 0 {
                return Err(ModelError::DuplicateId(id).into());
            }
            project.next_id = project.next_id.max(
                id.0.checked_add(1)
                    .ok_or_else(|| CommandError::InvalidTransaction("Недопустимый ID".into()))?,
            );
            project.plugins.insert(id, instance.clone());
        }
        Command::ReplacePlugin { instance } => {
            if !project.plugins.contains_key(&instance.id) {
                return Err(ModelError::MissingReference(instance.id).into());
            }
            project.plugins.insert(instance.id, instance.clone());
        }
        Command::CreateDrawing { drawing } => {
            if project.contains_id(drawing.id) || drawing.id.0 == 0 {
                return Err(ModelError::DuplicateId(drawing.id).into());
            }
            project.next_id =
                project
                    .next_id
                    .max(drawing.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID чертежа".into())
                    })?);
            project.drawings.insert(drawing.id, drawing.clone());
        }
        Command::ReplaceDrawing { drawing } => {
            if !project.drawings.contains_key(&drawing.id) {
                return Err(ModelError::MissingReference(drawing.id).into());
            }
            project.drawings.insert(drawing.id, drawing.clone());
        }
        Command::Create { element } => {
            if project.contains_id(element.id) || element.id.0 == 0 {
                return Err(ModelError::DuplicateId(element.id).into());
            }
            project.next_id =
                project.next_id.max(
                    element.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project.elements.insert(element.id, element.clone());
        }
        Command::ReplaceSwept { element, swept } => {
            if !project.swept_parts.contains_key(&element.id)
                || !project.elements.contains_key(&element.id)
            {
                return Err(ModelError::MissingReference(element.id).into());
            }
            project.elements.insert(element.id, element.clone());
            project.swept_parts.insert(element.id, swept.clone());
            project.element_body(element.id)?;
        }
        Command::CreateSwept { element, swept } => {
            if project.contains_id(element.id) || element.id.0 == 0 {
                return Err(ModelError::DuplicateId(element.id).into());
            }
            project.next_id =
                project.next_id.max(
                    element.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project.elements.insert(element.id, element.clone());
            project.swept_parts.insert(element.id, swept.clone());
            project.element_body(element.id)?;
        }
        Command::CreateAxis { axis } => {
            if project.contains_id(axis.id) || axis.id.0 == 0 {
                return Err(ModelError::DuplicateId(axis.id).into());
            }
            project.next_id = project.next_id.max(
                axis.id
                    .0
                    .checked_add(1)
                    .ok_or_else(|| CommandError::InvalidTransaction("Недопустимый ID".into()))?,
            );
            project.axes.insert(axis.id, axis.clone());
        }
        Command::CreateLevel { level } => {
            if project.contains_id(level.id) || level.id.0 == 0 {
                return Err(ModelError::DuplicateId(level.id).into());
            }
            project.next_id =
                project.next_id.max(
                    level.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project.levels.insert(level.id, level.clone());
        }
        Command::CreateProfile { profile } => {
            if project.contains_id(profile.id) || profile.id.0 == 0 {
                return Err(ModelError::DuplicateId(profile.id).into());
            }
            project.next_id =
                project.next_id.max(
                    profile.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project.profiles.insert(profile.id, profile.clone());
        }
        Command::CreateMaterial { material } => {
            if project.contains_id(material.id) || material.id.0 == 0 {
                return Err(ModelError::DuplicateId(material.id).into());
            }
            project.next_id =
                project.next_id.max(
                    material.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project.materials.insert(material.id, material.clone());
        }
        Command::ReplaceLevel { level } => {
            if !project.levels.contains_key(&level.id) {
                return Err(ModelError::MissingReference(level.id).into());
            }
            if !level.elevation_mm.is_finite() || level.elevation_mm.abs() > 1e8 {
                return Err(ModelError::InvalidValue("Отметка уровня вне диапазона".into()).into());
            }
            project.levels.insert(level.id, level.clone());
        }
        Command::ReplaceAxis { axis } => {
            if !project.axes.contains_key(&axis.id) {
                return Err(ModelError::MissingReference(axis.id).into());
            }
            project.axes.insert(axis.id, axis.clone());
        }
        Command::ReplaceElement { element } => {
            let old = project
                .elements
                .get(&element.id)
                .ok_or(ModelError::MissingReference(element.id))?;
            if project.swept_parts.contains_key(&element.id) {
                let mut original_shape = old.shape.clone();
                *original_shape.frame_mut() = *element.shape.frame();
                if original_shape != element.shape {
                    return Err(CommandError::InvalidTransaction(
                        "Изменение базовой формы гнутой детали не поддерживается".into(),
                    ));
                }
            }
            project.elements.insert(element.id, element.clone());
        }
        Command::Delete { id, policy } => delete(project, *id, *policy)?,
        Command::Transform {
            ids,
            rotation,
            pivot,
        } => {
            rotation.validate()?;
            if !pivot.0.iter().all(|v| v.is_finite() && v.abs() <= 1e9)
                || ids.is_empty()
                || ids.iter().copied().collect::<BTreeSet<_>>().len() != ids.len()
            {
                return Err(CommandError::InvalidTransaction(
                    "Недопустимое преобразование".into(),
                ));
            }
            for id in ids {
                let element = project
                    .elements
                    .get_mut(id)
                    .ok_or(ModelError::MissingReference(*id))?;
                let frame = element.shape.frame_mut();
                let relative = Point3(std::array::from_fn(|i| frame.origin.0[i] - pivot.0[i]));
                let transformed = rotation.world(relative);
                frame.origin = Point3(std::array::from_fn(|i| transformed.0[i] + pivot.0[i]));
                for axis in &mut frame.axes {
                    *axis = std::array::from_fn(|i| {
                        (0..3).map(|j| rotation.axes[j][i] * axis[j]).sum::<f64>()
                    });
                }
            }
        }
        Command::ChangeProperty { id, key, value } => {
            let properties = if let Some(element) = project.elements.get_mut(id) {
                &mut element.properties
            } else if let Some(assembly) = project.assemblies.get_mut(id) {
                &mut assembly.properties
            } else {
                return Err(ModelError::MissingReference(*id).into());
            };
            match value {
                Some(value) => {
                    properties.insert(key.clone(), value.clone());
                }
                None => {
                    properties.remove(key);
                }
            }
        }
        Command::SetModelViews { views } => {
            if views.len() > 256 {
                return Err(ModelError::InvalidValue("Слишком много видов модели".into()).into());
            }
            for view in views {
                view.validate()?;
            }
            project.model_views = views.clone();
        }
        Command::RenameProject { name } => project.name = name.clone(),
        Command::SetGridSettings { settings } => {
            settings.validate()?;
            project.grid = settings.clone();
        }
        Command::SetManagement { management } => {
            management.validate()?;
            project.management = management.clone();
        }
        Command::SetAnalysis { analysis } => {
            analysis.validate()?;
            project.analysis = analysis.clone();
        }
        Command::SetParametric { parametric } => {
            parametric.validate()?;
            project.parametric = parametric.clone();
        }
        Command::SetConcrete { concrete } => {
            concrete.validate()?;
            project.concrete = concrete.clone();
        }
        Command::SetShapes { shapes } => {
            shapes.validate()?;
            project.shapes = shapes.clone();
        }
        Command::SetSections { sections } => {
            sections.validate()?;
            project.sections = sections.clone();
        }
        Command::SetFamily { family } => {
            family.validate()?;
            project
                .families
                .insert(family.name.clone(), family.as_ref().clone());
        }
        Command::RemoveFamily { name } => {
            if project.family_instances.values().any(|i| &i.family == name) {
                return Err(CommandError::InvalidTransaction(format!(
                    "Семейство «{name}» размещено в модели: сначала удалите его объекты"
                )));
            }
            if project.families.remove(name).is_none() {
                return Err(CommandError::InvalidTransaction(format!(
                    "В проекте нет семейства «{name}»"
                )));
            }
        }
        Command::CreateFamilyInstance { instance } => {
            if project.contains_id(instance.id) || instance.id.0 == 0 {
                return Err(ModelError::DuplicateId(instance.id).into());
            }
            if !instance.children.is_empty() {
                return Err(CommandError::InvalidTransaction(
                    "Новый объект семейства не должен содержать ID деталей".into(),
                ));
            }
            project.next_id =
                project
                    .next_id
                    .max(instance.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID объекта семейства".into())
                    })?);
            project
                .family_instances
                .insert(instance.id, instance.clone());
        }
        Command::ReplaceFamilyInstance { instance } => {
            let old = project
                .family_instances
                .get(&instance.id)
                .ok_or(ModelError::MissingReference(instance.id))?;
            if old.children != instance.children {
                return Err(CommandError::InvalidTransaction(
                    "ID деталей семейства управляются генератором".into(),
                ));
            }
            project
                .family_instances
                .insert(instance.id, instance.clone());
        }
        Command::SetBcfTopics { topics } => project.issues = topics.clone(),
        Command::SetReferenceModels { links } => {
            for link in links {
                let next = link
                    .id
                    .0
                    .checked_add(1)
                    .ok_or_else(|| ModelError::InvalidValue("Исчерпан диапазон ID".into()))?;
                project.next_id = project.next_id.max(next);
            }
            project.references = links.clone();
        }
        Command::SetReferenceCrs { crs } => project.reference_crs = crs.as_ref().clone(),
        Command::SetNumbering { marks } => project.numbering = marks.clone(),
        Command::SetDocumentInfo { info } => {
            info.validate()?;
            project.document = info.as_ref().clone();
        }
        Command::RecordChange { change, drawings } => {
            let next = project
                .changes
                .iter()
                .filter(|c| c.mark == change.mark)
                .count() as u32
                + 1;
            if change.number != next {
                return Err(ModelError::InvalidValue(format!(
                    "Изменение {}: ожидается номер {next}",
                    change.mark
                ))
                .into());
            }
            for d in drawings {
                if !project.drawings.contains_key(&d.id) {
                    return Err(ModelError::MissingReference(d.id).into());
                }
                d.validate()?;
                project.drawings.insert(d.id, d.clone());
            }
            change.validate(|id| project.drawings.get(&id).map(|d| d.sheet_mm()))?;
            project.changes.push(change.as_ref().clone());
        }
        Command::SetLevelEnd { part, end, binding } => {
            let element = project
                .elements
                .get(part)
                .ok_or(ModelError::MissingReference(*part))?;
            if !open_bim_model::level_ends::is_column(element) {
                return Err(CommandError::InvalidTransaction(
                    "К уровню привязывается конец колонны".into(),
                ));
            }
            if let Some(binding) = binding {
                if !project.levels.contains_key(&binding.level) {
                    return Err(ModelError::MissingReference(binding.level).into());
                }
                if !binding.offset_mm.is_finite() || binding.offset_mm.abs() > 1e8 {
                    return Err(ModelError::InvalidValue(
                        "Смещение от уровня вне диапазона".into(),
                    )
                    .into());
                }
            }
            project.level_ends.set(*part, *end, *binding);
        }
        Command::DefineMemberType { member_type } => {
            if member_type.id.0 == 0 {
                return Err(CommandError::InvalidTransaction(
                    "Недопустимый ID типоразмера".into(),
                ));
            }
            let new_id = !project.member_types.types.contains_key(&member_type.id);
            if new_id && project.contains_id(member_type.id) {
                return Err(ModelError::DuplicateId(member_type.id).into());
            }
            project.next_id =
                project.next_id.max(
                    member_type.id.0.checked_add(1).ok_or_else(|| {
                        CommandError::InvalidTransaction("Недопустимый ID".into())
                    })?,
                );
            project
                .member_types
                .types
                .insert(member_type.id, member_type.clone());
            // Instances are updated after the whole transaction settles, so
            // a type edited together with an override still sees the new type.
            // Apply now; a later SetMemberUse in the same step can override.
            open_bim_model::member_type::apply_to_instances(project, member_type.id)?;
        }
        Command::SetMemberUse {
            part,
            type_id,
            overrides,
            apply,
        } => {
            let element = project
                .elements
                .get(part)
                .ok_or(ModelError::MissingReference(*part))?
                .clone();
            match type_id {
                None => project.member_types.clear_part(*part),
                Some(type_id) => {
                    let ty = project
                        .member_types
                        .types
                        .get(type_id)
                        .ok_or(ModelError::MissingReference(*type_id))?
                        .clone();
                    let kind = match &element.shape {
                        open_bim_model::ElementShape::Member { member_kind, .. } => *member_kind,
                        open_bim_model::ElementShape::Plate { .. } => {
                            return Err(CommandError::InvalidTransaction(
                                "Типоразмер задаётся балке или колонне".into(),
                            ));
                        }
                    };
                    if kind != ty.kind {
                        return Err(CommandError::InvalidTransaction(format!(
                            "«{}»: типоразмер «{}» другого вида",
                            element.name, ty.name
                        )));
                    }
                    if *apply {
                        let updated = open_bim_model::member_type::apply_type(
                            project, &element, &ty, overrides,
                        )?;
                        project.elements.insert(*part, updated);
                    }
                    project.member_types.set_use(Some(open_bim_model::TypeUse {
                        part: *part,
                        type_id: *type_id,
                        overrides: overrides.clone(),
                    }));
                }
            }
        }
    }
    Ok(())
}

fn delete(project: &mut Project, id: ObjectId, policy: DeletePolicy) -> Result<(), CommandError> {
    if !project.contains_id(id) {
        return Err(ModelError::MissingReference(id).into());
    }
    let mut removed = BTreeSet::from([id]);
    loop {
        let previous = removed.len();
        for connection in project.connections.values() {
            if removed.contains(&connection.primary)
                || connection.secondary.is_some_and(|id| removed.contains(&id))
                || connection.children.values().any(|id| removed.contains(id))
            {
                removed.insert(connection.id);
            }
            if removed.contains(&connection.id) {
                removed.extend(connection.children.values());
            }
        }
        for element in project.elements.values() {
            let uses_profile = match &element.shape {
                open_bim_model::ElementShape::Member { profile, .. } => removed.contains(profile),
                _ => false,
            };
            if removed.contains(&element.material) || uses_profile {
                removed.insert(element.id);
            }
        }
        for assembly in project.assemblies.values() {
            if removed.contains(&assembly.main_part) {
                removed.insert(assembly.id);
            }
            if removed.contains(&assembly.id) {
                removed.extend(&assembly.members);
                removed.extend(&assembly.children);
            }
        }
        for detail in project.details.values() {
            if !detail.kind.references().is_disjoint(&removed) {
                removed.insert(detail.id);
            }
            if removed.contains(&detail.id)
                && let open_bim_model::DetailKind::BoltGroup { holes, .. } = &detail.kind
            {
                removed.extend(holes);
            }
        }
        // A dimension tied to a removed part goes with it.
        for d in project.dimensions.values() {
            let tied = [&d.a, &d.b].iter().any(|p| {
                matches!(p, open_bim_model::DimPoint::PartEnd { part, .. } if removed.contains(part))
            });
            if tied {
                removed.insert(d.id);
            }
        }
        // A plugin goes with any of its input parts or outputs, and takes
        // its outputs with it.
        for plugin in project.plugins.values() {
            if !plugin.input_parts().is_disjoint(&removed) || !plugin.outputs.is_disjoint(&removed)
            {
                removed.insert(plugin.id);
            }
            if removed.contains(&plugin.id) {
                removed.extend(&plugin.outputs);
            }
        }
        // A family object goes with any part it built, and takes them all.
        for instance in project.family_instances.values() {
            if instance.children.values().any(|id| removed.contains(id)) {
                removed.insert(instance.id);
            }
            if removed.contains(&instance.id) {
                removed.extend(instance.children.values());
            }
        }
        if previous == removed.len() {
            break;
        }
    }
    let held = project
        .level_ends
        .ends
        .iter()
        .any(|end| removed.contains(&end.level) && !removed.contains(&end.part));
    if held {
        return Err(CommandError::InvalidTransaction(
            "Уровень держат колонны. Снимите привязку низа или верха, затем удалите уровень".into(),
        ));
    }
    let linked = removed.len() > 1
        || project
            .assemblies
            .values()
            .any(|a| a.members.contains(&id) || a.children.contains(&id));
    if policy == DeletePolicy::RejectDependencies && linked {
        return Err(CommandError::Dependencies(id));
    }
    for id in &removed {
        project.elements.remove(id);
        project.swept_parts.remove(id);
        project.assemblies.remove(id);
        project.materials.remove(id);
        project.profiles.remove(id);
        project.axes.remove(id);
        project.levels.remove(id);
        project.details.remove(id);
        project.connections.remove(id);
        project.drawings.remove(id);
        project.construction.remove(id);
        project.dimensions.remove(id);
        project.plugins.remove(id);
        project.family_instances.remove(id);
        project.member_types.types.remove(id);
    }
    project
        .level_ends
        .ends
        .retain(|end| !removed.contains(&end.part) && !removed.contains(&end.level));
    project.member_types.uses.retain(|usage| {
        !removed.contains(&usage.part) && project.member_types.types.contains_key(&usage.type_id)
    });
    for assembly in project.assemblies.values_mut() {
        assembly.members.retain(|id| !removed.contains(id));
        assembly.children.retain(|id| !removed.contains(id));
    }
    Ok(())
}
