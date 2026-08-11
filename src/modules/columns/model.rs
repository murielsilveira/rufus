use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::id::Id;

#[derive(Debug, Serialize, FromRow)]
pub struct Column {
    pub id: Id,
    pub board_id: Id,
    pub name: String,
    pub position: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateColumn {
    pub name: String,
    #[serde(default)]
    pub position: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateColumn {
    pub name: Option<String>,
    pub position: Option<i32>,
}

impl UpdateColumn {
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.position.is_none()
    }
}
