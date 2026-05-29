def test_data_loading(sample_data):
    """Test that data loads correctly and has expected columns"""
    assert not sample_data.empty
    expected_cols = [
        'early_buy_ratio', 'early_buy_total', 'observation_buy_total',
        'early_sell_total', 'observation_sell_total', 'num_holders',
        'price', 'early_window_seconds', 'observation_window_seconds',
        'pattern_detection_time', 'analysis_completion_time', 'signal_generation_time'
    ]
    for col in expected_cols:
        assert col in sample_data.columns
