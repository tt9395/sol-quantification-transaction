# Useful queries

## Finding data gaps

```
SELECT 
    exchange,
    normalized_symbol,
    timestamp as gap_start,
    next_timestamp as gap_end,
    EXTRACT(EPOCH FROM (next_timestamp - timestamp)) / 3600 as gap_hours
FROM (
    SELECT 
        exchange,
        normalized_symbol,
        timestamp,
        LEAD(timestamp) OVER (PARTITION BY exchange, normalized_symbol ORDER BY timestamp) as next_timestamp
    FROM funding_rates
) subq
WHERE EXTRACT(EPOCH FROM (next_timestamp - timestamp)) / 3600 > 8
ORDER BY gap_hours DESC
LIMIT 10;
```

## Check historical funding rate differences

```
WITH funding_pairs AS (
  SELECT 
    f1.timestamp,
    f1.normalized_symbol,
    f1.funding_rate as binance_rate,
    f2.funding_rate as okx_rate,
    f2.funding_rate - f1.funding_rate as funding_diff,
    (f2.funding_rate - f1.funding_rate) * 365 * 3 * 100 as annualized_diff
  FROM funding_rates f1
  JOIN funding_rates f2 
    ON f1.timestamp = f2.timestamp 
    AND f1.normalized_symbol = f2.normalized_symbol
  WHERE f1.exchange = 'BINANCE'
    AND f2.exchange = 'OKX'
    AND f1.normalized_symbol = 'ACT/USDT'
    AND f1.timestamp >= NOW() - INTERVAL '7 days'
)
SELECT 
  timestamp,
  binance_rate,
  okx_rate,
  funding_diff,
  annualized_diff as apy
FROM funding_pairs
ORDER BY timestamp DESC;
```
