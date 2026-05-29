## Time Series Data Processing

### Data Fetching
- Fetch raw data separately for each data type and exchange
- Use explicit time ranges instead of `NOW()` in queries
- Keep data fetching logic separate from processing logic

### Time Alignment & Joining
1. Standardize timestamps:
   - Use resample() to convert irregular timestamps to regular intervals
   - For funding rates, use hourly intervals ('1H') since they update every 4-8 hours
   - Use forward fill (ffill) to carry forward last known values

2. Join data between exchanges:
   - Use merge_asof() for "fuzzy" joining on timestamps
   - Set appropriate tolerance (e.g., '1H' for funding rates)
   - Join on normalized_symbol to match instruments across exchanges

3. Data Quality:
   - Handle missing data with forward fill
   - Never use future data when resampling
   - Validate data completeness before analysis

### Example Process Flow
1. Fetch liquid pairs list
2. Fetch raw funding rates and prices for each exchange
3. Resample each exchange's data to hourly intervals
4. Forward fill missing values
5. Join exchanges' data using merge_asof with tolerance
6. Clean up and standardize column names

This approach ensures:
- Reliable time alignment between exchanges
- No look-ahead bias
- Efficient data processing
- Clean, analyzable data for mining operations

