from datetime import datetime, timezone

def test_predict_endpoint(test_client):
    """Test prediction endpoint with valid data"""
    test_data = {
        "early_buy_ratio": 0.5,
        "early_buy_total": 1000,
        "observation_buy_total": 5000,
        "early_sell_total": 200,
        "observation_sell_total": 1000,
        "num_holders": 50,
        "price": 0.01,
        "early_window_seconds": 300,
        "observation_window_seconds": 1800,
        "pattern_detection_time": datetime.now(timezone.utc).isoformat(),
        "analysis_completion_time": datetime.now(timezone.utc).isoformat(),
        "signal_generation_time": datetime.now(timezone.utc).isoformat()
    }

    # Test prediction
    response = test_client.post("/predict", json=test_data)
    assert response.status_code == 200
    assert 0 <= response.json()["probability"] <= 1

def test_health_check(test_client):
    """Test health check endpoint"""
    response = test_client.get("/health")
    assert response.status_code == 200
    assert response.json()["status"] in ["ok", "error"]
