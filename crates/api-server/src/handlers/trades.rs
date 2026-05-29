use std::sync::Arc;

use chrono::{DateTime, Utc};
use tokio::sync::RwLock;
use warp::{Rejection, Reply, reject};

use crate::{
    db::clickhouse::ClickHouseClient,
    errors::ApiError,
    models::{
        response::{ApiResponse, PaginationInfo},
        trade::TradeQueryParams,
    },
};

pub async fn get_trades(
    mint: String,
    params: TradeQueryParams,
    ch_client: Arc<RwLock<Option<clickhouse::Client>>>,
) -> Result<impl Reply, Rejection> {
    // Parse timestamps
    let start_time = DateTime::parse_from_rfc3339(&params.start_time)
        .map_err(|_| {
            reject::custom(ApiError::InvalidTimeRange(
                "Invalid start_time format. Use ISO 8601 format".to_string(),
            ))
        })?
        .with_timezone(&Utc);

    let end_time = DateTime::parse_from_rfc3339(&params.end_time)
        .map_err(|_| {
            reject::custom(ApiError::InvalidTimeRange(
                "Invalid end_time format. Use ISO 8601 format".to_string(),
            ))
        })?
        .with_timezone(&Utc);

    // Parse cursor if provided
    let cursor = if let Some(cursor_str) = params.cursor {
        Some(
            DateTime::parse_from_rfc3339(&cursor_str)
                .map_err(|_| {
                    reject::custom(ApiError::InvalidTimeRange(
                        "Invalid cursor format. Use ISO 8601 format".to_string(),
                    ))
                })?
                .with_timezone(&Utc),
        )
    } else {
        None
    };

    // Set limit with defaults and max
    let limit = params.limit.unwrap_or(1000).min(10000);

    // Create ClickHouse client wrapper
    let client = ClickHouseClient::new(ch_client);

    // Fetch trades
    let (trades, has_more) = client
        .fetch_trades(&mint, start_time, end_time, limit, cursor)
        .await
        .map_err(|e| reject::custom(e))?;

    // Build pagination info
    let pagination = if !trades.is_empty() || has_more {
        let next_cursor = if has_more && !trades.is_empty() {
            Some(trades.last().unwrap().timestamp.clone())
        } else {
            None
        };

        Some(PaginationInfo {
            next_cursor,
            has_more,
            total_count: None, // Could implement count query if needed
        })
    } else {
        None
    };

    // Build response
    let response = if let Some(pagination) = pagination {
        ApiResponse::with_pagination(trades, pagination)
    } else {
        ApiResponse::new(trades)
    };

    Ok(warp::reply::json(&response))
}
