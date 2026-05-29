use serde::Serialize;
use thiserror::Error;
use warp::{Rejection, Reply, http::StatusCode, reject::Reject};

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Invalid mint: {0}")]
    InvalidMint(String),
    #[error("Invalid interval: {0}")]
    InvalidInterval(String),
    #[error("Invalid time range: {0}")]
    InvalidTimeRange(String),
    #[error("Missing parameter: {0}")]
    MissingParameter(String),
    #[error("Database error: {0}")]
    DatabaseError(String),
    #[error("Internal error: {0}")]
    InternalError(String),
}

impl Reject for ApiError {}

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

#[derive(Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            ApiError::InvalidMint(_) => StatusCode::BAD_REQUEST,
            ApiError::InvalidInterval(_) => StatusCode::BAD_REQUEST,
            ApiError::InvalidTimeRange(_) => StatusCode::BAD_REQUEST,
            ApiError::MissingParameter(_) => StatusCode::BAD_REQUEST,
            ApiError::DatabaseError(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::InternalError(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_code(&self) -> &'static str {
        match self {
            ApiError::InvalidMint(_) => "INVALID_MINT",
            ApiError::InvalidInterval(_) => "INVALID_INTERVAL",
            ApiError::InvalidTimeRange(_) => "INVALID_TIME_RANGE",
            ApiError::MissingParameter(_) => "MISSING_PARAMETER",
            ApiError::DatabaseError(_) => "DATABASE_ERROR",
            ApiError::InternalError(_) => "INTERNAL_ERROR",
        }
    }
}

pub async fn handle_rejection(err: Rejection) -> Result<impl Reply, Rejection> {
    if let Some(api_error) = err.find::<ApiError>() {
        let status = api_error.status_code();
        let error_response = ErrorResponse {
            error: ErrorDetail {
                code: api_error.error_code().to_string(),
                message: api_error.to_string(),
                details: None,
            },
        };

        let json = warp::reply::json(&error_response);
        Ok(warp::reply::with_status(json, status))
    } else {
        Err(err)
    }
}
