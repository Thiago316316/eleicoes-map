-- Every Parquet file under data/processed: rows, columns and size.
WITH files AS (
    FROM parquet_file_metadata(getenv('DATA') || '/processed/**/*.parquet')
), cols AS (
    -- parquet_schema has one row per column plus one for the file itself (num_children set).
    SELECT file_name, count(*) FILTER (WHERE num_children IS NULL) AS columns_
    FROM parquet_schema(getenv('DATA') || '/processed/**/*.parquet')
    GROUP BY file_name
)
SELECT replace(f.file_name, getenv('DATA') || '/processed/', '') AS file,
       f.num_rows AS rows_, c.columns_, round(f.file_size_bytes / 1e6, 1) AS mb
FROM files f JOIN cols c USING (file_name)
ORDER BY file;
