## Tuning the number of copycats vs minutes window

```
WITH RECURSIVE params AS (
  -- Generate combinations of N and M to test
  SELECT 
    n_copycats,
    minute_window
  FROM 
    generate_series(5, 15) as n_copycats,
    generate_series(1, 5) as minute_window
),
trading_opportunities AS (
  SELECT 
    p.n_copycats,
    p.minute_window,
    cf.original_token_mint,
    MIN(cf.created_at) as signal_time,
    COUNT(*) as actual_copies,
    -- Get performance metrics
    m.initial_price,
    m.peak_price,
    m.peak_multiple,
    m.lowest_price,
    m.seconds_to_peak
  FROM params p
  CROSS JOIN token_creation_copycat_features cf
  JOIN token_metrics m ON cf.original_token_mint = m.mint
  WHERE NOT cf.is_original
  GROUP BY 
    p.n_copycats,
    p.minute_window,
    cf.original_token_mint,
    m.initial_price,
    m.peak_price,
    m.peak_multiple,
    m.lowest_price,
    m.seconds_to_peak
  HAVING 
    COUNT(*) >= p.n_copycats AND
    MAX(cf.created_at) - MIN(cf.created_at) <= (p.minute_window || ' minutes')::interval
)
SELECT 
  n_copycats,
  minute_window,
  COUNT(*) as total_opportunities,
  -- Success metrics
  COUNT(*) FILTER (WHERE peak_multiple >= 2) as reached_2x,
  COUNT(*) FILTER (WHERE peak_multiple >= 1.5) as reached_1_5x,
  COUNT(*) FILTER (WHERE lowest_price <= initial_price * 0.5) as hit_stop_loss,
  -- Success rates
  ROUND(COUNT(*) FILTER (WHERE peak_multiple >= 2)::numeric / COUNT(*) * 100, 2) as pct_2x,
  ROUND(COUNT(*) FILTER (WHERE peak_multiple >= 1.5)::numeric / COUNT(*) * 100, 2) as pct_1_5x,
  ROUND(COUNT(*) FILTER (WHERE lowest_price <= initial_price * 0.5)::numeric / COUNT(*) * 100, 2) as pct_stop_loss,
  -- Average performance when successful
  ROUND(AVG(CASE WHEN peak_multiple >= 2 THEN seconds_to_peak END)) as avg_seconds_to_2x,
  ROUND(AVG(peak_multiple) FILTER (WHERE peak_multiple >= 2), 2) as avg_peak_multiple_when_successful
FROM trading_opportunities
GROUP BY n_copycats, minute_window
ORDER BY pct_2x DESC, total_opportunities DESC
LIMIT 10;
```
