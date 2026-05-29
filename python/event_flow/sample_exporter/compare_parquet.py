import pyarrow.parquet as pq
import pyarrow.dataset as ds
import pandas as pd
import argparse

def compare_parquet_datasets(dir_or_file1, dir_or_file2, compare_schema=True, sort_rows=True):
    try:
        # Read the Parquet files as PyArrow Tables
        ds1 = ds.dataset(dir_or_file1, format="parquet")
        ds2 = ds.dataset(dir_or_file2, format="parquet")

        table1 = ds1.to_table()
        table2 = ds2.to_table()

        # Compare schemas if requested
        if compare_schema:
            schema1 = table1.schema
            schema2 = table2.schema
            
            # Compare field names and types but ignore nullability
            fields1 = [(f.name, f.type) for f in schema1]
            fields2 = [(f.name, f.type) for f in schema2]
            
            if fields1 != fields2:
                print("The schemas are different!")
                print(f"Schema of {dir_or_file1}: {schema1}")
                print(f"Schema of {dir_or_file2}: {schema2}")
                return
            else:
                print("The schemas are identical (ignoring nullability).")
        # Convert PyArrow Tables to Pandas DataFrames
        df1 = table1.to_pandas()
        df2 = table2.to_pandas()

        # Sort rows if requested
        if sort_rows:
            df1 = df1.sort_values(by=df1.columns.tolist()).reset_index(drop=True)
            df2 = df2.sort_values(by=df2.columns.tolist()).reset_index(drop=True)

        # Compare rows and find differences
        if df1.equals(df2):
            print("The two Parquet datasets are identical.")
        else:
            print("The two Parquet datasets are different!")

            # Find rows in df1 not in df2
            diff1 = pd.concat([df1, df2]).drop_duplicates(keep=False)
            print("\nRows in the first dataset but not in the second:")
            print(diff1)

            # Find rows in df2 not in df1
            diff2 = pd.concat([df2, df1]).drop_duplicates(keep=False)
            print("\nRows in the second dataset but not in the first:")
            print(diff2)

    except Exception as e:
        print(f"Error comparing datasets: {e}")

def main():
    # Set up argument parser
    parser = argparse.ArgumentParser(description="Compare two Parquet datasets.")
    parser.add_argument("dir_or_file1", help="Path to the first directory or file")
    parser.add_argument("dir_or_file2", help="Path to the second directory or file")
    parser.add_argument("--no-schema", action="store_true", help="Skip schema comparison")
    parser.add_argument("--no-sort", action="store_true", help="Skip sorting rows for comparison")

    args = parser.parse_args()

    # Call the comparison function with parsed arguments
    compare_parquet_datasets(
        args.dir_or_file1,
        args.dir_or_file2,
        compare_schema=not args.no_schema,
        sort_rows=not args.no_sort,
    )

if __name__ == "__main__":
    main()
