//! A Parquet file writer for any serde struct, one row at a time.
//!
//! In step 5 we built each Arrow column by hand (one array per field; see that
//! commit to understand what happens underneath). That doesn't scale to more
//! tables, or to files too big to hold in memory. Here:
//! - the **schema** (column names and types) is worked out from the struct
//!   itself by `serde_arrow`: a `u64` field becomes a UInt64 column, an
//!   `Option<String>` a nullable text column, and so on;
//! - rows are added with [`ParquetSink::push`] and written in batches of
//!   [`BATCH_ROWS`], so memory stays flat even for 6.7 million rows;
//! - the file is written to `<dest>.part` and renamed on [`ParquetSink::finish`],
//!   through `safe_fs` like every other write.

use std::fs::File;
use std::io::BufWriter;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use arrow_schema::{FieldRef, Schema};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_arrow::ArrayBuilder;
use serde_arrow::schema::{SchemaLike, TracingOptions};

use files::safe_fs;

use crate::Table;

/// Rows per batch (and per Parquet row group). Big enough to compress well,
/// small enough to keep memory low.
pub const BATCH_ROWS: usize = 100_000;

pub struct ParquetSink<T> {
    root: PathBuf,
    dest: PathBuf,
    part: PathBuf,
    writer: ArrowWriter<BufWriter<File>>,
    builder: ArrayBuilder,
    batch_rows: usize,
    pending: usize,
    written: usize,
    _row: PhantomData<fn(&T)>,
}

impl<T: Serialize + DeserializeOwned> ParquetSink<T> {
    /// Starts writing the file of table `T` for `year` (see [`crate::path`]).
    pub fn for_table(root: &Path, year: u16) -> Result<Self>
    where
        T: Table,
    {
        Self::create(root, &crate::path::<T>(root, year))
    }

    /// Starts writing `dest` (below the data folder `root`).
    pub fn create(root: &Path, dest: &Path) -> Result<Self> {
        Self::with_batch_rows(root, dest, BATCH_ROWS)
    }

    fn with_batch_rows(root: &Path, dest: &Path, batch_rows: usize) -> Result<Self> {
        let options = TracingOptions::default()
            // Plain `Utf8` text columns, like the step 5 tables.
            .strings_as_large_utf8(false)
            // Enums like `Source::Link` are stored as the text "link".
            .enums_without_data_as_strings(true);
        let fields = Vec::<FieldRef>::from_type::<T>(options)
            .context("working out the Parquet schema from the struct")?;

        if let Some(parent) = dest.parent() {
            safe_fs::create_dir_all(root, parent)?;
        }
        let part = safe_fs::part_path(dest);
        let out = safe_fs::create_fresh(root, &part)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            // One row group per batch. The default (~1M rows) made the writer
            // hold 10 of our batches in memory before writing them out.
            .set_max_row_group_row_count(Some(batch_rows))
            .build();
        let writer = ArrowWriter::try_new(out, Arc::new(Schema::new(fields.clone())), Some(props))?;

        Ok(Self {
            root: root.to_owned(),
            dest: dest.to_owned(),
            part,
            writer,
            builder: ArrayBuilder::from_arrow(&fields)?,
            batch_rows,
            pending: 0,
            written: 0,
            _row: PhantomData,
        })
    }

    /// Adds one row. Every `BATCH_ROWS` rows, a batch is written to the file.
    pub fn push(&mut self, row: &T) -> Result<()> {
        self.builder.push(row)?;
        self.pending += 1;
        if self.pending >= self.batch_rows {
            self.flush()?;
        }
        Ok(())
    }

    /// Writes the rows collected so far as one batch (one Parquet row group).
    fn flush(&mut self) -> Result<()> {
        if self.pending == 0 {
            return Ok(());
        }
        // `to_record_batch` takes the collected rows out of the builder,
        // leaving it empty for the next batch.
        let batch = self.builder.to_record_batch()?;
        self.writer
            .write(&batch)
            .with_context(|| format!("writing {}", self.part.display()))?;
        self.written += self.pending;
        self.pending = 0;
        Ok(())
    }

    /// Writes the last batch and the Parquet footer, then renames the file into
    /// place. Returns the number of rows written. If `finish` is never called
    /// (an error earlier), only the `.part` file is left: the old file stays.
    pub fn finish(mut self) -> Result<usize> {
        self.flush()?;
        let out = self
            .writer
            .into_inner()
            .with_context(|| format!("finishing {}", self.part.display()))?;
        safe_fs::commit(&self.root, out, &self.part, &self.dest)?;
        println!("wrote {} ({} rows)", self.dest.display(), self.written);
        Ok(self.written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::{Array, StringArray, UInt64Array};
    use arrow_schema::DataType;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize)]
    struct Row {
        id: u64,
        name: Option<String>,
    }

    #[test]
    fn writes_several_batches_and_nulls() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let dest = root.join("out/t.parquet");

        // Batches of 2 rows, 5 rows: three batches, the last one partial.
        let mut sink = ParquetSink::<Row>::with_batch_rows(&root, &dest, 2).unwrap();
        for id in 0..5 {
            let name = (id % 2 == 0).then(|| format!("n{id}"));
            sink.push(&Row { id, name }).unwrap();
        }
        assert_eq!(sink.finish().unwrap(), 5);
        assert!(!safe_fs::part_path(&dest).exists());

        let file = std::fs::File::open(&dest).unwrap();
        let builder = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
        let schema = builder.schema().clone();
        assert_eq!(schema.field(0).data_type(), &DataType::UInt64);
        assert_eq!(schema.field(1).data_type(), &DataType::Utf8);
        assert!(schema.field(1).is_nullable());

        let batches: Vec<_> = builder.build().unwrap().map(Result::unwrap).collect();
        let ids: Vec<u64> = batches
            .iter()
            .flat_map(|b| {
                b.column(0)
                    .as_any()
                    .downcast_ref::<UInt64Array>()
                    .unwrap()
                    .values()
                    .to_vec()
            })
            .collect();
        assert_eq!(ids, vec![0, 1, 2, 3, 4]);
        let names = batches[0]
            .column(1)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(names.value(0), "n0");
        assert!(names.is_null(1));
    }

    /// The other direction: what `read` gives back is what was pushed,
    /// including enums stored as text (`Source`).
    #[test]
    fn usernames_read_back_equal() {
        use crate::tse::{Source, UsernameRow};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let rows = vec![
            UsernameRow {
                sq_candidato: 280002554490,
                sg_uf: "SP".into(),
                username: "ana".into(),
                source: Source::BareAt,
                nr_ordem_rede_social: 2,
            },
            UsernameRow {
                sq_candidato: 1,
                sg_uf: "BR".into(),
                username: "bia".into(),
                source: Source::Link,
                nr_ordem_rede_social: 1,
            },
        ];
        let mut sink = ParquetSink::<UsernameRow>::for_table(&root, 2026).unwrap();
        for r in &rows {
            sink.push(r).unwrap();
        }
        sink.finish().unwrap();
        assert!(
            root.join("processed/tse/instagram_usernames_2026.parquet")
                .exists()
        );
        assert_eq!(crate::read_all::<UsernameRow>(&root, 2026).unwrap(), rows);
    }

    /// `Candidato` has `None`s and the `null_code` columns (stored as BIGINT).
    #[test]
    fn candidato_reads_back_with_nulls() {
        use crate::tse::Candidato;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let c = Candidato {
            ano_eleicao: 2026,
            nr_turno: 1,
            cd_eleicao: 6259,
            sg_uf: "SP".into(),
            sg_ue: "SP".into(),
            nm_ue: "SÃO PAULO".into(),
            cd_cargo: 6,
            ds_cargo: "DEPUTADO FEDERAL".into(),
            sq_candidato: 250002538911,
            nr_candidato: 4510,
            nm_candidato: "ANA".into(),
            nm_urna_candidato: "ANA".into(),
            nm_social_candidato: None,
            nr_partido: 45,
            sg_partido: "PSDB".into(),
            nm_partido: "PSDB".into(),
            nr_federacao: Some(100),
            sg_federacao: None,
            ds_genero: "FEMININO".into(),
            ds_grau_instrucao: "SUPERIOR COMPLETO".into(),
            ds_ocupacao: "ADVOGADO".into(),
            cd_sit_tot_turno: None,
            ds_sit_tot_turno: None,
            eleito: true,
        };
        let mut sink = ParquetSink::<Candidato>::for_table(&root, 2026).unwrap();
        sink.push(&c).unwrap();
        sink.finish().unwrap();
        let back = crate::read_all::<Candidato>(&root, 2026).unwrap();
        assert_eq!(back.len(), 1);
        let b = &back[0];
        assert_eq!((b.nr_federacao, b.cd_sit_tot_turno), (Some(100), None));
        assert_eq!(
            (b.nm_social_candidato.as_deref(), b.nm_ue.as_str()),
            (None, "SÃO PAULO")
        );
        assert!(b.eleito);
    }
}
