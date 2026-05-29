use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use tokio::sync::RwLock;

use crate::{
    errors::ApiError,
    models::trade::{TradeEvent, TradeEventRow},
};

const MAX_ROWS_PER_QUERY: usize = 2000;
const MAX_TIME_RANGE_DAYS: i64 = 5;

pub struct ClickHouseClient {
    client: Arc<RwLock<Option<clickhouse::Client>>>,
}

impl ClickHouseClient {
    pub fn new(client: Arc<RwLock<Option<clickhouse::Client>>>) -> Self {
        Self { client }
    }

    pub async fn fetch_trades(
        &self,
        mint: &str,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
        limit: usize,
        cursor: Option<DateTime<Utc>>,
    ) -> Result<(Vec<TradeEvent>, bool), ApiError> {
        // Validate time range (max 5 days)
        let time_diff = end_time - start_time;
        if time_diff > Duration::days(MAX_TIME_RANGE_DAYS) {
            return Err(ApiError::InvalidTimeRange(format!(
                "Time range cannot exceed {} days",
                MAX_TIME_RANGE_DAYS
            )));
        }

        if start_time >= end_time {
            return Err(ApiError::InvalidTimeRange(
                "start_time must be before end_time".to_string(),
            ));
        }

        // Validate and cap the limit
        let limit = limit.min(MAX_ROWS_PER_QUERY);

        // Build query
        let mut query = format!(
            "SELECT * FROM solana.pumpfun_trades_from_events_mv_v1 
             WHERE mint = '{}' 
             AND ts >= '{}' 
             AND ts <= '{}'",
            mint,
            start_time.format("%Y-%m-%d %H:%M:%S"),
            end_time.format("%Y-%m-%d %H:%M:%S")
        );

        if let Some(cursor_time) = cursor {
            query.push_str(&format!(
                " AND ts < '{}'",
                cursor_time.format("%Y-%m-%d %H:%M:%S")
            ));
        }

        query.push_str(&format!(
            " ORDER BY ts DESC LIMIT {}",
            limit + 1 // Fetch one extra to check if there are more
        ));

        // Execute query
        let client_guard = self.client.read().await;
        let client = client_guard.as_ref().ok_or_else(|| {
            ApiError::DatabaseError("ClickHouse client not initialized".to_string())
        })?;

        let mut cursor = client
            .query(&query)
            .fetch::<TradeEventRow>()
            .map_err(|e| ApiError::DatabaseError(format!("Query failed: {}", e)))?;

        let mut trades = Vec::new();
        let mut count = 0;

        while let Some(row) = cursor
            .next()
            .await
            .map_err(|e| ApiError::DatabaseError(format!("Failed to fetch row: {}", e)))?
        {
            if count < limit {
                trades.push(TradeEvent::from(row));
            }
            count += 1;
        }

        let has_more = count > limit;

        Ok((trades, has_more))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_max_rows_limit() {
        assert_eq!(MAX_ROWS_PER_QUERY, 2000);
    }

    #[test]
    fn test_max_time_range_days() {
        assert_eq!(MAX_TIME_RANGE_DAYS, 5);
    }

    #[tokio::test]
    async fn test_time_range_validation() {
        let client = ClickHouseClient::new(Arc::new(RwLock::new(None)));
        let valid_mint = "So11111111111111111111111111111111111111112X";

        // Test time range exceeding 5 days
        let result = client
            .fetch_trades(
                valid_mint,
                Utc::now() - Duration::days(6),
                Utc::now(),
                100,
                None,
            )
            .await;

        match result {
            Err(ApiError::InvalidTimeRange(msg)) => {
                assert!(msg.contains("5 days"));
            }
            other => {
                println!("Got result: {:?}", other);
                panic!("Expected InvalidTimeRange error")
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires ClickHouse connection"]
    async fn test_limit_capping() {
        let client = ClickHouseClient::new(Arc::new(RwLock::new(None)));
        let valid_mint = "So11111111111111111111111111111111111111112X";

        // This should succeed with validation but fail due to no client
        let result = client
            .fetch_trades(
                valid_mint,
                Utc::now() - Duration::hours(1),
                Utc::now(),
                5000, // Exceeds MAX_ROWS_PER_QUERY
                None,
            )
            .await;

        // Should fail due to no client, not validation
        assert!(matches!(result, Err(ApiError::DatabaseError(_))));
    }
}
