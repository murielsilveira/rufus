use axum::{
    extract::{FromRequestParts, Path},
    http::request::Parts,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::AppError;

/// A positive database primary/foreign key (`SERIAL` / `INTEGER` in Postgres).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct Id(i32);

impl Id {
    pub fn get(self) -> i32 {
        self.0
    }
}

impl Serialize for Id {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i32(self.0)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = i32::deserialize(deserializer)?;
        if value <= 0 {
            Err(serde::de::Error::custom("invalid id"))
        } else {
            Ok(Self(value))
        }
    }
}

impl From<Id> for i32 {
    fn from(id: Id) -> i32 {
        id.0
    }
}

impl TryFrom<i32> for Id {
    type Error = AppError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        if value <= 0 {
            Err(AppError::BadRequest)
        } else {
            Ok(Self(value))
        }
    }
}

impl<S> FromRequestParts<S> for Id
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Path(raw) = Path::<String>::from_request_parts(parts, state)
            .await
            .map_err(|_| AppError::BadRequest)?;

        let id: i32 = raw.parse().map_err(|_| AppError::BadRequest)?;
        Id::try_from(id)
    }
}
