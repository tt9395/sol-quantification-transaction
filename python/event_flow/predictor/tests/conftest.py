import pytest
import pandas as pd
import os
from datetime import datetime, timedelta
from trading_signal_predictor.model.trainer import ModelTrainer
from trading_signal_predictor.features.processor import FeatureProcessor
from trading_signal_predictor.api.service import app
from fastapi.testclient import TestClient

@pytest.fixture
def sample_data():
    """Load sample parquet data"""
    path = os.path.join(os.path.dirname(__file__), "test_data/token_selections_2024-12-30.parquet")
    df = pd.read_parquet(path)

    # Add sample timestamp data
    current_time = datetime.now()
    df['pattern_detection_time'] = current_time - timedelta(minutes=30)
    df['analysis_completion_time'] = current_time - timedelta(minutes=25)
    df['signal_generation_time'] = current_time - timedelta(minutes=20)

    # Ensure timestamps are timezone-aware
    df['pattern_detection_time'] = pd.to_datetime(df['pattern_detection_time']).dt.tz_localize('UTC')
    df['analysis_completion_time'] = pd.to_datetime(df['analysis_completion_time']).dt.tz_localize('UTC')
    df['signal_generation_time'] = pd.to_datetime(df['signal_generation_time']).dt.tz_localize('UTC')

    # Save updated dataframe and reload
    df.to_parquet(path)
    return pd.read_parquet(path)

@pytest.fixture
def feature_processor():
    return FeatureProcessor()

@pytest.fixture
def model_trainer(tmp_path):
    return ModelTrainer(output_dir=tmp_path)

@pytest.fixture
def test_model(tmp_path):
    """Create a simple test model"""
    model_path = os.path.join(os.path.dirname(__file__), "test_data/sample_model/model.joblib")
    print(f"Test model path: {model_path}")  # Debug log to verify path
    return model_path

@pytest.fixture
def test_client(test_model):
    """Test client with loaded model"""
    # Set model path for testing
    os.environ["MODEL_PATH"] = str(test_model)
    
    # Use context manager to ensure lifespan events run
    with TestClient(app) as client:
        # Verify model loaded
        health_response = client.get("/health")
        if not health_response.json()["model_loaded"]:
            pytest.fail("Failed to load model in test client setup")
        yield client
