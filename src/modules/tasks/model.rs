use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::id::Id;

#[derive(Debug, Serialize, FromRow)]
pub struct Task {
    pub id: Id,
    pub column_id: Id,
    pub title: String,
    pub description: String,
    pub position: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTask {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub position: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTask {
    pub column_id: Option<Id>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub position: Option<i32>,
}

impl UpdateTask {
    pub fn is_empty(&self) -> bool {
        self.column_id.is_none()
            && self.title.is_none()
            && self.description.is_none()
            && self.position.is_none()
    }
}
