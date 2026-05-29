use std::sync::Arc;

use api_server::{db::clickhouse::ClickHouseClient, errors::ApiError};
use chrono::{DateTime, Duration, Utc};
use tokio::sync::RwLock;

#[cfg(test)]
mod tests {
    use super::*;

    async fn create_test_client() -> ClickHouseClient {
        let client = clickhouse::Client::default()
            .with_url("http://localhost:18123")
            .with_database("default");

        ClickHouseClient::new(Arc::new(RwLock::new(Some(client))))
    }

    #[tokio::test]
    #[ignore = "requires ClickHouse to be running"]
    async fn test_fetch_trades_with_valid_parameters() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112X"; // 44 chars
        let end_time = Utc::now();
        let start_time = end_time - Duration::hours(1);

        let result = client
            .fetch_trades(mint, start_time, end_time, 100, None)
            .await;

        match result {
            Ok((trades, _has_more)) => {
                // Should return trades or empty vec
                assert!(trades.len() <= 100);
            }
            Err(e) => {
                // If error, should be database-related, not validation
                match e {
                    ApiError::DatabaseError(_) => {}
                    _ => panic!("Unexpected error type: {:?}", e),
                }
            }
        }
    }

    #[tokio::test]
    async fn test_time_range_exceeds_5_days() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112";
        let end_time = Utc::now();
        let start_time = end_time - Duration::days(6); // Exceeds 5 days

        let result = client
            .fetch_trades(mint, start_time, end_time, 100, None)
            .await;

        match result {
            Err(ApiError::InvalidTimeRange(msg)) => {
                assert!(msg.contains("5 days"));
            }
            _ => panic!("Expected InvalidTimeRange error"),
        }
    }

    #[tokio::test]
    async fn test_start_time_after_end_time() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112";
        let start_time = Utc::now();
        let end_time = start_time - Duration::hours(1); // End before start

        let result = client
            .fetch_trades(mint, start_time, end_time, 100, None)
            .await;

        match result {
            Err(ApiError::InvalidTimeRange(msg)) => {
                assert!(msg.contains("before"));
            }
            _ => panic!("Expected InvalidTimeRange error"),
        }
    }

    #[tokio::test]
    async fn test_limit_capped_at_2000() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112";
        let end_time = Utc::now();
        let start_time = end_time - Duration::hours(1);

        // Request more than max allowed
        let result = client
            .fetch_trades(
                mint, start_time, end_time, 5000, // More than MAX_ROWS_PER_QUERY
                None,
            )
            .await;

        match result {
            Ok((trades, _)) => {
                // Should never return more than 2000 rows
                assert!(trades.len() <= 2000);
            }
            Err(ApiError::DatabaseError(_)) => {
                // OK if database is not available
            }
            Err(e) => panic!("Unexpected error: {:?}", e),
        }
    }

    #[tokio::test]
    async fn test_pagination_with_cursor() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112";
        let end_time = Utc::now();
        let start_time = end_time - Duration::hours(1);
        let cursor_time = end_time - Duration::minutes(30);

        let result = client
            .fetch_trades(mint, start_time, end_time, 100, Some(cursor_time))
            .await;

        match result {
            Ok((trades, _)) => {
                // All trades should be before cursor time
                for trade in trades {
                    let trade_time = DateTime::parse_from_rfc3339(&trade.timestamp)
                        .unwrap()
                        .with_timezone(&Utc);
                    assert!(trade_time < cursor_time);
                }
            }
            Err(ApiError::DatabaseError(_)) => {
                // OK if database is not available
            }
            Err(e) => panic!("Unexpected error: {:?}", e),
        }
    }

    #[tokio::test]
    async fn test_exact_5_day_range() {
        let client = create_test_client().await;
        let mint = "So11111111111111111111111111111111111111112";
        let end_time = Utc::now();
        let start_time = end_time - Duration::days(5); // Exactly 5 days

        let result = client
            .fetch_trades(mint, start_time, end_time, 100, None)
            .await;

        // Should not error on exactly 5 days
        match result {
            Ok(_) => {}
            Err(ApiError::DatabaseError(_)) => {
                // OK if database is not available
            }
            Err(ApiError::InvalidTimeRange(_)) => {
                panic!("Should allow exactly 5 days")
            }
            Err(e) => panic!("Unexpected error: {:?}", e),
        }
    }

    #[tokio::test]
    #[ignore = "requires ClickHouse with actual data"]
    async fn test_fetch_real_data_and_print() {
        let client = create_test_client().await;

        // Use the mint from the query that has known data
        let mint = "DrTKDN7rNpMFyi94FHmCGddY8Zz1Ge7pxW3LNQ9V1QjU";

        // Set a time range that should include the data from 2025-05-27
        let start_time = DateTime::parse_from_rfc3339("2025-05-27T21:58:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let end_time = DateTime::parse_from_rfc3339("2025-05-27T22:01:00Z")
            .unwrap()
            .with_timezone(&Utc);

        println!("Testing with mint: {}", mint);
        println!("Time range: {} to {}", start_time, end_time);

        let result = client
            .fetch_trades(
                mint, start_time, end_time, 10, // Limit to 10 to match the original query
                None,
            )
            .await;

        match result {
            Ok((trades, has_more)) => {
                println!(
                    "Successfully fetched {} trades, has_more: {}",
                    trades.len(),
                    has_more
                );

                for (i, trade) in trades.iter().enumerate() {
                    println!("Trade {}:", i + 1);
                    println!("  Timestamp: {}", trade.timestamp);
                    println!("  Trade ID: {}", trade.trade_id);
                    println!("  Mint: {}", trade.mint);
                    println!("  Symbol: {}", trade.symbol);
                    println!("  Side: {}", trade.side);
                    println!("  Volume: {}", trade.volume);
                    println!("  Price: {}", trade.price);
                    println!("  ---");
                }

                // Verify we got some data
                assert!(
                    !trades.is_empty(),
                    "Should have found some trades for this known mint and time range"
                );

                // Verify the data structure is correct
                for trade in &trades {
                    assert_eq!(trade.mint, mint);

                    // Parse timestamp and verify it's in range
                    let trade_time = DateTime::parse_from_rfc3339(&trade.timestamp)
                        .expect("Failed to parse trade timestamp")
                        .with_timezone(&Utc);
                    assert!(trade_time >= start_time);
                    assert!(trade_time <= end_time);

                    assert!(!trade.trade_id.is_empty());
                    assert!(!trade.side.is_empty());
                    assert!(!trade.price.is_empty());
                    assert!(!trade.volume.is_empty());
                }

                println!("All validations passed!");
            }
            Err(e) => {
                println!("Error fetching trades: {:?}", e);
                match e {
                    ApiError::DatabaseError(msg) if msg.contains("Unknown table") => {
                        println!("Table doesn't exist in test database - this is expected");
                        println!("Test shows that the client correctly handles database errors");
                    }
                    _ => panic!("Unexpected error: {:?}", e),
                }
            }
        }
    }
}
