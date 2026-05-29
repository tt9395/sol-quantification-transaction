## Profit Lock Analysis

- Purpose: Determine conditions where profit becomes guaranteed vs speculative
- Key Metrics:
  ```
  1. Minimum Profitable Duration (MPD)
     = (Entry Costs) / (Hourly Funding Income)
     Example: If spread cost = 0.04% and funding diff = 0.01% per 8h
     MPD = 0.04% / (0.01% / 8h) = 32 hours

  2. Historical Duration Probability (HDP)
     = % of times rate differential lasted longer than MPD
     Example: "0.01% diff lasts >32h in 40% of cases"

  3. Funding Rate Stability Score
     = Std Dev of rate changes at update times
     Example: "BTC rate changes avg ±0.002% vs ETH ±0.005%"
  ```

- Affects Trading Parameters:
  ```python
  PROFIT_LOCK_RULES = {
      'BTCUSDT': {
          'min_guaranteed_hours': 24,  # must have funding visibility for 24h
          'min_rate_stability_score': 0.003,  # max acceptable rate volatility
          'required_duration_probability': 0.6  # historical success rate threshold
      },
      'entry_conditions': {
          'normal': {
              'min_funding_diff': 0.01,
              'max_entry_cost': 0.03  # ensures 24h MPD
          },
          'aggressive': {
              'min_funding_diff': 0.02,
              'max_entry_cost': 0.05  # higher cost acceptable with higher diff
          }
      }
  }
  ```
