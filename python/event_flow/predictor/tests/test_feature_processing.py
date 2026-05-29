def test_feature_processing(feature_processor, sample_data):
    """Test feature processing pipeline"""
    processed = feature_processor._apply_transformations(sample_data)

    # Check log transformations
    for col in feature_processor.log_columns:
        assert f'{col}_log' in processed.columns
        assert processed[f'{col}_log'].isna().sum() == 0

    # Check ratio calculations
    assert 'buy_sell_ratio' in processed.columns
    assert 'buy_sell_ratio_log' in processed.columns
    assert processed['buy_sell_ratio'].min() >= 0

    # Check time-based features
    assert 'hour_of_day' in processed.columns
    assert 'day_of_week' in processed.columns
    assert processed['hour_of_day'].between(0, 23).all()
    assert processed['day_of_week'].between(0, 6).all()
