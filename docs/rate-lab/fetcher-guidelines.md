# Data Fetcher Implementation Guidelines

This document outlines the requirements and best practices for implementing exchange data fetcher classes.

## Core Requirements

### Idempotency
- All fetcher methods must be idempotent
- Multiple calls with the same parameters should not create duplicate data
- Implement proper upsert logic when saving to database

### Error Handling
1. API Errors
   - Implement exponential backoff for rate limits
   - Handle connection timeouts with appropriate retries
   - Log detailed error information for debugging
   - Maintain clear distinction between temporary and permanent failures

2. Data Validation
   - Validate response data structure before processing
   - Check for missing required fields
   - Verify data types and ranges
   - Log warnings for unexpected but non-critical issues

3. Edge Cases
   - Handle empty responses gracefully
   - Manage timezone conversions properly

### Rate Limiting
1. Implementation
   - Respect exchange-specific rate limits

2. Optimization
   - Batch requests when possible
   - Cache frequently accessed data

## Best Practices

### Code Structure
1. Base Class
   - Implement common functionality in base fetcher class
   - Define clear interface for required methods
   - Provide utility functions for common operations

2. Exchange-Specific Classes
   - Inherit from base fetcher class
   - Implement exchange-specific endpoint handling
   - Handle exchange-specific data formats
   - Document any exchange-specific limitations

### Configuration
1. Required Settings
   - API credentials management
   - Rate limit parameters
   - Endpoint URLs
   - Timeout values

2. Optional Settings
   - Retry parameters
   - Batch sizes
   - Cache duration
   - Debug flags

### Testing
1. Unit Tests
   - Mock API responses
   - Test error handling
   - Verify data transformation
   - Check rate limiting logic

2. Integration Tests
   - Test with real API (with reduced rate limits)
   - Verify data persistence
   - Check idempotency
   - Test concurrent access

### Logging
1. Required Events
   - API calls (with sanitized parameters)
   - Rate limit warnings
   - Data validation issues
   - Error conditions

2. Logging Format
   - Include timestamp
   - Log structured data when possible
   - Include context for debugging

## Monitoring Recommendations

1. Health Metrics
   - Request success/failure rates
   - Response times

2. Business Metrics
   - Data completeness
   - Number of instruments tracked

Remember that these guidelines serve as a foundation - specific exchanges may require additional considerations or modifications based on their unique characteristics or requirements.
