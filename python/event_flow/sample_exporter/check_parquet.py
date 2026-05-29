import pandas as pd
import argparse

def main():
    # Set up argument parser
    parser = argparse.ArgumentParser(description='Inspect a parquet file or directory of parquet files')
    parser.add_argument('file_path_or_dir', help='Path to the parquet file or directory to the list of parquet files to inspect')
    args = parser.parse_args()

    # Read the parquet file
    df = pd.read_parquet(args.file_path_or_dir)

    def print_row(row):
        print("\nRow Details:")
        for field, value in row.items():
            print(f"{field}: {value}")
        print("-" * 40)

    # View the first few records (default is 5)
    print("\nFirst few records:")
    for idx, row in df.head().iterrows():
        print_row(row)

    # View the last few records (default is 5)
    print("\nLast few records:")
    for idx, row in df.tail().iterrows():
        print_row(row)

    # To see a specific number of records, e.g., 3:
    print("\nFirst 3 records:")
    for idx, row in df.head(3).iterrows():
        print_row(row)
        
    print("\nLast 3 records:")
    for idx, row in df.tail(3).iterrows():
        print_row(row)

    # To get basic information about the dataframe
    print("\nDataframe info:")
    print(df.info())

if __name__ == '__main__':
    main()
