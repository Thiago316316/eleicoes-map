//! Writing one municipality as one line of GeoJSON (RFC 7946), the input of tippecanoe.
//!
//! Vocabulary:
//! - a **ring** is a closed line: a list of points whose last point equals the
//!   first, like a fence around a field. A border has to be closed, or there
//!   would be no "inside" to fill with colour.
//! - a **polygon** is one outer ring (the border) plus zero or more inner rings
//!   (**holes**: e.g. Pelotas, RS, has a hole where another area sits inside it).
//! - a **multipolygon** is several polygons that form one place: a municipality
//!   with islands (São Vicente, SP, has 2 polygons). 108 municipalities have
//!   islands and 6 have holes; the rest are a single ring.
//!
//! Direction: GeoJSON says an outer ring goes counterclockwise and a hole
//! clockwise; a shapefile does the opposite. A map renderer that trusts the
//! direction can take a border for a hole: it fills the whole world *except*
//! the municipality, or leaves it empty. So every ring is reversed.

use std::io::{self, Write};

use anyhow::{Result, bail};
use shapefile::{Point, PolygonRing};
use tables::ibge::Municipio;

/// A polygon: its outer ring first, then its holes. Each ring is `[lon, lat]` points.
pub type Rings = Vec<Vec<[f64; 2]>>;

/// Groups the shapefile's rings into polygons (a municipality can have several:
/// islands) and reverses each ring. A hole belongs to the outer ring before it.
///
/// The shapefile gives a flat list of rings, each marked outer or inner. The
/// result nests them the way GeoJSON's `MultiPolygon` does, which
/// [`write_feature`] then writes out as is:
/// `[ polygon 1 = [outer, hole, ...], polygon 2 = [outer], ... ]`.
pub fn polygons(rings: &[PolygonRing<Point>]) -> Result<Vec<Rings>> {
    let mut out: Vec<Rings> = Vec::new();
    for ring in rings {
        let points: Vec<[f64; 2]> = ring.points().iter().rev().map(|p| [p.x, p.y]).collect();
        match ring {
            PolygonRing::Outer(_) => out.push(vec![points]),
            PolygonRing::Inner(_) => match out.last_mut() {
                Some(polygon) => polygon.push(points),
                None => bail!("a hole comes before any outer ring"),
            },
        }
    }
    Ok(out)
}

/// Writes one municipality as one line, e.g. the smallest one in the 2025 mesh (shortened):
///
/// ```text
/// {"type":"Feature","properties":{"cd_ibge":2406403,"nm":"Lagoa de Velhos","sg_uf":"RN"},
///  "geometry":{"type":"MultiPolygon","coordinates":[[[[-35.87884,-6.038753],[-35.871654,-6.043149],...,[-35.87884,-6.038753]]]]}}
/// ```
///
/// `coordinates` nests 4 levels: multipolygon > polygon > ring > point `[longitude, latitude]`.
/// Here: 1 polygon, 1 ring, 12 points, the last equal to the first (closed).
/// One feature per line ("GeoJSON Text Sequence") lets tippecanoe read the file
/// in parallel chunks, and lets us write it one municipality at a time.
///
/// Coordinates are rounded to 6 decimals (about 10 cm): more is noise and bytes.
pub fn write_feature(out: &mut impl Write, m: &Municipio, polygons: &[Rings]) -> io::Result<()> {
    // serde_json escapes the names (quotes, backslashes): text from a file is never pasted raw.
    let nm = serde_json::to_string(&m.nm_mun)?;
    let uf = serde_json::to_string(&m.sg_uf)?;
    write!(
        out,
        r#"{{"type":"Feature","properties":{{"cd_ibge":{},"nm":{nm},"sg_uf":{uf}}},"geometry":{{"type":"MultiPolygon","coordinates":["#,
        m.cd_mun
    )?;
    for (i, polygon) in polygons.iter().enumerate() {
        out.write_all(if i == 0 { b"[" } else { b",[" })?;
        for (j, ring) in polygon.iter().enumerate() {
            out.write_all(if j == 0 { b"[" } else { b",[" })?;
            for (k, [x, y]) in ring.iter().enumerate() {
                let sep = if k == 0 { "" } else { "," };
                write!(out, "{sep}[{},{}]", round6(*x), round6(*y))?;
            }
            out.write_all(b"]")?;
        }
        out.write_all(b"]")?;
    }
    out.write_all(b"]}}\n")
}

fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    fn sample() -> Municipio {
        Municipio {
            cd_mun: 3550308,
            nm_mun: "São \"Paulo\"".into(),
            sg_uf: "SP".into(),
            cd_rgi: Some(350001),
            nm_rgi: Some("São Paulo".into()),
            cd_rgint: Some(3501),
            nm_rgint: Some("São Paulo".into()),
            nm_regiao: "Sudeste".into(),
            area_km2: 1521.2,
        }
    }

    #[test]
    fn groups_holes_with_their_outer_ring_and_reverses_rings() {
        // Clockwise outer square with a hole, then a second island.
        let outer = vec![pt(0., 0.), pt(0., 1.), pt(1., 1.), pt(1., 0.), pt(0., 0.)];
        let hole = vec![
            pt(0.2, 0.2),
            pt(0.4, 0.2),
            pt(0.4, 0.4),
            pt(0.2, 0.4),
            pt(0.2, 0.2),
        ];
        let island = vec![pt(5., 5.), pt(5., 6.), pt(6., 6.), pt(5., 5.)];
        let rings = [
            PolygonRing::Outer(outer),
            PolygonRing::Inner(hole),
            PolygonRing::Outer(island),
        ];
        let p = polygons(&rings).unwrap();
        assert_eq!(p.len(), 2, "two polygons");
        assert_eq!(p[0].len(), 2, "the first has its hole");
        // Reversed: now counterclockwise (0,0) -> (1,0) -> (1,1)...
        assert_eq!(p[0][0][..3], [[0., 0.], [1., 0.], [1., 1.]]);
    }

    #[test]
    fn a_hole_without_outer_ring_is_an_error() {
        let rings = [PolygonRing::Inner(vec![
            pt(0., 0.),
            pt(1., 0.),
            pt(0., 1.),
            pt(0., 0.),
        ])];
        assert!(polygons(&rings).is_err());
    }

    #[test]
    fn writes_valid_geojson_with_escaped_names() {
        let p = vec![vec![vec![
            [-46.6333331234, -23.55],
            [-46.6, -23.5],
            [-46.6, -23.6],
            [-46.6333331234, -23.55],
        ]]];
        let mut buf = Vec::new();
        write_feature(&mut buf, &sample(), &p).unwrap();
        assert!(buf.ends_with(b"\n"));
        let v: serde_json::Value = serde_json::from_slice(&buf).unwrap();
        assert_eq!(v["properties"]["cd_ibge"], 3550308);
        assert_eq!(v["properties"]["nm"], "São \"Paulo\"");
        assert_eq!(v["geometry"]["coordinates"][0][0][0][0], -46.633333);
    }
}
