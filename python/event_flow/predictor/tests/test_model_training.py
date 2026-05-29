from trading_signal_predictor.label_creator import LabelCreator

def test_model_training(model_trainer, feature_processor, sample_data):
    """Test model training pipeline"""
    # Create labels
    label_creator = LabelCreator()
    labeled_data = label_creator.create_labels(sample_data, '50pct', 5)

    # Prepare features
    processed = feature_processor._apply_transformations(labeled_data)
    X = processed[feature_processor.get_feature_columns()]
    y = labeled_data['achieve_50pct_5m']

    # Train model
    model = model_trainer.train_model(X, y)

    # Basic model checks
    assert hasattr(model, 'predict_proba')
    assert len(model.feature_importances_) == X.shape[1]

    # Test evaluation
    metrics = model_trainer.evaluate_model(model, X, y)
    assert 'average_precision' in metrics
    assert 'confusion_matrix' in metrics
    assert 'feature_importance' in metrics
