//! Writing one municipality as one line of GeoJSON (RFC 7946), the input of tippecanoe.
//!
//! # What this file does, function by function
//!
//! 1. [`polygons`]: the shapefile's flat list of rings → polygons with their holes, reversed.
//! 2. [`write_feature`]: one municipality → one GeoJSON line.
//!    1. [`write_properties`]: the start of the line: type, code, name and state.
//!    2. [`write_polygon`]: one polygon, `[ring, ring, ...]`.
//!       - [`write_ring`]: one ring, `[[lon,lat], ...]`.
//!         - [`round_to_6_decimals`]: about 10 cm; more is noise and bytes.
//!
//! # Vocabulary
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
use tables::ibge::Municipality;

/// A polygon: its outer ring first, then its holes. Each ring is `[lon, lat]` points.
pub type PolygonRings = Vec<Vec<[f64; 2]>>;

/// Groups the shapefile's rings into polygons (a municipality can have several:
/// islands) and reverses each ring. A hole belongs to the outer ring before it.
///
/// The shapefile gives a flat list of rings, each marked outer or inner. The
/// result nests them the way GeoJSON's `MultiPolygon` does, which
/// [`write_feature`] then writes out as is:
/// `[ polygon 1 = [outer, hole, ...], polygon 2 = [outer], ... ]`.
pub fn polygons(rings: &[PolygonRing<Point>]) -> Result<Vec<PolygonRings>> {
    let mut grouped: Vec<PolygonRings> = Vec::new();
    for ring in rings {
        let points: Vec<[f64; 2]> = ring
            .points()
            .iter()
            .rev()
            .map(|point| [point.x, point.y])
            .collect();
        match ring {
            PolygonRing::Outer(_) => grouped.push(vec![points]),
            PolygonRing::Inner(_) => match grouped.last_mut() {
                Some(polygon) => polygon.push(points),
                None => bail!("a hole comes before any outer ring"),
            },
        }
    }
    Ok(grouped)
}

/// Writes one municipality as one line, e.g. the smallest one in the 2025 mesh (shortened):
///
/// ```text
/// {"type":"Feature","properties":{"ibge_municipality_code":2406403,"municipality_name":"Lagoa de Velhos","state_abbreviation":"RN"},
///  "geometry":{"type":"MultiPolygon","coordinates":[[[[-35.87884,-6.038753],[-35.871654,-6.043149],...,[-35.87884,-6.038753]]]]}}
/// ```
///
/// `coordinates` nests 4 levels: multipolygon > polygon > ring > point `[longitude, latitude]`.
/// Here: 1 polygon, 1 ring, 12 points, the last equal to the first (closed).
/// One feature per line ("GeoJSON Text Sequence") lets tippecanoe read the file
/// in parallel chunks, and lets us write it one municipality at a time.
///
/// Coordinates are rounded to 6 decimals (about 10 cm): more is noise and bytes.
pub fn write_feature(
    output: &mut impl Write,
    municipality: &Municipality,
    polygons: &[PolygonRings],
) -> io::Result<()> {
    write_properties(output, municipality)?;
    for (polygon_index, polygon) in polygons.iter().enumerate() {
        output.write_all(if polygon_index == 0 { b"[" } else { b",[" })?;
        write_polygon(output, polygon)?;
        output.write_all(b"]")?;
    }
    output.write_all(b"]}}\n")
}

/// `{"type":"Feature","properties":{...},"geometry":{"type":"MultiPolygon","coordinates":[`
/// (the polygons and the closing brackets follow).
fn write_properties(output: &mut impl Write, municipality: &Municipality) -> io::Result<()> {
    // serde_json escapes the names (quotes, backslashes): text from a file is never pasted raw.
    let name = serde_json::to_string(&municipality.municipality_name)?;
    let state = serde_json::to_string(&municipality.state_abbreviation)?;
    write!(
        output,
        r#"{{"type":"Feature","properties":{{"ibge_municipality_code":{},"municipality_name":{name},"state_abbreviation":{state}}},"geometry":{{"type":"MultiPolygon","coordinates":["#,
        municipality.ibge_municipality_code
    )
}

/// The rings of one polygon, each in brackets, separated by commas.
fn write_polygon(output: &mut impl Write, polygon: &PolygonRings) -> io::Result<()> {
    for (ring_index, ring) in polygon.iter().enumerate() {
        output.write_all(if ring_index == 0 { b"[" } else { b",[" })?;
        write_ring(output, ring)?;
        output.write_all(b"]")?;
    }
    Ok(())
}

/// The points of one ring, `[lon,lat]` rounded to 6 decimals, separated by commas.
fn write_ring(output: &mut impl Write, ring: &[[f64; 2]]) -> io::Result<()> {
    for (point_index, [longitude, latitude]) in ring.iter().enumerate() {
        let separator = if point_index == 0 { "" } else { "," };
        write!(
            output,
            "{separator}[{},{}]",
            round_to_6_decimals(*longitude),
            round_to_6_decimals(*latitude)
        )?;
    }
    Ok(())
}

/// Rounds degrees to 6 decimals (about 10 cm).
fn round_to_6_decimals(degrees: f64) -> f64 {
    (degrees * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(longitude: f64, latitude: f64) -> Point {
        Point {
            x: longitude,
            y: latitude,
        }
    }

    fn sample() -> Municipality {
        Municipality {
            ibge_municipality_code: 3550308,
            municipality_name: "São \"Paulo\"".into(),
            state_abbreviation: "SP".into(),
            immediate_region_code: Some(350001),
            immediate_region_name: Some("São Paulo".into()),
            intermediate_region_code: Some(3501),
            intermediate_region_name: Some("São Paulo".into()),
            major_region_name: "Sudeste".into(),
            area_square_kilometres: 1521.2,
        }
    }

    #[test]
    fn groups_holes_with_their_outer_ring_and_reverses_rings() {
        // Clockwise outer square with a hole, then a second island.
        let outer = vec![
            point(0., 0.),
            point(0., 1.),
            point(1., 1.),
            point(1., 0.),
            point(0., 0.),
        ];
        let hole = vec![
            point(0.2, 0.2),
            point(0.4, 0.2),
            point(0.4, 0.4),
            point(0.2, 0.4),
            point(0.2, 0.2),
        ];
        let island = vec![point(5., 5.), point(5., 6.), point(6., 6.), point(5., 5.)];
        let rings = [
            PolygonRing::Outer(outer),
            PolygonRing::Inner(hole),
            PolygonRing::Outer(island),
        ];
        let grouped = polygons(&rings).unwrap();
        assert_eq!(grouped.len(), 2, "two polygons");
        assert_eq!(grouped[0].len(), 2, "the first has its hole");
        // Reversed: now counterclockwise (0,0) -> (1,0) -> (1,1)...
        assert_eq!(grouped[0][0][..3], [[0., 0.], [1., 0.], [1., 1.]]);
    }

    #[test]
    fn a_hole_without_outer_ring_is_an_error() {
        let rings = [PolygonRing::Inner(vec![
            point(0., 0.),
            point(1., 0.),
            point(0., 1.),
            point(0., 0.),
        ])];
        assert!(polygons(&rings).is_err());
    }

    #[test]
    fn writes_valid_geojson_with_escaped_names() {
        let square = vec![vec![vec![
            [-46.6333331234, -23.55],
            [-46.6, -23.5],
            [-46.6, -23.6],
            [-46.6333331234, -23.55],
        ]]];
        let mut written = Vec::new();
        write_feature(&mut written, &sample(), &square).unwrap();
        assert!(written.ends_with(b"\n"));
        let feature: serde_json::Value = serde_json::from_slice(&written).unwrap();
        assert_eq!(feature["properties"]["ibge_municipality_code"], 3550308);
        assert_eq!(feature["properties"]["municipality_name"], "São \"Paulo\"");
        assert_eq!(feature["geometry"]["coordinates"][0][0][0][0], -46.633333);
    }
}
