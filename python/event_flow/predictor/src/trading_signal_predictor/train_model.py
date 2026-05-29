import argparse
import datetime
import os
import shutil

from trading_signal_predictor.trading_signal_predictor import TradingSignalPredictor


def filter_recent_files(
    data_dir: str,
    test_cutoff: datetime.date = None,  # Accepts date or days offset
    train_window: int = 14,            # Days before test_cutoff
    test_window: int = 1               # Days after test_cutoff
):
    """Return (training_files, test_files) with configurable windows"""
    # Handle cutoff dates using the sample labeler pattern
    today = datetime.date.today()
    
    # Parse test cutoff
    if isinstance(test_cutoff, datetime.date):
        test_end = test_cutoff
    else:
        test_end = today - datetime.timedelta(days=test_window)
    
    # Calculate training window relative to test cutoff
    train_start = test_end - datetime.timedelta(days=train_window)
    
    training_files = []
    test_files = []
    
    for f in os.listdir(data_dir):
        if not f.startswith("token_selections_") or not f.endswith(".fixed.parquet"):
            continue
            
        try:
            # Extract date from filename using existing pattern
            # Matches files like token_selections_2025-02-04.fixed.parquet
            date_str = f.split("_")[2].split(".")[0]
            file_date = datetime.datetime.strptime(date_str, "%Y-%m-%d").date()
        except (IndexError, ValueError):
            continue  # Skip invalid filenames
            
        # Categorize files using inclusive date ranges
        if train_start <= file_date < test_end:
            training_files.append(os.path.join(data_dir, f))
        elif test_end <= file_date < test_end + datetime.timedelta(days=test_window):
            test_files.append(os.path.join(data_dir, f))
            
    return training_files, test_files

def setup_training_directories(
    src_dir: str,
    train_dest: str,
    test_dest: str,
    **filter_kwargs
):
    """Create symlinks with configurable date ranges"""
    os.makedirs(train_dest, exist_ok=True)
    os.makedirs(test_dest, exist_ok=True)
    
    # Clear existing symlinks using pattern from sample_exporter
    for dest in [train_dest, test_dest]:
        for f in os.listdir(dest):
            if f.startswith("token_selections_") and f.endswith(".parquet"):
                os.remove(os.path.join(dest, f))
    
    # Get and link files
    train_files, test_files = filter_recent_files(src_dir, **filter_kwargs)
    
    for f in train_files:
        os.symlink(f, os.path.join(train_dest, os.path.basename(f)))
    for f in test_files:
        os.symlink(f, os.path.join(test_dest, os.path.basename(f)))

def main():
    parser = argparse.ArgumentParser(description='Periodic model trainer')
    parser.add_argument('--data-dir', type=str, required=True,
                      help='Root directory containing historical parquet files')
    parser.add_argument('--train-config', type=str, default='train_config.yaml',
                      help='Path to training config file')
    parser.add_argument('--output-dir', type=str, default='outputs',
                      help='Base directory for model outputs (default: outputs)')
    parser.add_argument('--test-cutoff-date', type=str,
                      help='Fixed test cutoff date (YYYY-MM-DD)')
    parser.add_argument('--test-window-days', type=int, default=1,
                      help='Days after cutoff to include in test set')
    parser.add_argument('--train-window-days', type=int, default=14,
                      help='Days before cutoff to include in training')
    parser.add_argument('--min-precision', type=float, default=0.5,
                      help='Minimum required precision for threshold selection (0.0-1.0)')
    parser.add_argument('--min-recall', type=float, default=0.05,
                      help='Minimum required recall for threshold selection (0.0-1.0)')
    args = parser.parse_args()

    # Calculate actual test cutoff used
    if args.test_cutoff_date:
        test_cutoff_str = args.test_cutoff_date.replace("-", "")
    else:
        test_cutoff = datetime.date.today() - datetime.timedelta(days=args.test_window_days)
        test_cutoff_str = test_cutoff.strftime("%Y%m%d")
    
    # Create descriptive directory name using existing pattern from model outputs
    config_str = f"{test_cutoff_str}_train{args.train_window_days}d_test{args.test_window_days}d"
    output_dir = os.path.join(
        args.output_dir,
        config_str,
        datetime.datetime.now().strftime("%Y%m%d_%H%M%S")  # Keep timestamp for multiple runs
    )
    os.makedirs(output_dir, exist_ok=True)

    # Set up training data with recent files
    temp_train_dir = f"/tmp/pumpfun_train_{output_dir}"
    temp_test_dir = f"/tmp/pumpfun_test_{output_dir}"
    setup_training_directories(
        args.data_dir,
        temp_train_dir,
        temp_test_dir,
        test_cutoff=args.test_cutoff_date,
        train_window=args.train_window_days,
        test_window=args.test_window_days
    )
    
    # Initialize and run predictor
    predictor = TradingSignalPredictor(
        train_data_dir=temp_train_dir,
        test_data_dir=temp_test_dir,
        train_config_file=args.train_config,
        output_dir=output_dir,
        min_precision=args.min_precision,
        min_recall=args.min_recall
    )
    
    experiments = [
        ('50pct', 5),
        # Add other experiment configurations
    ]
    
    for return_target, time_window in experiments:
        predictor.run_experiment(return_target, time_window)
    
    # Cleanup temporary files
    # shutil.rmtree(temp_train_dir)
    # shutil.rmtree(temp_test_dir)

if __name__ == "__main__":
    main()
