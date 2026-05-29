## Spread Pattern Mining
- Purpose: Understand execution costs and risks
- Analysis areas:
  - Spread distributions at different times
  - Volume impact on spreads
  - How spreads behave near funding rate updates
  - Correlation between spreads and rate differentials
- This helps set realistic profit thresholds

## Example

Finding: "BTC spreads widen to 0.05% during funding updates but average 0.02% otherwise"

Parameter Definition:
```
EXECUTION_RULES = {
    'max_entry_spread': 0.02,  # normal market conditions
    'emergency_exit_spread': 0.05,  # worst acceptable spread
    'avoid_execution_times': ['7:55-8:05 UTC']  # funding update windows
}
```
