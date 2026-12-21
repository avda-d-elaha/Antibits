use serde::{Deserialize, Serialize};
use std::ops::Deref;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorDetail {
    pub code: String,
    pub message: String,
    pub technical_details: String,
    pub suggested_recovery: String,
    pub retryable: bool,
    pub diagnostic_id: String,
}

/// Boxed error payload so `Result<T, AppErrorPayload>` stays pointer-sized on the stack
/// while serializing transparently to the flat JSON IPC error contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppErrorPayload(Box<AppErrorDetail>);

impl Deref for AppErrorPayload {
    type Target = AppErrorDetail;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AppErrorPayload {
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        technical_details: impl Into<String>,
        suggested_recovery: impl Into<String>,
        retryable: bool,
    ) -> Self {
        Self(Box::new(AppErrorDetail {
            code: code.into(),
            message: message.into(),
            technical_details: technical_details.into(),
            suggested_recovery: suggested_recovery.into(),
            retryable,
            diagnostic_id: format!("AB-{}", Uuid::new_v4().to_string()[..8].to_uppercase()),
        }))
    }
}
