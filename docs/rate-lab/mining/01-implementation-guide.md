# Mining Implementation Guidelines

## Data Preparation (Phase 1)

### Database Layer
- Create and maintain a centralized mining_data table
- Store time-aligned, cleaned data for liquid pairs
- Ensure all fields are non-null
- Use timestamp as primary index

### Data Processing Layer
- Use pandas for complex time series alignment
- Forward fill missing data within reasonable thresholds
- Document data cleaning assumptions
- Filter out pairs with incomplete/unreliable data

## Analysis Implementation (Phase 2)

### Base Structure
- Start with mining_data table as foundation
- Implement analysis as DataFrame operations
- Add derived columns progressively
- Use time as index consistently

### Calculation Guidelines
- No lookahead bias - clearly separate historical/future data
- Document assumptions about data freshness
- Use vectorized operations for performance
- Maintain clear dependency chain between metrics

### Output Format
- Standardize output DataFrame structure
- Include metadata about analysis parameters
- Enable easy export to CSV/visualization
- Maintain time series index

## Code Organization
- Separate data loading from analysis logic
- Create reusable data processing functions
- Document data quality requirements
- Include basic validation checks

## Future Extensions
- Design for adding new metrics incrementally
- Plan for new exchange support
- Consider performance with larger datasets
- Enable parameterized analysis
