import joblib
import numpy as np
import pandas as pd
import os
from fastapi import FastAPI, HTTPException
from contextlib import asynccontextmanager
from pydantic import BaseModel
from typing import List, Optional
from datetime import datetime
from ..features.processor import FeatureProcessor, FeatureInput

class PredictionRequest(BaseModel):
    """Request schema for prediction endpoint"""
    early_buy_ratio: float
    early_buy_total: float
    observation_buy_total: float
    early_sell_total: float
    observation_sell_total: float
    num_holders: int
    price: float
    early_window_seconds: float
    observation_window_seconds: float
    pattern_detection_time: datetime 
    analysis_completion_time: datetime  # Add this
    signal_generation_time: datetime 

class PredictionResponse(BaseModel):
    """Response schema for prediction endpoint"""
    probability: float

class HealthResponse(BaseModel):
    """Response schema for health check"""
    status: str
    model_loaded: bool

# Initialize model and processor
model = None
feature_processor = FeatureProcessor()

@asynccontextmanager
async def lifespan(app: FastAPI):
    """Lifespan event handler for model loading"""
    global model
    try:
        model_path = os.getenv("MODEL_PATH", "models/model.joblib")
        print(f"Loading model from {model_path}")
        model = joblib.load(model_path)
        print(f"Successfully loaded model from {model_path}")
    except Exception as e:
        print(f"Error loading model: {str(e)}")
        model = None
    
    yield
    
    # Clean up resources if needed
    model = None

app = FastAPI(
    title="Trading Signal Predictor",
    description="API for real-time trading signal predictions",
    version="0.1.0",
    lifespan=lifespan
)

# Initialize model and processor
model = None
feature_processor = FeatureProcessor()

@app.post("/predict", response_model=PredictionResponse)
async def predict(request: PredictionRequest):
    """Make a prediction for trading signal probability"""
    if model is None:
        raise HTTPException(status_code=503, detail="Model not loaded")
    
    try:
        # Convert request to feature input
        feature_input = FeatureInput(**request.model_dump())
        
        # Process features
        features = feature_processor.process_single(feature_input)
        
        # Make prediction
        probability = model.predict_proba(features)[0, 1]
        
        return PredictionResponse(probability=float(probability))
    
    except Exception as e:
        raise HTTPException(status_code=400, detail=str(e))

@app.get("/health", response_model=HealthResponse)
async def health_check():
    """Health check endpoint"""
    return HealthResponse(
        status="ok" if model is not None else "error",
        model_loaded=model is not None
    )

# For local testing
if __name__ == "__main__":
    import uvicorn
    uvicorn.run(app, host="0.0.0.0", port=8000)
