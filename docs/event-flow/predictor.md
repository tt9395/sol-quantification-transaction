# Trading Signal Predictor Service

## Overview
Build a service that serves real-time predictions for trading signals using our trained XGBoost model. The service accepts raw features matching the training data schema and returns prediction probabilities.

## Design Goals
- Real-time inference (target <100ms latency)
- Simple, maintainable codebase
- Consistent feature processing between training and inference
- Easy model updates via container rebuilds

## Project Structure
```
python/event_flow/train
�?  ├── features/
�?  �?  └── processor.py     # Feature processing logic
�?  ├── model/
�?  �?  ├── trainer.py       # Training script (modified from existing)
�?  �?  └── predictor.py     # Inference logic
�?  └── api/
�?      └── service.py       # FastAPI service
├── Dockerfile
└── requirements.txt
```

## Key Components

### Feature Processing (`features/processor.py`)
- Shared logic for both training and inference
- Input validation using Pydantic models
- Feature transformations:
  - Log transformations
  - Ratio calculations
  - Any necessary scaling

### Model Training (`model/trainer.py`)
- Modified from existing script
- Additional functionality:
  - Save model to `model.joblib`
  - Save feature metadata (column names, transformations)
  - Export evaluation metrics

### Inference Service (`api/service.py`)
- FastAPI service with two endpoints:
  - POST `/predict` - Trading signal predictions
  - GET `/health` - Health check
- Load model at startup
- Use shared feature processor
- Return prediction probabilities

## API Contract
```python
# POST /predict
Request:
{
    "early_buy_ratio": float,
    "early_buy_total": float,
    "observation_buy_total": float,
    # ... other raw features
}

Response:
{
    "probability": float  # Probability of target event
}
```

## Phase 1 Implementation Plan
1. Extract feature processing logic
2. Modify training script to export model
3. Build basic FastAPI service
4. Add input validation
5. Add monitoring (latency, requests/sec)
6. Deploy to test environment

## Future Considerations
- Model versioning
- A/B testing
- Batch prediction API
- Feature importance analysis API
