-- Every Parquet file under data/processed: rows, columns and size.
WITH parquet_files AS (
    FROM parquet_file_metadata(getenv('DATA') || '/processed/**/*.parquet')
), column_counts AS (
    -- parquet_schema has one row per column plus one for the file itself (num_children set).
    SELECT file_name, count(*) FILTER (WHERE num_children IS NULL) AS column_count
    FROM parquet_schema(getenv('DATA') || '/processed/**/*.parquet')
    GROUP BY file_name
)
SELECT replace(parquet_files.file_name, getenv('DATA') || '/processed/', '') AS file,
       parquet_files.num_rows AS row_count, column_counts.column_count,
       round(parquet_files.file_size_bytes / 1e6, 1) AS megabytes
FROM parquet_files JOIN column_counts USING (file_name)
ORDER BY file;
