# ML Filter Integration Design

## Overview
Integrate ML model predictions into token selection signal generator by implementing a new ML-based filter. The ML service is exposed via FastAPI and accepts raw features to return prediction probabilities.

## Architecture Changes

### New Directory Structure
```
trade_server/src/
├── ml/
│   ├── features.rs     # Feature aggregation
│   ├── filter.rs       # ML filter implementation
│   └── client.rs       # HTTP client
└── filter/
    ├── traits.rs       # Filter trait
    ├── basic.rs        # Original filter 
    └── mod.rs
```

### Key Interfaces

```rust
// Feature Aggregation
struct MLFeatures {
    analysis: TokenAnalysisSignal,
    price: f64,
}

// Filter Trait
trait Filter {
    fn apply(&self, features: &MLFeatures) -> bool;
}

// ML Filter
struct MLModelFilter {
    client: reqwest::Client,
    endpoint: String,
    probability_threshold: f64,
}
```

## Implementation Notes
- MLFeatures encapsulates all data needed for prediction
- Filter trait updated to use MLFeatures
- Original filter logic moved to BasicFilter
- MLModelFilter handles HTTP calls to prediction service
- Error handling defaults to passing signals through

## Development Tasks

1. Feature Data Structure
   - Create ml module and submodules
   - Implement MLFeatures struct
   - Add conversion from TokenAnalysisSignal

2. Filter Trait Migration
   - Move filter.rs to filter/traits.rs
   - Update trait to use MLFeatures
   - Implement BasicFilter with original logic

3. ML Filter Implementation  
   - Implement HTTP client for ML service
   - Add error handling and logging
   - Configure endpoint and threshold via config

4. Integration
   - Update TokenSelectionSignalGenerator to use new filter
   - Add tests for ML filter
   - Add metrics/monitoring
