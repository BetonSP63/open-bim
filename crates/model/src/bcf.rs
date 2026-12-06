//! Project-owned BCF topics. World positions and orthographic heights are in metres.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Topic {
    pub guid: String,
    pub title: String,
    pub status: Option<String>,
    pub topic_type: Option<String>,
    pub priority: Option<String>,
    pub assigned_to: Option<String>,
    pub labels: Vec<String>,
    pub due_date: Option<String>,
    pub description: Option<String>,
    pub creation_author: String,
    pub creation_date: String,
    pub modified_author: Option<String>,
    pub modified_date: Option<String>,
    pub comments: Vec<TopicComment>,
    pub viewpoints: Vec<Viewpoint>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TopicComment {
    pub guid: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub viewpoint: Option<String>,
    pub modified_author: Option<String>,
    pub modified_date: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Viewpoint {
    pub guid: String,
    pub camera: Option<ViewCamera>,
    pub selected: Vec<String>,
    pub visibility: Option<ComponentVisibility>,
    pub clipping_planes: Vec<ViewPlane>,
    pub snapshot_png: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewCamera {
    pub eye_m: [f64; 3],
    pub direction: [f64; 3],
    pub up: [f64; 3],
    pub projection: ViewProjection,
    pub aspect_ratio: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewProjection {
    Orthogonal { height_m: f64 },
    Perspective { fov_degrees: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewPlane {
    pub location_m: [f64; 3],
    pub direction: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentVisibility {
    pub default_visible: bool,
    pub exceptions: Vec<String>,
}

impl ComponentVisibility {
    pub fn is_visible(&self, guid: &str) -> bool {
        self.default_visible ^ self.exceptions.iter().any(|id| id == guid)
    }
}
