# Analyze pump-and-dump pattern


1. Download parquet files for both datasets to local disk
    - `dataset/token_selections_2025-01-15.fixed.parquet`: This parquet file contains LABELED data.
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
3. Simple analysis without worryng about streaks
    - Run the following query to find the tokens that are pumped >20% in the next 10 seconds after signal time
        ```sql
        WITH trades_within_window AS (
          SELECT
            t.mint,
            s.signal_generation_time AS signal_time,
            t.created_at AS trade_time,
            t.vSolInBondingCurve / NULLIF(t.vTokensInBondingCurve, 0) AS price
          FROM token_trade_events t
          JOIN token_selections s
            ON t.mint = s.mint
            AND t.created_at BETWEEN s.signal_generation_time 
                                AND s.signal_generation_time + INTERVAL '10 seconds'
        ),
        
        first_trades AS (
          SELECT
            mint,
            signal_time,
            FIRST_VALUE(price) OVER (
              PARTITION BY mint, signal_time 
              ORDER BY trade_time
            ) AS first_trade_price
          FROM trades_within_window
          QUALIFY ROW_NUMBER() OVER (
            PARTITION BY mint, signal_time 
            ORDER BY trade_time
          ) = 1
        ),
        
        price_extremes AS (
          SELECT
            mint,
            signal_time,
            MAX(price) AS peak_price,
            MIN(price) AS max_drawdown_price
          FROM trades_within_window
          GROUP BY 1, 2
        ),
        
        time_extremes AS (
          SELECT
            tw.mint,
            tw.signal_time,
            MIN(tw.trade_time) FILTER (WHERE tw.price = pe.peak_price) AS peak_time,
            MIN(tw.trade_time) FILTER (WHERE tw.price = pe.max_drawdown_price) AS max_drawdown_time
          FROM trades_within_window tw
          JOIN price_extremes pe
            ON tw.mint = pe.mint
            AND tw.signal_time = pe.signal_time
          GROUP BY 1, 2
        )
        
        SELECT
          ft.mint,
          ft.signal_time,
          ft.first_trade_price,
          pe.peak_price,
          te.peak_time,
          ROUND((pe.peak_price - ft.first_trade_price) / ft.first_trade_price * 100, 2) AS peak_percent,
          EXTRACT(epoch FROM (te.peak_time - ft.signal_time)) AS latency_to_peak_seconds,
          pe.max_drawdown_price,
          ROUND((ft.first_trade_price - pe.max_drawdown_price) / ft.first_trade_price * 100, 2) AS max_drawdown_percent,
          EXTRACT(epoch FROM (te.max_drawdown_time - ft.signal_time)) AS latency_to_max_drawdown_seconds
        FROM first_trades ft
        JOIN price_extremes pe
          ON ft.mint = pe.mint
          AND ft.signal_time = pe.signal_time
        JOIN time_extremes te
          ON ft.mint = te.mint
          AND ft.signal_time = te.signal_time
        WHERE pe.peak_price >= 1.2 * ft.first_trade_price
        ORDER BY peak_percent DESC;
        ```
    - Run the following query to find the tokens that are pumped >20% in the next 10 seconds after pattern detection time
        ```sql
        WITH trades_within_window AS (
          SELECT
            t.mint,
            s.pattern_detection_time AS signal_time,
            t.created_at AS trade_time,
            t.vSolInBondingCurve / NULLIF(t.vTokensInBondingCurve, 0) AS price
          FROM token_trade_events t
          JOIN token_selections s
            ON t.mint = s.mint
            AND t.created_at BETWEEN s.pattern_detection_time 
                                AND s.pattern_detection_time + INTERVAL '10 seconds'
        ),
        
        first_trades AS (
          SELECT
            mint,
            signal_time,
            FIRST_VALUE(price) OVER (
              PARTITION BY mint, signal_time 
              ORDER BY trade_time
            ) AS first_trade_price
          FROM trades_within_window
          QUALIFY ROW_NUMBER() OVER (
            PARTITION BY mint, signal_time 
            ORDER BY trade_time
          ) = 1
        ),
        
        price_extremes AS (
          SELECT
            mint,
            signal_time,
            MAX(price) AS peak_price,
            MIN(price) AS max_drawdown_price
          FROM trades_within_window
          GROUP BY 1, 2
        ),
        
        time_extremes AS (
          SELECT
            tw.mint,
            tw.signal_time,
            MIN(tw.trade_time) FILTER (WHERE tw.price = pe.peak_price) AS peak_time,
            MIN(tw.trade_time) FILTER (WHERE tw.price = pe.max_drawdown_price) AS max_drawdown_time
          FROM trades_within_window tw
          JOIN price_extremes pe
            ON tw.mint = pe.mint
            AND tw.signal_time = pe.signal_time
          GROUP BY 1, 2
        )
        
        SELECT
          ft.mint,
          ft.signal_time,
          ft.first_trade_price,
          pe.peak_price,
          te.peak_time,
          ROUND((pe.peak_price - ft.first_trade_price) / ft.first_trade_price * 100, 2) AS peak_percent,
          EXTRACT(epoch FROM (te.peak_time - ft.signal_time)) AS latency_to_peak_seconds,
          pe.max_drawdown_price,
          ROUND((ft.first_trade_price - pe.max_drawdown_price) / ft.first_trade_price * 100, 2) AS max_drawdown_percent,
          EXTRACT(epoch FROM (te.max_drawdown_time - ft.signal_time)) AS latency_to_max_drawdown_seconds
        FROM first_trades ft
        JOIN price_extremes pe
          ON ft.mint = pe.mint
          AND ft.signal_time = pe.signal_time
        JOIN time_extremes te
          ON ft.mint = te.mint
          AND ft.signal_time = te.signal_time
        WHERE pe.peak_price >= 1.2 * ft.first_trade_price
        ORDER BY peak_percent DESC;
        ```
    - Run co-occurrency analysis
        ```sql
        WITH
          PatternA AS (SELECT DISTINCT mint FROM sniper_token_selections_signal_generation),
          PatternB AS (SELECT DISTINCT mint FROM token_selections WHERE max_return_5m > 50),
          Intersection AS (
            SELECT COUNT(DISTINCT a.mint) AS overlap
            FROM PatternA a INNER JOIN PatternB b ON a.mint = b.mint
          ),
          UnionCount AS (
            SELECT COUNT(DISTINCT mint) AS total
            FROM (SELECT mint FROM PatternA UNION ALL SELECT mint FROM PatternB)
          ),
          Counts AS (
            SELECT 
              (SELECT overlap FROM Intersection) AS overlapping_tokens,
              (SELECT total FROM UnionCount) AS union_tokens
          )
          SELECT
            overlapping_tokens,
            union_tokens,
            ROUND((overlapping_tokens * 1.0 / union_tokens), 4) AS jaccard_index
          FROM Counts;
        ```

4. Complex analysis considering streaks (WIP)
    - Run analysis
        ```sql
        WITH joined_trades AS (
          SELECT
            t.mint,
            s.signal_generation_time AS signal_time,
            t.created_at AS trade_time,
            s.price AS base_price,
            t.vSolInBondingCurve / t.vTokensInBondingCurve as price           
          FROM token_trade_events t
          JOIN token_selections s
            ON t.mint = s.mint
            AND t.created_at >= s.signal_generation_time
        ),
        
        trades_ordered AS (
          SELECT
            *,
            ROW_NUMBER() OVER (
              PARTITION BY mint, signal_time 
              ORDER BY trade_time
            ) AS trade_sequence
          FROM joined_trades
        ),
        
        price_changes AS (
          SELECT
            *,
            LAG(price) OVER (
              PARTITION BY mint, signal_time 
              ORDER BY trade_time
            ) AS prev_price,
            CASE 
              WHEN price > LAG(price) OVER (
                PARTITION BY mint, signal_time 
                ORDER BY trade_time
              ) THEN 1 
              ELSE 0 
            END AS is_increase
          FROM trades_ordered
        ),
        
        running_increases AS (
          SELECT
            *,
            SUM(CASE WHEN is_increase = 0 THEN 1 ELSE 0 END) OVER (
              PARTITION BY mint, signal_time 
              ORDER BY trade_time
            ) AS streak_group
          FROM price_changes
        ),
        
        pump_analysis AS (
          SELECT
            mint,
            signal_time,
            base_price,
            MAX(price) AS peak_price,
            MAX(trade_time) AS peak_time,
            COUNT(*) AS pump_trade_count
          FROM running_increases
          WHERE streak_group = 0  -- First uninterrupted increasing streak
            AND price >= 1.2 * base_price  -- At least 20% above base price
          GROUP BY 1, 2, 3
          HAVING COUNT(*) >= 3  -- Minimum 3 consecutive increasing trades
        )
        
        SELECT
          mint,
          signal_time,
          peak_price,
          peak_time,
          -- Calculate percentage gain from base to peak
          ROUND((peak_price - base_price) / base_price * 100, 2) AS peak_percent,
          -- Calculate time from signal to peak (in minutes)
          EXTRACT(EPOCH FROM (peak_time - signal_time)) / 60 AS latency_to_peak_minutes
        FROM pump_analysis
        ORDER BY peak_percent DESC;
        ```

    - Run analysis
        ```sql
        WITH joined_trades AS (
          -- Combine trades with signal events
          SELECT
            t.mint,
            s.signal_generation_time AS signal_time,
            t.created_at AS trade_time,
            s.price AS base_price,
            t.vSolInBondingCurve / t.vTokensInBondingCurve as price
          FROM token_trade_events t
          JOIN token_selections s  -- Your table containing signal timestamps
            ON t.mint = s.mint
            AND t.created_at >= s.signal_generation_time
        ),
    
        trades_ordered AS (
          -- Order trades chronologically per token/signal
          SELECT
            *,
            ROW_NUMBER() OVER (PARTITION BY mint, signal_time ORDER BY trade_time) AS trade_sequence
          FROM joined_trades
        ),
    
        price_changes AS (
          -- Track price changes and streaks of increases
          SELECT
            *,
            LAG(price) OVER (PARTITION BY mint, signal_time ORDER BY trade_time) AS prev_price,
            CASE 
              WHEN price > LAG(price) OVER (PARTITION BY mint, signal_time ORDER BY trade_time) THEN 1 
              ELSE 0 
            END AS is_increase
          FROM trades_ordered
        ),
    
        running_increases AS (
          -- Count cumulative non-increases to group streaks
          SELECT
            *,
            SUM(CASE WHEN is_increase = 0 THEN 1 ELSE 0 END) OVER (
              PARTITION BY mint, signal_time
              ORDER BY trade_time
              -- ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW  -- Explicit frame for clarity
            ) AS streak_group
          FROM price_changes
        ),

        initial_peak AS (
          SELECT
            mint,
            signal_time,
            price AS peak_price,
            trade_time AS peak_time
          FROM (
            SELECT
              *,
              RANK() OVER (
                PARTITION BY mint, signal_time 
                ORDER BY price DESC, trade_time ASC
              ) AS price_rank
            FROM running_increases
            WHERE streak_group = 0  -- First increasing streak
              AND price >= 1.5 * base_price  -- At least 50% above base price
          ) ranked
          WHERE price_rank = 1
          HAVING COUNT(*) >= 3  -- Minimum 3 trades in pump phase
        ),

        initial_peak1 AS (
          SELECT
            mint,
            signal_time,
            price AS peak_price,
            trade_time AS peak_time
          FROM (
            SELECT
              *,
              RANK() OVER (
                PARTITION BY mint, signal_time 
                ORDER BY price DESC, trade_time ASC  -- Prioritize earliest peak if multiple highs
              ) AS price_rank
            FROM running_increases
            WHERE streak_group = 0  -- Or adjust to include multiple streaks
          ) ranked
          WHERE price_rank = 1
        ),
    
        initial_peak2 AS (
          -- Find the peak price during the first uninterrupted increase streak
          SELECT
            mint,
            signal_time,
            MAX(price) AS peak_price,
            MAX(trade_time) AS peak_time
          FROM running_increases
          WHERE streak_group = 0  -- Only include trades from the first increasing streak
          GROUP BY mint, signal_time
        ),
    
        dump_detection AS (
          -- Check for a significant drop after the peak
          SELECT
            t.mint,
            t.signal_time,
            ip.peak_price,
            ip.peak_time,
            MIN(t.trade_time) AS dump_time,
            MIN(t.price) AS dump_price
          FROM joined_trades t
          JOIN initial_peak ip
            ON t.mint = ip.mint
            AND t.signal_time = ip.signal_time
            AND t.trade_time > ip.peak_time
          WHERE t.price < ip.peak_price * 0.5  -- Adjust threshold (e.g., 50% drop)
          GROUP BY t.mint, t.signal_time, ip.peak_price, ip.peak_time
        )
    
        -- Final result: Tokens that pumped and dumped
        SELECT
          ip.mint,
          ip.signal_time,
          ip.peak_price,
          ip.peak_time,
          dd.dump_time,
          dd.dump_price,
          (ip.peak_price - dd.dump_price) / ip.peak_price AS dump_percent
        FROM initial_peak ip
        LEFT JOIN dump_detection dd
          ON ip.mint = dd.mint
          AND ip.signal_time = dd.signal_time
        WHERE dd.dump_time IS NOT NULL;  -- Filter only successful pumps with dumps
        ```