# Data Preparation

This doc lists steps to prepare data for doing analysis for arbitrage opportunities.

## Notes

The steps described in this doc are for adhoc analysis on local environment.

Take below factors into consideration when converting these steps to a data pipeline:

update instruments
- it mainly tracks the daily trading volume, so this should run once per day, since it retrieves the previous day's data
- be careful about the EOD definition. different exchanges have different EOD definitions, we may consider to run every 12 hours to make sure we cover all dates

download historical funding rates
- funding rates are updated every 4 or 8 hours. we may run this every 4 hours to make sure we capture all data timely 

download historical mark prices
- the mark prices are hourly candlesticks' close price (subject to change), so we may run it hourly

download historical perpetual contract prices
- the data is mainly used in spread analysis, and we currently use 1 min candlesticks data. we may run it hourly. this data is not used in realtime trading.

Note: All fetcher classes are designed to be idempotent. In case of partial downloads or interruptions, you can safely rerun the script for the same time interval to complete the data collection.

## Binance

1. update instruments
```
python python/fetcher/fetcher_cli.py binance instruments
```

2. download historical funding rates
```
python python/fetcher/fetcher_cli.py binance funding-rates --mode historical --days 3
```

3. download historical mark prices
```
python python/fetcher/fetcher_cli.py binance mark-prices --mode historical --days 3
```

4. download historical perpetual contract prices
```
python python/fetcher/fetcher_cli.py binance contract-prices --mode historical --days 3
```

## OKX

1. update instruments
```
python python/fetcher/fetcher_cli.py okx instruments
```

2. download historical funding rates
```
python python/fetcher/fetcher_cli.py binance funding-rates --mode historical --days 3
```

3. fill the missing next funding time
```
python python/db/fill_missing_next_funding_time.py
```

4. download historical mark prices
```
python python/fetcher/fetcher_cli.py okx mark-prices --mode historical --days 3
```

5. download historical perpetual contract prices
```
python python/fetcher/fetcher_cli.py binance contract-prices --mode historical --days 3
```

## Troubleshooting

### Symbol Normalization
If you encounter issues with missing or incorrect normalized symbols, you can run the following script as a temporary fix:
```
python python/db/normalized_symbols.py
```
Note: This is a fallback solution and should not be needed in normal operation.

## Refresh Materialized Views
```
select refresh_cross_exchange_liquid_pairs();
```

## Future Optimizations

### Data Consistency
- Implement exchange-specific EOD triggers
- Use UTC standardization across exchanges
- Add validation to ensure no data gaps between updates
- Consider exchange-specific timing optimizations

### Data Quality
- Implement automated data quality checks between steps
- Add monitoring for stale data
- Create alerts for missing or anomalous data
- Improve symbol normalization process to eliminate need for fallback script
