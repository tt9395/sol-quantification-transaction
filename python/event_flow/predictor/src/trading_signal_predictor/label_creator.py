import pandas as pd


class LabelCreator:
    """Handles creation of training labels from raw data"""

    def create_labels(
        self, df: pd.DataFrame, return_target: str, time_window_minutes: int, use_time_window: bool = False 
    ) -> pd.DataFrame:
        """
        Create binary labels based on whether target return was achieved within time window.

        This method creates a new binary label column indicating whether a specified return target
        was achieved within a given time window. The label is True if the return was achieved
        within the window, False otherwise.

        The label column name will be in the format: achieve_{return_target}_{time_window_minutes}m
        For example: achieve_50pct_5m

        Args:
            df: Input DataFrame with raw data. Must contain a column named 'time_to_{return_target}_seconds'
                that specifies how long it took to achieve the target return.
            return_target: Target return threshold (e.g. '50pct' for 50% return)
            time_window_minutes: Time window in minutes to look ahead for target return (e.g., '5m' for 5 minutes or 300 seconds)
            use_time_window: If True, only label positives within time window. If False, label all achieved returns as positive. Defaults to False.

        Returns:
            DataFrame with added binary label column. The new column will be named:
            achieve_{return_target}_{time_window_minutes}m

        Example:
            >>> df = pd.DataFrame({'time_to_50pct_seconds': [120, 400, None]})
            >>> label_creator.create_labels(df, '50pct', 5)
            This will add column 'achieve_50pct_5m' with values [True, False, False]
        """
        print(f"Creating labels for {return_target} within {time_window_minutes}m")

        time_to_return_col = f"time_to_{return_target}_seconds"
        max_return_col = f"max_return_{time_window_minutes}m"
        time_window_seconds = time_window_minutes * 60
        return_target_value = float(return_target.replace("pct", ""))  # Convert "50pct" to 50.0

        # Create label column - True if return achieved within time window (if enabled)
        if use_time_window:
            df[f"achieve_{return_target}_{time_window_minutes}m"] = df[
                max_return_col
            ] >= return_target_value
        else:
            df[f"achieve_{return_target}_{time_window_minutes}m"] = df[
                time_to_return_col
            ].notna()
        
        # Print number of rows where time_to_return is not null
        if time_to_return_col in df.columns:
            n_not_null = df[time_to_return_col].notna().sum()
            print(f"\nNumber of rows with non-null {time_to_return_col}: {n_not_null}")
        
        print(f"Number of rows with positive labels: {df[f'achieve_{return_target}_{time_window_minutes}m'].sum()}")

        # Print label distribution
        label_counts = df[
            f"achieve_{return_target}_{time_window_minutes}m"
        ].value_counts()
        print("\nLabel Distribution:")
        print(
            f"Positive examples: {label_counts.get(True, 0)} ({(label_counts.get(True, 0) / len(df) * 100):.2f}%)"
        )
        print(
            f"Negative examples: {label_counts.get(False, 0)} ({(label_counts.get(False, 0) / len(df) * 100):.2f}%)"
        )

        return df