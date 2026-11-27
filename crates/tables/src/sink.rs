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
//! - the file is written to `<destination>.part` and renamed on [`ParquetSink::finish`],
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

pub struct ParquetSink<Row> {
    root: PathBuf,
    destination: PathBuf,
    part: PathBuf,
    writer: ArrowWriter<BufWriter<File>>,
    builder: ArrayBuilder,
    batch_rows: usize,
    pending: usize,
    written: usize,
    _row_type: PhantomData<fn(&Row)>,
}

impl<Row: Serialize + DeserializeOwned> ParquetSink<Row> {
    /// Starts writing the file of table `Row` for `year` (see [`crate::path`]).
    pub fn for_table(root: &Path, year: u16) -> Result<Self>
    where
        Row: Table,
    {
        Self::create(root, &crate::path::<Row>(root, year))
    }

    /// Starts writing `destination` (below the data folder `root`).
    pub fn create(root: &Path, destination: &Path) -> Result<Self> {
        Self::with_batch_rows(root, destination, BATCH_ROWS)
    }

    fn with_batch_rows(root: &Path, destination: &Path, batch_rows: usize) -> Result<Self> {
        let options = TracingOptions::default()
            // Plain `Utf8` text columns, like the step 5 tables.
            .strings_as_large_utf8(false)
            // Enums like `UsernameUsernameSource::Link` are stored as the text "link".
            .enums_without_data_as_strings(true);
        let fields = Vec::<FieldRef>::from_type::<Row>(options)
            .context("working out the Parquet schema from the struct")?;

        if let Some(parent) = destination.parent() {
            safe_fs::create_dir_all(root, parent)?;
        }
        let part = safe_fs::part_path(destination);
        let part_file = safe_fs::create_fresh(root, &part)?;
        let properties = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            // One row group per batch. The default (~1M rows) made the writer
            // hold 10 of our batches in memory before writing them out.
            .set_max_row_group_row_count(Some(batch_rows))
            .build();
        let writer =
            ArrowWriter::try_new(part_file, Arc::new(Schema::new(fields.clone())), Some(properties))?;

        Ok(Self {
            root: root.to_owned(),
            destination: destination.to_owned(),
            part,
            writer,
            builder: ArrayBuilder::from_arrow(&fields)?,
            batch_rows,
            pending: 0,
            written: 0,
            _row_type: PhantomData,
        })
    }

    /// Adds one row. Every `BATCH_ROWS` rows, a batch is written to the file.
    pub fn push(&mut self, row: &Row) -> Result<()> {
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
        let part_file = self
            .writer
            .into_inner()
            .with_context(|| format!("finishing {}", self.part.display()))?;
        safe_fs::commit(&self.root, part_file, &self.part, &self.destination)?;
        println!("wrote {} ({} rows)", self.destination.display(), self.written);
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
    struct TestRow {
        number: u64,
        name: Option<String>,
    }

    #[test]
    fn writes_several_batches_and_nulls() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let destination = root.join("output/test.parquet");

        // Batches of 2 rows, 5 rows: three batches, the last one partial.
        let mut sink = ParquetSink::<TestRow>::with_batch_rows(&root, &destination, 2).unwrap();
        for number in 0..5 {
            let name = (number % 2 == 0).then(|| format!("n{number}"));
            sink.push(&TestRow { number, name }).unwrap();
        }
        assert_eq!(sink.finish().unwrap(), 5);
        assert!(!safe_fs::part_path(&destination).exists());

        let file = std::fs::File::open(&destination).unwrap();
        let builder = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
        let schema = builder.schema().clone();
        assert_eq!(schema.field(0).data_type(), &DataType::UInt64);
        assert_eq!(schema.field(1).data_type(), &DataType::Utf8);
        assert!(schema.field(1).is_nullable());

        let batches: Vec<_> = builder.build().unwrap().map(Result::unwrap).collect();
        let numbers: Vec<u64> = batches
            .iter()
            .flat_map(|batch| {
                batch
                    .column(0)
                    .as_any()
                    .downcast_ref::<UInt64Array>()
                    .unwrap()
                    .values()
                    .to_vec()
            })
            .collect();
        assert_eq!(numbers, vec![0, 1, 2, 3, 4]);
        let names = batches[0]
            .column(1)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(names.value(0), "n0");
        assert!(names.is_null(1));
    }

    /// The other direction: what `read` gives back is what was pushed,
    /// including enums stored as text (`UsernameSource`).
    #[test]
    fn usernames_read_back_equal() {
        use crate::tse::{InstagramUsername, UsernameSource};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let rows = vec![
            InstagramUsername {
                candidate_id: 280002554490,
                state_abbreviation: "SP".into(),
                username: "ana".into(),
                source: UsernameSource::BareAt,
                declared_link_order: 2,
            },
            InstagramUsername {
                candidate_id: 1,
                state_abbreviation: "BR".into(),
                username: "bia".into(),
                source: UsernameSource::Link,
                declared_link_order: 1,
            },
        ];
        let mut sink = ParquetSink::<InstagramUsername>::for_table(&root, 2026).unwrap();
        for row in &rows {
            sink.push(row).unwrap();
        }
        sink.finish().unwrap();
        assert!(
            root.join("processed/tse/instagram_usernames_2026.parquet")
                .exists()
        );
        assert_eq!(crate::read_all::<InstagramUsername>(&root, 2026).unwrap(), rows);
    }

    /// The finance tables: centavos as i64, ISO dates as text, `None` suppliers.
    /// (A first version deserialized TSE dates inside the table struct, and the
    /// schema step failed: tables must hold plain, already-converted values.)
    #[test]
    fn campaign_finance_reads_back_equal() {
        use crate::tse::{CampaignExpense, CampaignExpensePayment};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let expense = CampaignExpense {
            election_code: 6257,
            round_number: 2,
            accounts_report_id: 6_814_470_782,
            accounts_report_type: "Final".into(),
            accounts_report_date: "2026-11-03".into(),
            state_abbreviation: "BR".into(),
            office_code: 1,
            candidate_id: 280_002_553_884,
            campaign_cnpj: "68236976000100".into(),
            supplier_type: Some("PESSOA JURÍDICA".into()),
            supplier_activity_code: None,
            supplier_activity_name: None,
            supplier_cnpj: Some("13347016000117".into()),
            supplier_name: Some("FACEBOOK SERVICOS ONLINE DO BRASIL LTDA.".into()),
            supplier_registered_name: None,
            supplier_candidate_id: None,
            document_type: Some("Nota Fiscal".into()),
            expense_category_code: 20_420_000,
            expense_category: "Despesa com Impulsionamento de Conteúdos".into(),
            expense_id: 79_870_418,
            expense_date: "2026-08-25".into(),
            contracted_amount_cents: 7_500_000,
        };
        let payment = CampaignExpensePayment {
            election_code: 6257,
            round_number: 2,
            accounts_report_id: 6_814_470_782,
            accounts_report_type: "Final".into(),
            state_abbreviation: "BR".into(),
            document_type: None,
            funding_source_code: Some(2),
            funding_source: Some("Fundo Especial de Financiamento de Campanha".into()),
            payment_nature: Some("Financeiro".into()),
            payment_method: Some("PIX".into()),
            expense_id: 79_870_418,
            payment_id: 61_056_168,
            payment_date: "2026-09-01".into(),
            paid_amount_cents: -2_800,
        };
        let mut sink = ParquetSink::<CampaignExpense>::for_table(&root, 2026).unwrap();
        sink.push(&expense).unwrap();
        sink.finish().unwrap();
        let mut sink = ParquetSink::<CampaignExpensePayment>::for_table(&root, 2026).unwrap();
        sink.push(&payment).unwrap();
        sink.finish().unwrap();
        assert_eq!(
            crate::read_all::<CampaignExpense>(&root, 2026).unwrap(),
            vec![expense]
        );
        assert_eq!(
            crate::read_all::<CampaignExpensePayment>(&root, 2026).unwrap(),
            vec![payment]
        );
    }

    /// The Meta tables: an enum column, a `None` state, and page ids above `u32`.
    #[test]
    fn candidate_advertisers_read_back_equal() {
        use crate::meta::{AdvertiserLinkMethod, CandidateAdvertiser, CandidateAdvertiserSpendByState};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let advertiser = CandidateAdvertiser {
            candidate_id: 280_002_553_884,
            page_id: 156_951_837_773_645,
            page_name: "Flavio Bolsonaro".into(),
            disclaimer: "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into(),
            link_method: AdvertiserLinkMethod::CandidateNameAndOffice,
            page_shared_with_other_candidates: false,
            spend_lower_reais: 16_848_581,
            spend_upper_reais: 16_848_581,
            ad_count: 1275,
            report_date: "2026-11-17".into(),
        };
        let unknown_state = CandidateAdvertiserSpendByState {
            candidate_id: 280_002_553_884,
            page_id: 156_951_837_773_645,
            disclaimer: "ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into(),
            state_abbreviation: None,
            spend_lower_reais: 0,
            spend_upper_reais: 100,
            report_date: "2026-11-17".into(),
        };
        let mut sink = ParquetSink::<CandidateAdvertiser>::for_table(&root, 2026).unwrap();
        sink.push(&advertiser).unwrap();
        sink.finish().unwrap();
        let mut sink = ParquetSink::<CandidateAdvertiserSpendByState>::for_table(&root, 2026).unwrap();
        sink.push(&unknown_state).unwrap();
        sink.finish().unwrap();
        assert_eq!(
            crate::read_all::<CandidateAdvertiser>(&root, 2026).unwrap(),
            vec![advertiser]
        );
        assert_eq!(
            crate::read_all::<CandidateAdvertiserSpendByState>(&root, 2026).unwrap(),
            vec![unknown_state]
        );
    }

    /// The API ad tables: `None` bounds (top bucket), `None` candidate, and float shares.
    #[test]
    fn political_ads_read_back_equal() {
        use crate::meta::{AdDeliveryByRegion, AdDemographic, AdvertiserLinkMethod, PoliticalAd};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let linked = PoliticalAd {
            ad_id: 860_512_573_792_126,
            sample: "president_2026_round_2".into(),
            page_id: 156_951_837_773_645,
            page_name: "Flavio Bolsonaro".into(),
            disclaimer: Some("ELEIÇÃO 2026 FLAVIO NANTES BOLSONARO PRESIDENTE".into()),
            candidate_id: Some(280_002_551_544),
            link_method: Some(AdvertiserLinkMethod::CandidateName),
            creation_date: "2026-10-22".into(),
            delivery_start_date: "2026-10-22".into(),
            delivery_stop_date: Some("2026-10-24".into()),
            spend_lower_reais: Some(150_000),
            spend_upper_reais: Some(174_999),
            impressions_lower: Some(1_000_000),
            impressions_upper: None,
            audience_size_lower: Some(1_000_001),
            audience_size_upper: None,
            platforms: "facebook,instagram".into(),
            languages: "pt".into(),
        };
        let party = PoliticalAd {
            ad_id: 1,
            disclaimer: Some("Partido dos Trabalhadores".into()),
            candidate_id: None,
            link_method: None,
            delivery_stop_date: None,
            spend_lower_reais: None,
            spend_upper_reais: None,
            languages: String::new(),
            ..linked.clone()
        };
        let region = AdDeliveryByRegion {
            ad_id: 1,
            region_name: "Rivera Department".into(),
            state_abbreviation: None,
            impression_share: 0.000_001,
        };
        let demographic = AdDemographic {
            ad_id: 1,
            age_range: "65+".into(),
            gender: "unknown".into(),
            impression_share: 0.25,
        };
        let mut sink = ParquetSink::<PoliticalAd>::for_table(&root, 2026).unwrap();
        sink.push(&linked).unwrap();
        sink.push(&party).unwrap();
        sink.finish().unwrap();
        let mut sink = ParquetSink::<AdDeliveryByRegion>::for_table(&root, 2026).unwrap();
        sink.push(&region).unwrap();
        sink.finish().unwrap();
        let mut sink = ParquetSink::<AdDemographic>::for_table(&root, 2026).unwrap();
        sink.push(&demographic).unwrap();
        sink.finish().unwrap();
        assert_eq!(
            crate::read_all::<PoliticalAd>(&root, 2026).unwrap(),
            vec![linked, party]
        );
        assert_eq!(
            crate::read_all::<AdDeliveryByRegion>(&root, 2026).unwrap(),
            vec![region]
        );
        assert_eq!(
            crate::read_all::<AdDemographic>(&root, 2026).unwrap(),
            vec![demographic]
        );
    }

    /// The Instagram tables: an enum outcome, a not-visible account (all `None`), hidden likes.
    #[test]
    fn instagram_tables_read_back_equal() {
        use crate::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let fetched = InstagramAccount {
            username: "lulaoficial".into(),
            sample: "president_2026_round_2".into(),
            outcome: InstagramAccountOutcome::Fetched,
            instagram_user_id: Some(17_841_405_984_892_919),
            profile_name: Some("Luiz Inácio Lula da Silva".into()),
            followers_count: Some(21_055_375),
            follows_count: Some(734),
            media_count: Some(5632),
            posts_fetched: 1,
            fetched_date: "2026-11-25".into(),
        };
        let not_visible = InstagramAccount {
            username: "comitepopularoficial".into(),
            outcome: InstagramAccountOutcome::NotVisible,
            instagram_user_id: None,
            profile_name: None,
            followers_count: None,
            follows_count: None,
            media_count: None,
            posts_fetched: 0,
            ..fetched.clone()
        };
        let post = InstagramPost {
            post_id: 18_026_193_797_707_802,
            username: "lulaoficial".into(),
            sample: "president_2026_round_2".into(),
            published_at: "2026-11-24T18:55:36+0000".into(),
            published_date: "2026-11-24".into(),
            media_type: "CAROUSEL_ALBUM".into(),
            media_product_type: Some("FEED".into()),
            like_count: None,
            comments_count: Some(1833),
            view_count: Some(7_567_232),
            caption: Some("Obrigado! 🇧🇷 #lula13 @alguem".into()),
            permalink: Some("https://www.instagram.com/p/DQx_1-a/".into()),
            carousel_item_count: Some(2),
            carousel_media_types: Some("IMAGE,VIDEO".into()),
        };
        let mut sink = ParquetSink::<InstagramAccount>::for_table(&root, 2026).unwrap();
        sink.push(&fetched).unwrap();
        sink.push(&not_visible).unwrap();
        sink.finish().unwrap();
        let mut sink = ParquetSink::<InstagramPost>::for_table(&root, 2026).unwrap();
        sink.push(&post).unwrap();
        sink.finish().unwrap();
        assert_eq!(
            crate::read_all::<InstagramAccount>(&root, 2026).unwrap(),
            vec![fetched, not_visible]
        );
        assert_eq!(crate::read_all::<InstagramPost>(&root, 2026).unwrap(), vec![post]);
    }

    /// The ad texts: an enum kind and texts with accents and emojis.
    #[test]
    fn ad_texts_read_back_equal() {
        use crate::meta::{AdText, AdTextKind};
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let rows = vec![
            AdText {
                ad_id: 860_512_573_792_126,
                text_kind: AdTextKind::Body,
                position: 0,
                text: "Vote 22 no domingo! 🇧🇷".into(),
            },
            AdText {
                ad_id: 860_512_573_792_126,
                text_kind: AdTextKind::LinkCaption,
                position: 1,
                text: "flaviobolsonaro.com.br".into(),
            },
        ];
        let mut sink = ParquetSink::<AdText>::for_table(&root, 2026).unwrap();
        for row in &rows {
            sink.push(row).unwrap();
        }
        sink.finish().unwrap();
        assert_eq!(crate::read_all::<AdText>(&root, 2026).unwrap(), rows);
    }

    /// `Candidate` has `None`s and the `null_code` columns (stored as BIGINT).
    #[test]
    fn candidate_reads_back_with_nulls() {
        use crate::tse::Candidate;
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let candidate = Candidate {
            election_year: 2026,
            round_number: 1,
            election_code: 6259,
            state_abbreviation: "SP".into(),
            electoral_unit_abbreviation: "SP".into(),
            electoral_unit_name: "SÃO PAULO".into(),
            office_code: 6,
            office_name: "DEPUTADO FEDERAL".into(),
            candidate_id: 250002538911,
            ballot_number: 4510,
            candidate_name: "ANA".into(),
            ballot_name: "ANA".into(),
            social_name: None,
            party_number: 45,
            party_abbreviation: "PSDB".into(),
            party_name: "PSDB".into(),
            federation_number: Some(100),
            federation_abbreviation: None,
            gender: "FEMININO".into(),
            education_level: "SUPERIOR COMPLETO".into(),
            occupation: "ADVOGADO".into(),
            round_result_code: None,
            round_result: None,
            elected: true,
        };
        let mut sink = ParquetSink::<Candidate>::for_table(&root, 2026).unwrap();
        sink.push(&candidate).unwrap();
        sink.finish().unwrap();
        let read_back = crate::read_all::<Candidate>(&root, 2026).unwrap();
        assert_eq!(read_back.len(), 1);
        let first = &read_back[0];
        assert_eq!(
            (first.federation_number, first.round_result_code),
            (Some(100), None)
        );
        assert_eq!(
            (first.social_name.as_deref(), first.electoral_unit_name.as_str()),
            (None, "SÃO PAULO")
        );
        assert!(first.elected);
    }
}
