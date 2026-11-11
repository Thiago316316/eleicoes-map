//! ingest-tse: download one TSE ZIP and unzip it, skipping work already on
//! disk (step 2), then read its Latin-1 CSV into typed structs (step 3).

mod rede_social;
mod tse_csv;

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use rede_social::RedeSocial;

const TSE_CDN: &str = "https://cdn.tse.jus.br/estatistica/sead/odsele";


const FILE: &str = "consulta_cand/rede_social_candidato_2026.zip";

fn main() -> Result<()> {
    let url = format!("{TSE_CDN}/{FILE}");
    let zip_path = Path::new("data/raw/tse").join(FILE);
    // data/raw/tse/consulta_cand/rede_social_candidato_2026/  (folder for the CSVs)
    let out_dir = zip_path.with_extension("");

    download_if_missing(&url, &zip_path)?;
    let files = unzip_if_missing(&zip_path, &out_dir)?;

    println!("{} files in {}", files.len(), out_dir.display());

    // Read only the _BRASIL file: it already holds every state plus _BR (president).
    let brasil = files
        .iter()
        .find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("_BRASIL")))
        .context("no _BRASIL.csv in the ZIP")?;

    let rows: Vec<RedeSocial> = tse_csv::read_all(brasil)?;
    print_summary(&rows);
    Ok(())
}

/// A quick look at what was read, to check the types and decoding by eye.
fn print_summary(rows: &[RedeSocial]) {
    let candidates: HashSet<u64> = rows.iter().map(|r| r.sq_candidato).collect();
    let instagram = rows.iter().filter(|r| r.ds_url.to_uppercase().contains("INSTAGRAM")).count();
    let accented = rows.iter().filter(|r| !r.ds_url.is_ascii()).count();

    println!("{} links from {} candidates", rows.len(), candidates.len());
    println!("{instagram} links mention INSTAGRAM");
    println!("{accented} links have non-ASCII characters, e.g.:");
    for r in rows.iter().filter(|r| !r.ds_url.is_ascii()).take(3) {
        println!("  {} {} {:?}", r.sg_uf, r.sq_candidato, r.ds_url);
    }
}

/// Downloads `url` to `dest` unless `dest` already exists.
///
/// The body is first written to `dest.part` and renamed only when complete,
/// so an interrupted download never leaves a half file that looks finished.
fn download_if_missing(url: &str, dest: &Path) -> Result<()> {
    if dest.exists() {
        println!("skip download, already on disk: {}", dest.display());
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }

    println!("downloading {url}");
    let mut response = ureq::get(url).call().with_context(|| format!("GET {url}"))?;

    let part = dest.with_extension("zip.part");
    let mut out = BufWriter::new(
        File::create(&part).with_context(|| format!("creating {}", part.display()))?,
    );
    // Stream the body straight to disk instead of holding it all in memory
    // (votacao_secao files are hundreds of MB).
    let bytes = io::copy(&mut response.body_mut().as_reader(), &mut out)
        .with_context(|| format!("writing {}", part.display()))?;
    // Flush explicitly: errors on drop would be silently ignored.
    out.into_inner()
        .map_err(|e| e.into_error())
        .with_context(|| format!("flushing {}", part.display()))?;

    fs::rename(&part, dest).with_context(|| format!("renaming to {}", dest.display()))?;
    println!("saved {} ({:.1} MB)", dest.display(), bytes as f64 / 1e6);
    Ok(())
}

/// Extracts every file of `zip_path` into `out_dir`, skipping entries that
/// already exist with the same size. Returns the paths of all extracted files.
fn unzip_if_missing(zip_path: &Path, out_dir: &Path) -> Result<Vec<PathBuf>> {
    let file = File::open(zip_path).with_context(|| format!("opening {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not a valid ZIP (delete it to re-download)", zip_path.display()))?;
    fs::create_dir_all(out_dir)?;

    let mut paths = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        // `enclosed_name` rejects names like "../../etc/passwd" (zip-slip).
        let Some(name) = entry.enclosed_name() else {
            bail!("unsafe path in ZIP: {:?}", entry.name());
        };
        let dest = out_dir.join(name);

        let already_there = fs::metadata(&dest).is_ok_and(|m| m.len() == entry.size());
        if !already_there {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = BufWriter::new(File::create(&dest)?);
            io::copy(&mut entry, &mut out).with_context(|| format!("extracting {}", dest.display()))?;
            out.into_inner().map_err(|e| e.into_error())?;
        }
        paths.push(dest);
    }
    Ok(paths)
}
