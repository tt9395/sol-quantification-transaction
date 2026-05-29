from pydantic import BaseModel, field_validator
import numpy as np
import pandas as pd
from typing import List, Optional
from datetime import datetime

class FeatureInput(BaseModel):
    """Input schema for raw features"""
    early_buy_ratio: float
    early_buy_total: float 
    observation_buy_total: float
    early_sell_total: float
    observation_sell_total: float
    num_holders: int
    price: float
    early_window_seconds: float
    observation_window_seconds: float
    pattern_detection_time: datetime
    analysis_completion_time: datetime
    signal_generation_time: datetime

    @field_validator('early_buy_total', 'observation_buy_total', 
                    'early_sell_total', 'observation_sell_total',
                    'num_holders', 'price', 'early_window_seconds',
                    'observation_window_seconds')
    def check_non_negative(cls, value, info):
        """Ensure all numeric values are non-negative"""
        if value < 0:
            raise ValueError(f'{info.field_name} must be non-negative')
        return value

class FeatureProcessor:
    """Process raw features into model-ready features"""

    def __init__(self):
        # Define base feature columns
        self.base_columns = [
            'early_buy_ratio', 'early_buy_total', 'observation_buy_total',
            'early_sell_total', 'observation_sell_total', 'num_holders',
            'price', 'early_window_seconds', 'observation_window_seconds',
            'pattern_detection_time', 'analysis_completion_time', 'signal_generation_time'
        ]

        # Define columns that need log transformation
        self.log_columns = [
            'early_buy_total', 'observation_buy_total',
            'early_sell_total', 'observation_sell_total', 'price'
        ]

    def process_single(self, input_data: FeatureInput) -> pd.DataFrame:
        """Process a single input record"""
        # Convert to dict and create DataFrame
        data = input_data.model_dump()
        df = pd.DataFrame([data])

        # Apply transformations
        return self._apply_transformations(df)

    def process_batch(self, input_data: List[FeatureInput]) -> pd.DataFrame:
        """Process multiple input records"""
        # Convert to list of dicts and create DataFrame
        data = [item.dict() for item in input_data]
        df = pd.DataFrame(data)

        # Apply transformations
        return self._apply_transformations(df)

    def _apply_transformations(self, df: pd.DataFrame) -> pd.DataFrame:
        """Apply feature transformations to DataFrame"""
        # Apply log transformations
        for col in self.log_columns:
            df[f'{col}_log'] = np.log1p(df[col])

        # Calculate ratios
        df['buy_sell_ratio'] = (df['observation_buy_total'] + 1) / (df['observation_sell_total'] + 1)
        df['buy_sell_ratio_log'] = np.log1p(df['buy_sell_ratio'])
        
        # Calculate latencies
        df['pattern_to_signal_latency'] = (df['signal_generation_time'] - df['pattern_detection_time']).dt.total_seconds()
        df['analysis_to_signal_latency'] = (df['signal_generation_time'] - df['analysis_completion_time']).dt.total_seconds()

        # Calculate hour of the day and day of the week
        df['hour_of_day'] = df['signal_generation_time'].dt.hour
        df['day_of_week'] = df['signal_generation_time'].dt.dayofweek
        
        # Drop columns
        df.drop(columns=['pattern_detection_time', 'analysis_completion_time', 'signal_generation_time'], inplace=True)

        return df

    def get_feature_columns(self) -> List[str]:
        """Get list of all feature columns including transformed ones"""
        # Exclude time columns from base features
        base_features = [
            col for col in self.base_columns
            if col not in ['pattern_detection_time', 'analysis_completion_time', 'signal_generation_time']
        ]

        return base_features + [
            f'{col}_log' for col in self.log_columns
        ] + ['buy_sell_ratio', 'buy_sell_ratio_log',
            'pattern_to_signal_latency', 'analysis_to_signal_latency',
            'hour_of_day', 'day_of_week']
