import pandas as pd
import os
from datetime import datetime
from pathlib import Path
from typing import List, Dict, Any, Optional
import logging
from datetime import datetime, timezone

logging.basicConfig(
    level=logging.INFO, format="%(asctime)s - %(levelname)s - %(message)s"
)
logger = logging.getLogger(__name__)


class BatchParquetWriter:
    def __init__(
        self,
        output_dir: str = "parquet_output",
        file_prefix: str = "batch",
        max_batch_size: int = 10000,
        compression: str = "snappy",
        timestamp_column: str = "timestamp",
        timestamp_format: Optional[str] = None,
    ):
        """
        Initialize the BatchParquetWriter with daily partitioning.

        Args:
            output_dir: Base directory where Parquet files will be saved
            file_prefix: Prefix for Parquet files
            max_batch_size: Maximum number of rows per Parquet file
            compression: Compression codec for Parquet files ('snappy', 'gzip', etc.)
            timestamp_column: Name of the column containing timestamps
            timestamp_format: Optional format string for parsing timestamps (if they're strings)
        """
        self.output_dir = output_dir
        self.file_prefix = file_prefix
        self.max_batch_size = max_batch_size
        self.compression = compression
        self.timestamp_column = timestamp_column
        self.timestamp_format = timestamp_format
        self.current_batch: List[Dict[str, Any]] = []

        # Create base output directory
        Path(output_dir).mkdir(parents=True, exist_ok=True)
        logger.info(
            f"Initialized BatchParquetWriter. Base output directory: {output_dir}"
        )

    def _parse_timestamp(self, ts_value: Any) -> datetime:
        """
        Parse timestamp value to datetime object.
        """
        if isinstance(ts_value, datetime):
            return ts_value
        elif isinstance(ts_value, str):
            if self.timestamp_format:
                return datetime.strptime(ts_value, self.timestamp_format)
            else:
                # Try common formats
                for fmt in [
                    "%Y-%m-%d %H:%M:%S",
                    "%Y-%m-%dT%H:%M:%S",
                    "%Y-%m-%dT%H:%M:%S.%f",
                    "%Y-%m-%dT%H:%M:%S.%fZ",
                    "%Y-%m-%d",
                ]:
                    try:
                        return datetime.strptime(ts_value, fmt)
                    except ValueError:
                        continue
                raise ValueError(f"Could not parse timestamp: {ts_value}")
        elif isinstance(ts_value, (int, float)):
            # Assume unix timestamp
            return datetime.fromtimestamp(ts_value, timezone.utc)
        else:
            raise ValueError(f"Unsupported timestamp type: {type(ts_value)}")

    def _get_partition_path(self, df: pd.DataFrame) -> Dict[datetime, pd.DataFrame]:
        """
        Group DataFrame by date partition.
        """
        # Convert timestamp column to datetime if it's not already
        if not pd.api.types.is_datetime64_any_dtype(df[self.timestamp_column]):
            df[self.timestamp_column] = df[self.timestamp_column].apply(
                self._parse_timestamp
            )

        # Group by date
        grouped = dict(tuple(df.groupby(df[self.timestamp_column].dt.date)))
        return grouped

    def add_data_row(self, data_row: Dict[str, Any]) -> dict:
        """
        Add a single data row to the current batch.
        """
        return self.add_batch([data_row])

    def add_batch(self, data_rows: List[Dict[str, Any]]) -> dict:
        """
        Add a batch of data rows and write to Parquet if batch size exceeded.
        """
        try:
            metrics = {
                "rows_processed": 0,
                "files_written": 0,
                "rows_written": 0,
                "partitions_written": set(),
            }

            # Add rows to current batch
            self.current_batch.extend(data_rows)
            metrics["rows_processed"] = len(data_rows)

            # Write to Parquet if max batch size reached
            if len(self.current_batch) >= self.max_batch_size:
                written_metrics = self._write_batch()
                metrics.update(
                    {
                        "files_written": written_metrics["files_written"],
                        "rows_written": written_metrics["rows_written"],
                        "partitions_written": written_metrics["partitions_written"],
                    }
                )

            return {
                "success": True,
                "partitions_written": list(metrics["partitions_written"]),
                **{k: v for k, v in metrics.items() if k != "partitions_written"},
            }

        except Exception as e:
            logger.error(f"Error processing batch: {e}")
            return {"success": False, "error": str(e), **metrics}

    def _write_batch(self) -> dict:
        """
        Write the current batch to Parquet files, partitioned by date.
        """
        if not self.current_batch:
            return {"files_written": 0, "rows_written": 0, "partitions_written": set()}

        metrics = {"files_written": 0, "rows_written": 0, "partitions_written": set()}

        try:
            # Convert batch to DataFrame
            df = pd.DataFrame(self.current_batch)

            # Group by date partition
            partitioned_data = self._get_partition_path(df)

            # Write each partition
            for date, partition_df in partitioned_data.items():
                # Create partition directory
                partition_path = os.path.join(
                    self.output_dir, f"{date.strftime('%Y-%m-%d')}"
                )
                Path(partition_path).mkdir(parents=True, exist_ok=True)

                # Generate filename with timestamp
                timestamp = datetime.now().strftime("%Y%m%d_%H%M%S")
                filename = f"{self.file_prefix}_{timestamp}.parquet"
                filepath = os.path.join(partition_path, filename)

                # Write to Parquet
                partition_df.to_parquet(
                    filepath, compression=self.compression, index=False
                )

                metrics["files_written"] += 1
                metrics["rows_written"] += len(partition_df)
                metrics["partitions_written"].add(date.strftime("%Y-%m-%d"))

                logger.info(
                    f"Wrote {len(partition_df)} rows to partition {date.strftime('%Y-%m-%d')}"
                )

            # Clear the current batch
            self.current_batch = []

            return metrics

        except Exception as e:
            logger.error(f"Error writing batch to Parquet: {e}")
            raise

    def flush(self) -> dict:
        """
        Force write any remaining data in the current batch.
        """
        try:
            metrics = self._write_batch()
            return {
                "success": True,
                **metrics,
                "partitions_written": list(metrics["partitions_written"]),
            }
        except Exception as e:
            return {
                "success": False,
                "error": str(e),
                "files_written": 0,
                "rows_written": 0,
                "partitions_written": [],
            }


# Example usage
def example_usage():
    # Initialize writer
    writer = BatchParquetWriter(
        output_dir="trade_event",
        file_prefix="trade_event",
        max_batch_size=5000,
        timestamp_column="event_time",
    )

    # Example batch of data with different dates
    sample_batch = [
        {
            "id": i,
            "value": i * 100,
            "event_time": (datetime.now().replace(day=1 + (i % 3))).isoformat(),
            "category": f"cat_{i % 3}",
        }
        for i in range(1000)
    ]

    # Process the batch
    result = writer.add_batch(sample_batch)
    print(f"Batch processing result: {result}")

    # Flush any remaining data
    flush_result = writer.flush()
    print(f"Flush result: {flush_result}")


if __name__ == "__main__":
    example_usage()
