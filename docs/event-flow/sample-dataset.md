# Trading Signal Dataset Documentation

## Overview
This dataset contains trading signals and their associated metrics for cryptocurrency tokens. Each record represents a trading opportunity with various features calculated over different time windows.

## Sample Record
```
id: 3921
mint: 5jzVWM8kseVqm6KY4f9LFH21NSGNM4QmgGMw4wir5YNe
symbol: SOLV
analysis_completion_time: 2024-12-30 14:29:54.627000
pattern_detection_time: 2024-12-30 14:29:34.614000
signal_generation_time: 2024-12-30 14:29:54.627000
early_buy_ratio: 0.9714462894951442
early_sell_ratio: 0.0
early_buy_total: 85041498468305.0
observation_buy_total: 87541122332662.0
early_sell_total: 0.0
observation_sell_total: 956299574372.0
num_holders: 13
early_window_seconds: 5
observation_window_seconds: 20
price: 5.2707600067214724e-05
passed_filter: True
max_return_5m: 4.779968209616172
max_return_15m: 4.779968209616172
max_return_30m: 4.779968209616172
time_to_20pct_seconds: nan
time_to_50pct_seconds: nan
time_to_100pct_seconds: nan
time_to_2x_seconds: nan
time_to_5x_seconds: nan
time_to_10x_seconds: nan
metrics_updated_at: 2024-12-30 14:59:55.999313
```

## Key Fields

### Features
- `early_buy_ratio`: Numeric feature representing the ratio of early buys
- `early_window_seconds`: Strategy parameter (constant across dataset, 5 seconds)
- `observation_window_seconds`: Strategy parameter (constant across dataset, 20 seconds)
- `early_buy_total`: Total volume of early buy orders
- `observation_buy_total`: Total volume of buy orders in observation window
- `early_sell_total`: Total volume of early sell orders
- `observation_sell_total`: Total volume of sell orders in observation window
- `num_holders`: Number of token holders
- `price`: Token price at signal generation

### Labels (Prediction Targets)
- `max_return_5m`: Maximum return within 5 minutes
- `max_return_15m`: Maximum return within 15 minutes
- `max_return_30m`: Maximum return within 30 minutes

### Time-to-Return Metrics
These fields are only populated if the return threshold is reached within the observation window:
- `time_to_20pct_seconds`: Time to reach 20% return
- `time_to_50pct_seconds`: Time to reach 50% return
- `time_to_100pct_seconds`: Time to reach 100% return
- `time_to_2x_seconds`: Time to reach 2x return
- `time_to_5x_seconds`: Time to reach 5x return
- `time_to_10x_seconds`: Time to reach 10x return

### Metadata
- `metrics_updated_at`: Timestamp of forward-looking metrics computation (not for model use)
- `passed_filter`: Signal filter status (not for model use)
- `analysis_completion_time`: Analysis completion timestamp
- `pattern_detection_time`: Pattern detection timestamp
- `signal_generation_time`: Signal generation timestamp

