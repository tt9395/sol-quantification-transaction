## Opportunity Discovery Mining
- Purpose: Find tradeable pairs and their characteristics
- Key metrics:
  - Historical volume analysis for liquidity
  - Exchange listing overlap
  - Trading fee structures
  - Tick sizes and contract specifications

## Example

Finding: "BTCUSDT has consistent volume >$10M on both Binance and OKX, while ETHUSDT often drops below $5M on OKX during Asian hours"

Parameter Definition:

```
TRADEABLE_PAIRS = {
    'BTCUSDT': {
        'max_position': '1 BTC',  # high liquidity allows larger size
        'active_hours': '24/7'    # can trade anytime
    },
    'ETHUSDT': {
        'max_position': '10 ETH', # smaller size due to liquidity
        'active_hours': '0900-1700 UTC'  # avoid low liquidity periods
    }
}
```
