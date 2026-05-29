# Label token_selections data with duckdb

To label `token_selections` dataset, follow the steps below:
1. Download parquet files for both datasets to local disk
    - `dataset/token_selections_2025-01-15.parquet`: This parquet file contains unlabeled data.
    - `dataset/token_trade_events/2025-01-15`: This directory has all parquet files for trade events for the same day.
    - `dataset/token_trade_events/2025-01-16`: This directory has all parquet files for trade events for the next day, which is needed to correctly label token selections generated in the last 30 minutes of the current day.
2. Launch duckdb by running `duckdb` and execute the following queries
   - Load parquet datasets
     ```sql
     CREATE TABLE token_selections AS
     SELECT * FROM read_parquet('dataset/token_selections_2025-01-15.parquet');

     CREATE TABLE token_trade_events AS
     SELECT * FROM read_parquet(['dataset/token_trade_events/2025-01-15/*.parquet', 'dataset/token_trade_events/2025-01-16/*.parquet']);
     ```
   - Update token_selections with computed features
     ```sql
     UPDATE token_selections
     SET 
         max_return_5m = GREATEST((mr.max_return_5m - 1) * 100, 0.0),
         max_return_15m = GREATEST((mr.max_return_15m - 1) * 100, 0.0),
         max_return_30m = GREATEST((mr.max_return_30m - 1) * 100, 0.0),
         time_to_20pct_seconds = FLOOR(tr.time_to_20pct_seconds),
         time_to_50pct_seconds = FLOOR(tr.time_to_50pct_seconds),
         time_to_100pct_seconds = FLOOR(tr.time_to_100pct_seconds),
         time_to_2x_seconds = FLOOR(tr.time_to_2x_seconds),
         time_to_5x_seconds = FLOOR(tr.time_to_5x_seconds),
         time_to_10x_seconds = FLOOR(tr.time_to_10x_seconds)
     FROM (
         -- Calculate max returns
         SELECT 
             mint,
             signal_generation_time,
             MAX(CASE WHEN created_at <= signal_generation_time + INTERVAL 5 MINUTE 
                 THEN trade_price / base_price 
                 ELSE NULL END) as max_return_5m,
             MAX(CASE WHEN created_at <= signal_generation_time + INTERVAL 15 MINUTE 
                 THEN trade_price / base_price 
                 ELSE NULL END) as max_return_15m,
             MAX(trade_price / base_price) as max_return_30m
         FROM (
             SELECT 
                 a.mint,
                 a.price as base_price,
                 a.signal_generation_time,
                 b.vSolInBondingCurve / b.vTokensInBondingCurve as trade_price,
                 b.created_at
             FROM token_selections a
             LEFT JOIN token_trade_events b
                 ON a.mint = b.mint
                 AND b.txType = 'buy'
                 AND b.created_at > a.signal_generation_time
                 AND b.created_at <= a.signal_generation_time + INTERVAL 30 MINUTE
         ) joined_data
         GROUP BY mint, signal_generation_time
     ) mr
     LEFT JOIN (
         -- Calculate time to threshold returns
         SELECT 
             mint,
             signal_generation_time,
             MIN(CASE WHEN trade_price / base_price >= 1.20 
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_20pct_seconds,
             MIN(CASE WHEN trade_price / base_price >= 1.50 
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_50pct_seconds,
             MIN(CASE WHEN trade_price / base_price >= 2.0
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_100pct_seconds,
             MIN(CASE WHEN trade_price / base_price >= 3.0
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_2x_seconds,
             MIN(CASE WHEN trade_price / base_price >= 6.0
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_5x_seconds,
             MIN(CASE WHEN trade_price / base_price >= 11.0
                 THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                 ELSE NULL END) as time_to_10x_seconds
         FROM (
             SELECT 
                 a.mint,
                 a.price as base_price,
                 a.signal_generation_time,
                 b.vSolInBondingCurve / b.vTokensInBondingCurve as trade_price,
                 b.created_at
             FROM token_selections a
             LEFT JOIN token_trade_events b
                 ON a.mint = b.mint
                 AND b.txType = 'buy'
                 AND b.created_at > a.signal_generation_time
                 AND b.created_at <= a.signal_generation_time + INTERVAL 30 MINUTE
         ) joined_data
         GROUP BY mint, signal_generation_time
     ) tr
         ON mr.mint = tr.mint 
         AND mr.signal_generation_time = tr.signal_generation_time 
     WHERE token_selections.mint = mr.mint 
     AND token_selections.signal_generation_time = mr.signal_generation_time;
     ```
   - Export the dataset into a new parquet file
     ```sql
     COPY token_selections TO 'dataset/token_selections_2025-01-15.fixed.parquet' (FORMAT PARQUET);
     ```
   - Upload the new parquet file to the remote server
     ```sql
     export POD=$(kubectl get pods -l app=event-stream-worker -o jsonpath="{.items[0].metadata.name}") FIXED_PQ_FILE=token_selections_2025-01-15.fixed.parquet; kubectl cp dataset/${FIXED_PQ_FILE} ${POD}:/usr/share/nginx/html/${FIXED_PQ_FILE}
     ```
Sometimes you may want to re-label the dataset, and then compare the newly labeled dataset with the original dataset. In duckdb, run the following query (using `token_selections` as an example)

   - Copy the original `token_selections` into a new table once loaded into duckdb
     ```sql
     CREATE TABLE token_selections_original AS SELECT * FROM token_selections;
     ```
   - Empty the lables (features) from the original dataset
     ```sql
     UPDATE token_selections
     SET max_return_5m = NULL,
         max_return_15m = NULL,
         max_return_30m = NULL,
         time_to_20pct_seconds = NULL,
         time_to_50pct_seconds = NULL,
         time_to_100pct_seconds = NULL,
         time_to_2x_seconds = NULL,
         time_to_5x_seconds = NULL,
         time_to_10x_seconds = NULL;
     ```
   - Label `token_selections` by following steps in the previous section
   - Compare the two datasets
     ```sql
     SELECT
       new.mint, new.signal_generation_time,
       new.max_return_5m AS new_max_return_5m, new.max_return_15m AS new_max_return_15m, new.max_return_30m AS new_max_return_30m, new.time_to_20pct_seconds AS new_time_to_20pct_seconds, new.time_to_50pct_seconds AS new_time_to_50pct_seconds, new.time_to_100pct_seconds AS new_time_to_100pct_seconds, new.time_to_2x_seconds AS new_time_to_2x_seconds, new.time_to_5x_seconds AS new_time_to_5x_seconds, new.time_to_10x_seconds AS new_time_to_10x_seconds,
       orig.max_return_5m AS orig_max_return_5m, orig.max_return_15m AS orig_max_return_15m, orig.max_return_30m AS orig_max_return_30m, orig.time_to_20pct_seconds AS orig_time_to_20pct_seconds, orig.time_to_50pct_seconds AS orig_time_to_50pct_seconds, orig.time_to_100pct_seconds AS orig_time_to_100pct_seconds, orig.time_to_2x_seconds AS orig_time_to_2x_seconds, orig.time_to_5x_seconds AS orig_time_to_5x_seconds, orig.time_to_10x_seconds AS orig_time_to_10x_seconds
     FROM token_selections new
     FULL OUTER JOIN token_selections_original orig
     ON new.mint = orig.mint AND new.signal_generation_time = orig.signal_generation_time
     WHERE ROUND(new.max_return_5m, 3) != ROUND(orig.max_return_5m, 3)
     OR ROUND(new.max_return_15m, 3) != ROUND(orig.max_return_15m, 3)
     OR ROUND(new.max_return_30m, 3) != ROUND(orig.max_return_30m, 3)
     OR new.time_to_20pct_seconds != orig.time_to_20pct_seconds
     OR new.time_to_50pct_seconds != orig.time_to_50pct_seconds
     OR new.time_to_100pct_seconds != orig.time_to_100pct_seconds
     OR new.time_to_2x_seconds != orig.time_to_2x_seconds 
     OR new.time_to_5x_seconds != orig.time_to_5x_seconds 
     OR new.time_to_10x_seconds != orig.time_to_10x_seconds;
     ```
   - You can also compare the two datasets for rows where metrics_updated_at is not NULL in the original dataset
     ```sql
     SELECT
       new.mint, new.signal_generation_time,
       new.max_return_5m AS new_max_return_5m, new.max_return_15m AS new_max_return_15m, new.max_return_30m AS new_max_return_30m, new.time_to_20pct_seconds AS new_time_to_20pct_seconds, new.time_to_50pct_seconds AS new_time_to_50pct_seconds, new.time_to_100pct_seconds AS new_time_to_100pct_seconds, new.time_to_2x_seconds AS new_time_to_2x_seconds, new.time_to_5x_seconds AS new_time_to_5x_seconds, new.time_to_10x_seconds AS new_time_to_10x_seconds,
       orig.max_return_5m AS orig_max_return_5m, orig.max_return_15m AS orig_max_return_15m, orig.max_return_30m AS orig_max_return_30m, orig.time_to_20pct_seconds AS orig_time_to_20pct_seconds, orig.time_to_50pct_seconds AS orig_time_to_50pct_seconds, orig.time_to_100pct_seconds AS orig_time_to_100pct_seconds, orig.time_to_2x_seconds AS orig_time_to_2x_seconds, orig.time_to_5x_seconds AS orig_time_to_5x_seconds, orig.time_to_10x_seconds AS orig_time_to_10x_seconds
     FROM token_selections new
     FULL OUTER JOIN token_selections_original orig
     ON new.mint = orig.mint AND new.signal_generation_time = orig.signal_generation_time
     WHERE
     (
        ROUND(new.max_return_5m, 3) != ROUND(orig.max_return_5m, 3)
     OR ROUND(new.max_return_15m, 3) != ROUND(orig.max_return_15m, 3)
     OR ROUND(new.max_return_30m, 3) != ROUND(orig.max_return_30m, 3)
     OR new.time_to_20pct_seconds != orig.time_to_20pct_seconds
     OR new.time_to_50pct_seconds != orig.time_to_50pct_seconds
     OR new.time_to_100pct_seconds != orig.time_to_100pct_seconds
     OR new.time_to_2x_seconds != orig.time_to_2x_seconds
     OR new.time_to_5x_seconds != orig.time_to_5x_seconds
     OR new.time_to_10x_seconds != orig.time_to_10x_seconds
     )
     AND orig.metrics_updated_at IS NOT NULL;
     ```




## Scratch section
```sql
    -- Calculate max returns
    SELECT 
        mint,
        tce_created_at,
        MAX(CASE WHEN tte_created_at <= tce_created_at + INTERVAL 5 MINUTE 
            THEN trade_price / base_price 
            ELSE NULL END) as max_return_5m,
        MAX(CASE WHEN tte_created_at <= tce_created_at + INTERVAL 15 MINUTE 
            THEN trade_price / base_price 
            ELSE NULL END) as max_return_15m,
        MAX(trade_price / base_price) as max_return_30m
    FROM (
        SELECT 
            a.mint,
            a.v_sol_in_bonding_curve / a.v_tokens_in_bonding_curve * 1000 as base_price,
            a.created_at as tce_created_at,
            b.vSolInBondingCurve / b.vTokensInBondingCurve as trade_price,
            b.created_at as tte_created_at
        FROM token_creation_events a
        LEFT JOIN token_trade_events b
            ON a.mint = b.mint
            AND b.txType = 'buy'
            AND b.created_at > a.created_at
            AND b.created_at <= a.created_at + INTERVAL 30 MINUTE
    ) joined_data
    GROUP BY mint, tce_created_at
```

### Daily positive percentage
```sql
SELECT
      DATE_TRUNC('day', signal_generation_time) AS day,
      COUNT(*) AS total_rows,
      COUNT_IF(max_return_5m > 50) AS max_return_5m_greater_50,
      ROUND(
          (COUNT_IF(max_return_5m > 50) * 100.0) / COUNT(*),
          2
      ) AS percentage_max_return_5m_greater_50,
      COUNT_IF(time_to_50pct_seconds < 300) AS time_to_50pct_under_5min,
      ROUND(
          (COUNT_IF(time_to_50pct_seconds < 300) * 100.0) / COUNT(*),
          2
      ) AS percentage_time_to_50pct_under_5min,
      COUNT_IF(time_to_50pct_seconds IS NOT NULL) AS time_to_50pct_seconds_not_null,
      ROUND(
          (COUNT_IF(time_to_50pct_seconds IS NOT NULL) * 100.0) / COUNT(*),
          2
      ) AS percentage_time_to_50pct_seconds_not_null
  FROM
      token_selections
  GROUP BY
      day
  ORDER BY
      day;
```

```sql
SELECT
     DATE_TRUNC('day', signal_generation_time) AS day,
     COUNT(*) AS total_rows,
     COUNT_IF(time_to_50pct_seconds IS NOT NULL) AS rows_above_threshold,
     ROUND(
         (COUNT_IF(time_to_50pct_seconds IS NOT NULL) * 100.0) / COUNT(*),
         2
     ) AS percentage_above_threshold
FROM
     token_selections_all
GROUP BY
     day
ORDER BY
     day;
```


### Table analysis by joinging token creation events and token trade events
```sql
CREATE TABLE labeled_token_selections AS
WITH last_base_price AS (
    SELECT
        a.mint,
        a.created_at AS tce_created_at,
        -- Original bonding curve price at creation
        a.v_sol_in_bonding_curve / NULLIF(a.v_tokens_in_bonding_curve, 0) * 1000 AS price_at_creation,
        -- Last trade price within 20 seconds
        b.vSolInBondingCurve / NULLIF(b.vTokensInBondingCurve, 0) AS base_price_used,
        -- Timestamp of the last trade used as base price
        b.created_at AS base_price_computed_at
    FROM token_creation_events a
    LEFT JOIN token_trade_events b
        ON a.mint = b.mint
        AND b.txType = 'buy'
        AND b.created_at BETWEEN a.created_at AND a.created_at + INTERVAL 20 SECOND
    QUALIFY ROW_NUMBER() OVER (
        PARTITION BY a.mint, a.created_at 
        ORDER BY b.created_at DESC
    ) = 1
),
joined_data AS (
    SELECT 
        a.mint,
        a.created_at AS tce_created_at,
        lbp.price_at_creation,
        lbp.base_price_used,
        lbp.base_price_computed_at,
        b.vSolInBondingCurve / NULLIF(b.vTokensInBondingCurve, 0) AS trade_price,
        b.created_at AS tte_created_at
    FROM token_creation_events a
    LEFT JOIN last_base_price lbp
        ON a.mint = lbp.mint
        AND a.created_at = lbp.tce_created_at
    LEFT JOIN token_trade_events b
        ON a.mint = b.mint
        AND b.txType = 'buy'
        AND b.created_at > a.created_at
        AND b.created_at <= a.created_at + INTERVAL 30 MINUTE + INTERVAL 20 SECOND
),
labeled_data AS (
    SELECT 
        mint,
        tce_created_at,
        price_at_creation,
        base_price_used,
        base_price_computed_at,
    MAX(
        CASE WHEN tte_created_at <= tce_created_at + INTERVAL 5 MINUTE + INTERVAL 20 SECOND
        THEN trade_price / NULLIF(base_price_used, 0) 
        END
    ) AS max_return_5m,
    MAX(
        CASE WHEN tte_created_at <= tce_created_at + INTERVAL 15 MINUTE + INTERVAL 20 SECOND
        THEN trade_price / NULLIF(base_price_used, 0)
        END
    ) AS max_return_15m,
    MAX(trade_price / NULLIF(base_price_used, 0)) AS max_return_30m
    FROM joined_data
    GROUP BY 
        mint, 
        tce_created_at, 
        price_at_creation, 
        base_price_used, 
        base_price_computed_at
    ORDER BY tce_created_at
)
SELECT
    mint,
    tce_created_at,
    price_at_creation,
    base_price_used,
    base_price_computed_at,
    GREATEST((max_return_5m - 1) * 100, 0.0) AS max_return_5m,
    GREATEST((max_return_15m - 1) * 100, 0.0) AS max_return_15m,
    GREATEST((max_return_30m - 1) * 100, 0.0) AS max_return_30m
FROM labeled_data;
```