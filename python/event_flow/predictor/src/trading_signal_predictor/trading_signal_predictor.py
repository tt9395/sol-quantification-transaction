import pandas as pd
import numpy as np
import matplotlib.pyplot as plt
import os
import yaml
from glob import glob
from sklearn.model_selection import train_test_split
from datetime import datetime
from .model.trainer import ModelTrainer
from .features.processor import FeatureProcessor
from .label_creator import LabelCreator
from sklearn.metrics import (
    precision_recall_curve, average_precision_score,
    confusion_matrix, classification_report
)

class TradingSignalPredictor:
    def __init__(
        self,
        train_data_dir,
        train_config_file="train_config.yaml",
        output_dir="outputs",
        test_data_dir=None,
        min_precision=0.5,
        min_recall=0.05
    ):
        self.train_data_dir = train_data_dir
        self.train_config_file = train_config_file
        self.test_data_dir = test_data_dir
        self.output_dir = output_dir
        self.timestamp = datetime.now().strftime("%Y%m%d_%H%M%S")
        os.makedirs(output_dir, exist_ok=True)
        self.feature_processor = FeatureProcessor()
        self.model_trainer = ModelTrainer(output_dir, min_precision, min_recall)

    def load_data(self, data_dir):
        """Load data from specified directory"""
        files = glob(f"{data_dir}/token_selections_*.parquet")
        if not files:
            raise ValueError(f"No parquet files found in directory: {data_dir}")
            
        print(f"Found files: {files}")
        
        dfs = []
        total_records = 0
        for file in files:
            try:
                df = pd.read_parquet(file)
                total_records += len(df)
                dfs.append(df)
                print(f"Loaded {file}: {len(df)} records")
            except Exception as e:
                print(f"Error loading {file}: {str(e)}")
        
        if not dfs:
            raise ValueError("No data loaded from any parquet files")
            
        combined_df = pd.concat(dfs, ignore_index=True)
        print(f"Loaded {len(files)} files with {total_records} total records")
        return combined_df
    
    def create_labels(self, df, return_target, time_window_minutes, use_time_window, dataset_name=""):
        """Create labels using LabelCreator"""
        label_creator = LabelCreator()
        if dataset_name:
            print(f"\nLabel Distribution for {dataset_name} Dataset:")
        return label_creator.create_labels(df, return_target, time_window_minutes, use_time_window)
    
    def prepare_features(self, df):
        """Prepare features using FeatureProcessor"""
        return self.feature_processor._apply_transformations(df)
    
    def analyze_threshold_metrics(self, precisions, recalls, thresholds):
        """Analyze precision-recall trade-offs at different thresholds"""
        # Calculate F1 scores for each threshold
        f1_scores = 2 * (precisions[:-1] * recalls[:-1]) / (precisions[:-1] + recalls[:-1] + 1e-10)
        
        # Find optimal threshold based on F1 score
        best_f1_idx = np.argmax(f1_scores)
        best_threshold = thresholds[best_f1_idx]
        best_f1 = f1_scores[best_f1_idx]
    
        # Get metrics at different precision levels
        metrics = []
        for target_precision in np.arange(0.4, 0.7, 0.02):
            # [0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9]:
            # Find all points where precision >= target
            # Only look at points that have corresponding thresholds
            valid_idx = np.where(precisions[:-1] >= target_precision)[0]
            
            if len(valid_idx) > 0:
                # Among these points, find the one with highest recall
                best_idx = valid_idx[np.argmax(recalls[valid_idx])]
                
                metrics.append({
                    'target_precision': target_precision,
                    'achieved_precision': precisions[best_idx],
                    'recall': recalls[best_idx],
                    'threshold': thresholds[best_idx],
                    'f1': f1_scores[best_idx]
                })
            else:
                # If no points achieve this precision level
                metrics.append({
                    'target_precision': target_precision,
                    'achieved_precision': 0,
                    'recall': 0,
                    'threshold': None,
                    'f1': 0
                })
        
        return metrics, best_threshold, best_f1    

    def evaluate_model(self, model, X_test, y_test, return_target, time_window, pred_proba=0.5):
        """Evaluate model using ModelTrainer and add experiment-specific analysis"""
        # Get metrics from ModelTrainer
        metrics = self.model_trainer.evaluate_model(model, X_test, y_test, pred_proba)
        
        # Get prediction probabilities for our analysis
        y_pred_proba = model.predict_proba(X_test)[:, 1]
        precisions, recalls, thresholds = precision_recall_curve(y_test, y_pred_proba)
        
        # Analyze metrics at different thresholds
        threshold_metrics, best_threshold, best_f1 = self.analyze_threshold_metrics(
            precisions, recalls, thresholds
        )
        
        # Plot and save precision-recall curve
        plt.figure(figsize=(10, 6))
        plt.plot(recalls, precisions, label=f'AP={metrics["average_precision"]:.3f}', color="magenta")
        plt.xlabel('Recall')
        plt.ylabel('Precision')
        plt.title(f'Precision-Recall Curve ({return_target} in {time_window}m)')
        plt.legend()
        plt.grid(True)
        
        # Save plot
        plot_filename = f"pr_curve_{return_target}_{time_window}m_{self.timestamp}.png"
        plt.savefig(os.path.join(self.output_dir, plot_filename))
        plt.close()
        
        # Convert numpy types to native Python types for JSON serialization
        def convert_numpy_types(obj):
            if isinstance(obj, (np.float32, np.float64)):
                return float(obj)
            elif isinstance(obj, np.integer):
                return int(obj)
            elif isinstance(obj, np.ndarray):
                return obj.tolist()
            elif isinstance(obj, dict):
                return {k: convert_numpy_types(v) for k, v in obj.items()}
            elif isinstance(obj, (list, tuple)):
                return [convert_numpy_types(x) for x in obj]
            return obj

        return convert_numpy_types({
            'threshold_metrics': threshold_metrics,
            'best_threshold': best_threshold,
            'best_f1': best_f1,
            'avg_precision': metrics['average_precision'],
            'confusion_matrix': metrics['confusion_matrix'],
            'feature_importance': pd.DataFrame(metrics['feature_importance']).head(10).to_dict(),
            'classification_report': metrics['classification_report'],
            'accuracy': metrics['accuracy'],
            'precision': metrics['precision'],
            'recall': metrics['recall'],
            'probability_threshold': metrics['probability_threshold']  # Pass through the threshold
        })

    def print_analysis_results(self, results, return_target, time_window):
        print(f"\n{'='*80}")
        print(f"Analysis Results for {return_target} return in {time_window} minutes")
        print(f"Probability Threshold: {results['probability_threshold']}")
        print(f"{'='*80}")
        
        print("\nPrecision-Recall Trade-offs:")
        print(f"Average Precision Score: {results['avg_precision']:.3f}")
        print(f"Best F1 Score: {results['best_f1']:.3f} at threshold {results['best_threshold']:.3f}")
        
        print("\nMetrics at Different Precision Targets:")
        for metric in results['threshold_metrics']:
            print(f"\nTarget Precision: {metric['target_precision']:.2f}")
            print(f"- Achieved Precision: {metric['achieved_precision']:.3f}")
            print(f"- Recall: {metric['recall']:.3f}")
            print(f"- F1 Score: {metric['f1']:.3f}")
            if metric['threshold'] is not None:
                print(f"- Threshold: {metric['threshold']:.3f}")
            else:
                print("- Threshold: None (no valid threshold found)")
        
        print("\nConfusion Matrix:")
        for label, value in results['confusion_matrix'].items():
            print(f"{label}: {value}")
        
        print("\nKey Metrics:")
        print(f"Accuracy: {results['accuracy']:.3f}")
        print(f"Precision: {results['precision']:.3f}")
        
        print("\nClassification Report:")
        print(results['classification_report'])
        
        print("\nTop 10 Important Features:")
        print(results['feature_importance'])
        
        print("\nSaved precision-recall curve to:", 
              f"pr_curve_{return_target}_{time_window}m_{self.timestamp}.png")

    def evaluate_training_set(self, model, X_train, y_train, return_target, time_window):
        """Evaluate and plot precision-recall curve for the training dataset"""
        # Get prediction probabilities
        y_pred_proba = model.predict_proba(X_train)[:, 1]
        precisions, recalls, thresholds = precision_recall_curve(y_train, y_pred_proba)
        
        # Plot and save precision-recall curve
        plt.figure(figsize=(10, 6))
        plt.plot(recalls, precisions, label=f'AP={average_precision_score(y_train, y_pred_proba):.3f}', color="cyan")
        plt.xlabel('Recall')
        plt.ylabel('Precision')
        plt.title(f'Training Set Precision-Recall Curve ({return_target} in {time_window}m)')
        plt.legend()
        plt.grid(True)
        
        # Save plot with a unique filename
        plot_filename = f"pr_curve_train_{return_target}_{time_window}m_{self.timestamp}.png"
        plt.savefig(os.path.join(self.output_dir, plot_filename))
        plt.close()
        
        print(f"\nSaved training set precision-recall curve to: {plot_filename}")

    
    def plot_train_and_test_pr_curve(self, model, X_train, X_test, y_train, y_test, return_target, time_window):
        # Get prediction probabilities
        y_pred_proba = model.predict_proba(X_train)[:, 1]
        y_test_proba = model.predict_proba(X_test)[:, 1]

        precision_train, recall_train, _ = precision_recall_curve(y_train, y_pred_proba)
        precision_test, recall_test, _ = precision_recall_curve(y_test, y_test_proba)
        
        # Step 5: Compute average precision scores
        ap_train = average_precision_score(y_train, y_pred_proba)
        ap_test = average_precision_score(y_test, y_test_proba)
        
        # Step 6: Plot the precision-recall curves
        plt.figure(figsize=(10, 6))
        plt.plot(recall_train, precision_train, label=f"Train (AP = {ap_train:.2f})", color="cyan")
        plt.plot(recall_test, precision_test, label=f"Test (AP = {ap_test:.2f})", color="magenta")
        
        # Add labels, legend, and grid
        plt.xlabel("Recall")
        plt.ylabel("Precision")
        plt.title("Precision-Recall Curve")
        plt.legend(loc="best")
        plt.grid(True)

        # Save plot
        plot_filename = f"consolidated_pr_curve_{return_target}_{time_window}m_{self.timestamp}.png"
        plt.savefig(os.path.join(self.output_dir, plot_filename))
        plt.close()
 

    def run_experiment(self, return_target, time_window_minutes):
        """Run a training experiment for predicting trading signals.

        The method expects a YAML config file (train_config_file) with either of these structures:

        For single model training:
        ```yaml
        params:
          n_estimators: 100  # Number of trees in XGBoost model
          max_depth: 5      # Maximum depth of trees
          # Other XGBoost parameters...
        ```

        For grid search training:
        ```yaml
        param_grid:
          n_estimators: [50, 100, 200]  # Grid of n_estimators to search
          max_depth: [3, 5, 7]          # Grid of max_depth to search
          # Other parameter grids...
        ```

        If no config file is found or if it's missing both params and param_grid,
        defaults to:
        ```yaml
        params:
          n_estimators: 100
          max_depth: 5
        ```

        Args:
            return_target (str): Target return threshold (e.g. '50pct', '2x')
            time_window_minutes (int): Time window in minutes to achieve target return

        Returns:
            tuple: (trained_model, results_dict) where results_dict contains:
                - val_results: Validation set evaluation metrics
                - test_results: Test set evaluation metrics (None if no test set)
        """
        train_grid_search = False
        resampling = False
        params = {}
        
        # Load trainer config
        if os.path.exists(self.train_config_file):
            with open(self.train_config_file, 'r') as file:
                config = yaml.safe_load(file)

            if 'params' in config:
                params = config['params']
            elif 'param_grid' in config:
                params = config['param_grid']
                train_grid_search = True
            else:
                print("No params or param_grid found in config file - using default params")
        else:
            print(f"No config file found at {self.train_config_file} - using default params")

        # Check target_positive_ration
        target_positive_ratio = params.get('target_positive_ratio', None)
        if target_positive_ratio:
            resampling = True

        use_time_window = params.get('use_time_window', False)
        
        # Load and prepare training data
        train_df = self.load_data(self.train_data_dir)
        train_df = self.create_labels(train_df, return_target, time_window_minutes, use_time_window, "Training")
        train_df = self.prepare_features(train_df)
        
        # Split training data into train and validation sets
        feature_cols = self.feature_processor.get_feature_columns()
        X = train_df[feature_cols]
        y = train_df[f'achieve_{return_target}_{time_window_minutes}m']
        
        X_train, X_val, y_train, y_val = train_test_split(
            X, y, test_size=0.2, random_state=42, stratify=y
        )
        
        # Print split label distributions
        print("\nTraining Split Label Distribution:")
        print(f"Positive examples: {y_train.sum()} ({(y_train.mean() * 100):.2f}%)")
        print(f"Negative examples: {len(y_train) - y_train.sum()} ({(100 - y_train.mean() * 100):.2f}%)")
        
        print("\nValidation Split Label Distribution:")
        print(f"Positive examples: {y_val.sum()} ({(y_val.mean() * 100):.2f}%)")
        print(f"Negative examples: {len(y_val) - y_val.sum()} ({(100 - y_val.mean() * 100):.2f}%)")
        
        print(f"\nTraining model for {return_target} return in {time_window_minutes} minutes")
        print(f"Training set size: {len(X_train)}")
        print(f"Validation set size: {len(X_val)}")
        
        # Train model with validation set for early stopping
        if train_grid_search:
            print("Using grid search")
            model = self.model_trainer.train_model_grid(X_train, y_train, params, X_val, y_val)
        else:
            print("Using single model")
            if resampling:
                model = self.model_trainer.train_model_with_resampling(X_train, y_train, target_positive_ratio, params, X_val, y_val)
            else:
                model = self.model_trainer.train_model(X_train, y_train, params, X_val, y_val)
        
        # Evaluate on training set
        self.evaluate_training_set(model, X_train, y_train, return_target, time_window_minutes)
        
        # Evaluate on validation set
        val_results = self.evaluate_model(model, X_val, y_val, return_target, time_window_minutes)
        print("\nValidation Set Results:")
        self.print_analysis_results(val_results, return_target, time_window_minutes)
        
        # Evaluate on test set if provided
        if self.test_data_dir:
            test_df = self.load_data(self.test_data_dir)
            test_df = self.create_labels(test_df, return_target, time_window_minutes, use_time_window, "Test")
            test_df = self.prepare_features(test_df)
            
            X_test = test_df[feature_cols]
            y_test = test_df[f'achieve_{return_target}_{time_window_minutes}m']
            
            test_results = self.evaluate_model(model, X_test, y_test, return_target, time_window_minutes)
            print("\nTest Set Results:")
            self.print_analysis_results(test_results, return_target, time_window_minutes)

            self.plot_train_and_test_pr_curve(model, X_train, X_test, y_train, y_test, return_target, time_window_minutes)
        else:
            test_results = None
            print("\nNo test data directory provided - skipping test evaluation")
        
        # Export model
        experiment_name = f"{return_target}_{time_window_minutes}m"
        self.model_trainer.export_model(model, test_results or val_results, experiment_name)
        
        threshold_info = self.model_trainer.select_threshold(test_results or val_results)
        
        results = {
            'val_results': val_results,
            'test_results': test_results if test_results else None,
            'recommended_threshold': threshold_info
        }
        
        return model, results