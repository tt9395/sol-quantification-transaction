from .trading_signal_predictor import TradingSignalPredictor

def main():
    """Entry point for the application."""
    import argparse
    parser = argparse.ArgumentParser(description='Train trading signal prediction model')
    parser.add_argument('--train-data-dir', type=str, required=True, 
                       help='Directory containing training parquet files')
    parser.add_argument('--train-config-file', type=str, default='train_config.yaml',
                       help='Config file containing training parameters')
    parser.add_argument('--test-data-dir', type=str, default=None,
                       help='Directory containing test parquet files (optional)')
    parser.add_argument('--output-dir', type=str, default='outputs', help='Directory for output files')
    args = parser.parse_args()

    predictor = TradingSignalPredictor(
        train_data_dir=args.train_data_dir,
        train_config_file=args.train_config_file,
        test_data_dir=args.test_data_dir,
        output_dir=args.output_dir
    )
    
    experiments = [
        ('50pct', 5),
        # Add other experiments as needed
    ]
    
    results = {}
    for return_target, time_window in experiments:
        model, experiment_results = predictor.run_experiment(return_target, time_window)
        results[(return_target, time_window)] = {
            'model': model,
            'results': experiment_results
        }
    
    # Print summary comparison
    print("\n" + "="*80)
    print("Summary Comparison Across Experiments")
    print("="*80)
    for (return_target, time_window), exp_results in results.items():
        r = exp_results['results']
        print(f"\n{return_target} in {time_window}m:")
        print(f"- Validation Average Precision: {r['val_results']['avg_precision']:.3f}")
        if r['test_results']:
            print(f"- Test Average Precision: {r['test_results']['avg_precision']:.3f}")
        print(f"- Best F1 Score: {r['val_results']['best_f1']:.3f}")
        print(f"- Recall@0.8: {next((m['recall'] for m in r['val_results']['threshold_metrics'] if m['target_precision'] == 0.8), 'N/A')}")
