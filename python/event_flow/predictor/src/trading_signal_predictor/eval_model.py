import argparse
import pandas as pd
from trading_signal_predictor import TradingSignalPredictor
from trading_signal_predictor.features.processor import FeatureProcessor
from trading_signal_predictor.model.trainer import ModelTrainer
from trading_signal_predictor.label_creator import LabelCreator
import joblib

def main():
    # Set up argument parser
    parser = argparse.ArgumentParser(description='Evaluate trained model on new data')
    parser.add_argument('--model-path', type=str, required=True,
                        help='Path to trained model (.joblib file)')
    parser.add_argument('--data-path', type=str, required=True,
                        help='Path to new data file (.parquet)')
    parser.add_argument('--return-target', type=str, default='50pct',
                        help='Return target used in training (e.g. 50pct)')
    parser.add_argument('--time-window', type=int, default=5,
                        help='Time window in minutes used in training')
    parser.add_argument('--strict-time-window', action='store_true',
                        help='Use strict time window when labeling')
    parser.add_argument('--pred-proba', type=float, default=0.5,
                        help='Probability threshold for classification (default: 0.5)')
    
    args = parser.parse_args()

    # Load the trained model
    print(f"Loading model from {args.model_path}")
    model = joblib.load(args.model_path)

    # Initialize components
    feature_processor = FeatureProcessor()
    trainer = ModelTrainer()
    label_creator = LabelCreator()

    # Load new data
    print(f"Loading data from {args.data_path}")
    new_data = pd.read_parquet(args.data_path)

    # Create labels
    print(f"Creating labels for {args.return_target} return in {args.time_window} minutes, with strict time window [{args.strict_time_window}]")
    new_data = label_creator.create_labels(new_data, args.return_target, args.time_window, args.strict_time_window)

    # Prepare features
    X_new = feature_processor._apply_transformations(new_data)
    feature_cols = feature_processor.get_feature_columns()
    X_new = X_new[feature_cols]
    y_new = new_data[f'achieve_{args.return_target}_{args.time_window}m']

    # Evaluate model
    print(f"Evaluating model with probability threshold {args.pred_proba}...")
    results = trainer.evaluate_model(model, X_new, y_new, args.pred_proba)

    # Print results
    print("\nValidation Results:")
    print(f"Average Precision: {results['average_precision']:.3f}")
    print("\nConfusion Matrix:")
    print(results['confusion_matrix'])
    
    # Print key metrics
    print("\nKey Metrics:")
    print(f"Accuracy: {results['accuracy']:.3f}")
    print(f"Precision: {results['precision']:.3f}")
    
    print("\nClassification Report:")
    print(results['classification_report'])
    print("\nTop 10 Important Features:")
    print(pd.DataFrame(results['feature_importance']).head(10))

if __name__ == "__main__":
    main()
