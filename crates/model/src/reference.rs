//! Link metadata only. Tessellations of external models are not project data.
use crate::{ModelError, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceModel {
    pub id: ObjectId,
    pub name: String,
    pub path: PathBuf,
    pub sha256: String,
    /// UTC seconds from the Unix epoch, at the last accepted load.
    pub loaded_at: u64,
    pub placement: ReferencePlacement,
    pub visible: bool,
    /// 0 is opaque; 1 is fully transparent.
    pub transparency: f32,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden_classes: BTreeSet<String>,
    /// GlobalIds mentioned by stored topics and removed by an accepted update.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub removed_issue_objects: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferencePlacement {
    pub offset_mm: [f64; 3],
    pub rotation_deg: f64,
    /// Align model origins instead of retaining the georeferenced translation.
    pub align_origin: bool,
}

impl ReferencePlacement {
    pub fn apply(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let [dx, dy, dz] = self.offset_mm;
        [c * x - s * y + dx, s * x + c * y + dy, z + dz]
    }
}

/// Project coordinates to the named CRS. Project points and the map origin
/// are both in millimetres; scale is unitless after unit conversion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceCrs {
    pub name: String,
    pub origin_mm: [f64; 3],
    pub x_axis: [f64; 2],
    pub scale: f64,
}

impl ReferenceCrs {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.name.trim().is_empty()
            || !self.origin_mm.iter().all(|v| v.is_finite())
            || !self.x_axis.iter().all(|v| v.is_finite())
            || (self.x_axis[0].hypot(self.x_axis[1]) - 1.).abs() > 1e-9
            || !(self.scale.is_finite() && self.scale > 0.)
        {
            return Err(ModelError::InvalidValue(
                "Система общих координат IFC".into(),
            ));
        }
        Ok(())
    }

    pub fn to_map(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let [c, s] = self.x_axis;
        let [e, n, h] = self.origin_mm;
        [
            e + self.scale * (c * x - s * y),
            n + self.scale * (s * x + c * y),
            h + self.scale * z,
        ]
    }

    pub fn from_map(&self, [e, n, h]: [f64; 3]) -> [f64; 3] {
        let [c, s] = self.x_axis;
        let [x, y, z] = self.origin_mm;
        let (e, n) = (e - x, n - y);
        [
            (c * e + s * n) / self.scale,
            (-s * e + c * n) / self.scale,
            (h - z) / self.scale,
        ]
    }
}

/// Link ID scopes GlobalId to its source model, not to an ephemeral mesh index.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ReferenceObjectId {
    pub reference: ObjectId,
    pub global_id: String,
}

impl ReferenceModel {
    pub fn resolve(&self, project: &Path) -> PathBuf {
        project
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(&self.path)
    }

    pub fn validate(&self) -> Result<(), ModelError> {
        if self.name.trim().is_empty()
            || self.path.as_os_str().is_empty()
            || self.path.to_str().is_none()
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|v| v.is_ascii_hexdigit())
            || self.placement.offset_mm.iter().any(|v| !v.is_finite())
            || !self.placement.rotation_deg.is_finite()
            || !(0. ..=1.).contains(&self.transparency)
        {
            return Err(ModelError::InvalidValue("Параметры опорной модели".into()));
        }
        Ok(())
    }
}
