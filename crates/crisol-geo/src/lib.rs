//! Geographic projections, GeoJSON layers, and XYZ tile math for plots.

#![cfg_attr(docsrs, feature(doc_cfg))]

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

/// Earth radius used by the Web Mercator projection, in meters.
pub const EARTH_RADIUS: f64 = 6_378_137.0;

/// How longitude/latitude pairs become plot coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Projection {
    /// Web Mercator, in meters (EPSG:3857).
    #[default]
    WebMercator,
    /// Longitude/latitude in degrees (EPSG:4326).
    Equirectangular,
}

impl Projection {
    /// Project one `[longitude, latitude]` pair.
    pub fn project(self, coordinate: [f64; 2]) -> [f64; 2] {
        let lat = coordinate[1].clamp(-85.051_128_78, 85.051_128_78).to_radians();
        let lon = coordinate[0].to_radians();
        match self {
            Self::WebMercator => [
                EARTH_RADIUS * lon,
                EARTH_RADIUS * (std::f64::consts::FRAC_PI_4 + lat * 0.5).tan().ln(),
            ],
            Self::Equirectangular => [coordinate[0], coordinate[1]],
        }
    }
}

/// A GeoJSON geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    /// One point.
    Point([f64; 2]),
    /// Many points.
    MultiPoint(Vec<[f64; 2]>),
    /// An open polyline.
    LineString(Vec<[f64; 2]>),
    /// Many polylines.
    MultiLineString(Vec<Vec<[f64; 2]>>),
    /// A polygon: the first ring is the exterior, the rest are holes.
    Polygon(Vec<Vec<[f64; 2]>>),
    /// Many polygons.
    MultiPolygon(Vec<Vec<Vec<[f64; 2]>>>),
}

impl Geometry {
    /// The projected paths: points are single-vertex paths, lines and rings are open.
    pub fn project(&self, projection: Projection) -> Vec<Vec<[f64; 2]>> {
        let path = |points: &[[f64; 2]]| {
            points
                .iter()
                .map(|point| projection.project(*point))
                .collect::<Vec<_>>()
        };
        match self {
            Self::Point(point) => vec![vec![projection.project(*point)]],
            Self::MultiPoint(points) => points.iter().map(|point| vec![projection.project(*point)]).collect(),
            Self::LineString(points) => vec![path(points)],
            Self::MultiLineString(lines) => lines.iter().map(|line| path(line)).collect(),
            Self::Polygon(rings) => rings.iter().map(|ring| path(ring)).collect(),
            Self::MultiPolygon(polygons) => polygons
                .iter()
                .flat_map(|polygon| polygon.iter().map(|ring| path(ring)))
                .collect(),
        }
    }
}

/// One named GeoJSON feature.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// The `properties.name`, when present.
    pub name: Option<String>,
    /// The geometry.
    pub geometry: Geometry,
}

/// A parsed GeoJSON geometry or feature collection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoJson {
    /// The features, in document order.
    pub features: Vec<Feature>,
}

impl GeoJson {
    /// Parse a GeoJSON geometry, Feature, or FeatureCollection.
    ///
    /// # Errors
    /// When the JSON is invalid or names an unsupported geometry.
    #[cfg(feature = "geojson")]
    pub fn parse(text: &str) -> Result<Self, GeoError> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|error| GeoError::Json(error.to_string()))?;
        Self::from_value(&value)
    }

    #[cfg(feature = "geojson")]
    fn from_value(value: &serde_json::Value) -> Result<Self, GeoError> {
        match value.get("type").and_then(serde_json::Value::as_str) {
            Some("FeatureCollection") => {
                let features = value
                    .get("features")
                    .and_then(serde_json::Value::as_array)
                    .ok_or_else(|| GeoError::Json("FeatureCollection has no features".to_owned()))?
                    .iter()
                    .map(Self::feature)
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Self { features })
            }
            Some("Feature") => Ok(Self {
                features: vec![Self::feature(value)?],
            }),
            Some(_) => Ok(Self {
                features: vec![Feature {
                    name: None,
                    geometry: Self::geometry(value)?,
                }],
            }),
            None => Err(GeoError::Json("missing GeoJSON type".to_owned())),
        }
    }

    #[cfg(feature = "geojson")]
    fn feature(value: &serde_json::Value) -> Result<Feature, GeoError> {
        let name = value
            .get("properties")
            .and_then(|properties| properties.get("name"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let geometry = value
            .get("geometry")
            .ok_or_else(|| GeoError::Json("Feature has no geometry".to_owned()))?;
        Ok(Feature {
            name,
            geometry: Self::geometry(geometry)?,
        })
    }

    #[cfg(feature = "geojson")]
    fn geometry(value: &serde_json::Value) -> Result<Geometry, GeoError> {
        let kind = value
            .get("type")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| GeoError::Json("geometry has no type".to_owned()))?;
        let coordinates = value
            .get("coordinates")
            .ok_or_else(|| GeoError::Json("geometry has no coordinates".to_owned()))?;
        Ok(match kind {
            "Point" => Geometry::Point(Self::point(coordinates)?),
            "MultiPoint" => Geometry::MultiPoint(Self::points(coordinates)?),
            "LineString" => Geometry::LineString(Self::points(coordinates)?),
            "MultiLineString" => Geometry::MultiLineString(Self::lines(coordinates)?),
            "Polygon" => Geometry::Polygon(Self::lines(coordinates)?),
            "MultiPolygon" => Geometry::MultiPolygon(
                coordinates
                    .as_array()
                    .ok_or_else(|| GeoError::Json("MultiPolygon coordinates".to_owned()))?
                    .iter()
                    .map(Self::lines)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            other => return Err(GeoError::Unsupported(other.to_owned())),
        })
    }

    #[cfg(feature = "geojson")]
    fn point(value: &serde_json::Value) -> Result<[f64; 2], GeoError> {
        let array = value
            .as_array()
            .ok_or_else(|| GeoError::Json("point coordinates".to_owned()))?;
        let x = array.first().and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
        let y = array.get(1).and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
        if !x.is_finite() || !y.is_finite() {
            return Err(GeoError::Json("point is not a finite [lon, lat]".to_owned()));
        }
        Ok([x, y])
    }

    #[cfg(feature = "geojson")]
    fn points(value: &serde_json::Value) -> Result<Vec<[f64; 2]>, GeoError> {
        value
            .as_array()
            .ok_or_else(|| GeoError::Json("coordinates are not an array".to_owned()))?
            .iter()
            .map(Self::point)
            .collect()
    }

    #[cfg(feature = "geojson")]
    fn lines(value: &serde_json::Value) -> Result<Vec<Vec<[f64; 2]>>, GeoError> {
        value
            .as_array()
            .ok_or_else(|| GeoError::Json("coordinates are not an array".to_owned()))?
            .iter()
            .map(Self::points)
            .collect()
    }

    /// The projected paths of every feature, paired with its name.
    pub fn project(&self, projection: Projection) -> Vec<ProjectedFeature> {
        self.features
            .iter()
            .map(|feature| (feature.name.clone(), feature.geometry.project(projection)))
            .collect()
    }
}

/// A feature name and its projected paths.
pub type ProjectedFeature = (Option<String>, Vec<Vec<[f64; 2]>>);

/// An XYZ tile coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    /// Zoom level.
    pub zoom: u8,
    /// Column.
    pub x: u32,
    /// Row.
    pub y: u32,
}

/// Slippy-map tile math.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileGrid {
    /// Zoom level.
    pub zoom: u8,
}

impl TileGrid {
    /// A grid at `zoom`.
    pub const fn new(zoom: u8) -> Self {
        Self {
            zoom: if zoom > 22 { 22 } else { zoom },
        }
    }

    /// The tile containing `[longitude, latitude]`.
    pub fn tile_for(self, longitude: f64, latitude: f64) -> Tile {
        let count = Self::tile_count(self.zoom);
        let x = ((longitude + 180.0) / 360.0 * f64::from(count)).floor() as i64;
        let lat = latitude.clamp(-85.051_128_78, 85.051_128_78).to_radians();
        let y =
            ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * f64::from(count)).floor() as i64;
        Tile {
            zoom: self.zoom,
            x: x.clamp(0, i64::from(count) - 1) as u32,
            y: y.clamp(0, i64::from(count) - 1) as u32,
        }
    }

    /// The `[west, south, east, north]` bounds of `tile`, in degrees.
    pub fn bounds(self, tile: Tile) -> [f64; 4] {
        let count = f64::from(Self::tile_count(tile.zoom));
        let west = f64::from(tile.x) / count * 360.0 - 180.0;
        let east = f64::from(tile.x.saturating_add(1)) / count * 360.0 - 180.0;
        let north = (std::f64::consts::PI * (1.0 - 2.0 * f64::from(tile.y) / count))
            .sinh()
            .atan()
            .to_degrees();
        let south = (std::f64::consts::PI * (1.0 - 2.0 * f64::from(tile.y.saturating_add(1)) / count))
            .sinh()
            .atan()
            .to_degrees();
        [west, south, east, north]
    }

    fn tile_count(zoom: u8) -> u32 {
        1u32.checked_shl(u32::from(zoom.min(22))).unwrap_or(1 << 22)
    }

    /// Fill `{z}`, `{x}`, and `{y}` in a tile URL template.
    ///
    /// Only `https://` templates are accepted. Unsafe schemes, loopback, link-local,
    /// and private-network hosts return an empty string; use [`Self::try_url`] to see
    /// the reason.
    pub fn url(self, template: &str, tile: Tile) -> String {
        self.try_url(template, tile).unwrap_or_default()
    }

    /// Fill a tile URL after validating the scheme and host.
    ///
    /// # Errors
    /// When the template is not an absolute `https://` URL or points at a loopback,
    /// link-local, or private host.
    pub fn try_url(self, template: &str, tile: Tile) -> Result<String, GeoError> {
        let Some(rest) = template.strip_prefix("https://") else {
            return Err(GeoError::Url("tile URLs must use https://".to_owned()));
        };
        let authority = rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .rsplit('@')
            .next()
            .unwrap_or_default();
        let blocked = is_local_host(authority);
        if blocked {
            return Err(GeoError::Url("tile URL host is local or private".to_owned()));
        }
        Ok(template
            .replace("{z}", &tile.zoom.to_string())
            .replace("{x}", &tile.x.to_string())
            .replace("{y}", &tile.y.to_string()))
    }
}

/// Whether a URL authority (`host[:port]`) points at this machine or a private network.
fn is_local_host(authority: &str) -> bool {
    // An IPv6 literal is bracketed and full of colons, so it cannot be cut at the first.
    if let Some(literal) = authority.strip_prefix('[') {
        let address = literal.split(']').next().unwrap_or_default();
        return address.parse::<Ipv6Addr>().map_or(true, |address| {
            let first = address.segments()[0];
            address.is_loopback()
                || address.is_unspecified()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
                || address.to_ipv4_mapped().is_some_and(is_local_v4)
        });
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        return is_local_v4(address);
    }
    // Shorthand addresses (`127.1`, `2130706433`, `0x7f000001`) still resolve.
    let numeric = host.split('.').all(|label| {
        label.strip_prefix("0x").map_or_else(
            || label.bytes().all(|byte| byte.is_ascii_digit()),
            |hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit()),
        )
    });
    numeric || host == "localhost" || host.ends_with(".localhost")
}

fn is_local_v4(address: Ipv4Addr) -> bool {
    address.is_loopback() || address.is_private() || address.is_link_local() || address.is_unspecified()
}

/// Why GeoJSON could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeoError {
    /// Invalid JSON or a missing field.
    Json(String),
    /// A geometry type this crate does not understand.
    Unsupported(String),
    /// A tile URL is not an acceptable absolute HTTPS URL.
    Url(String),
}

impl fmt::Display for GeoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "GeoJSON error: {error}"),
            Self::Unsupported(kind) => write!(formatter, "unsupported GeoJSON geometry `{kind}`"),
            Self::Url(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for GeoError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_mercator_puts_the_equator_and_greenwich_at_the_origin() {
        let origin = Projection::WebMercator.project([0.0, 0.0]);
        assert!(origin[0].abs() < 1.0e-6 && origin[1].abs() < 1.0e-6);
        let lon = Projection::WebMercator.project([180.0, 0.0])[0];
        assert!((lon - std::f64::consts::PI * EARTH_RADIUS).abs() < 1.0e-6);
    }

    #[test]
    fn a_feature_collection_projects_points_and_lines() {
        let json = r#"{"type":"FeatureCollection","features":[
            {"type":"Feature","properties":{"name":"a"},"geometry":{"type":"Point","coordinates":[1,2]}},
            {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]}}
        ]}"#;
        let layer = GeoJson::parse(json).expect("geojson");
        assert_eq!(layer.features.len(), 2);
        let projected = layer.project(Projection::Equirectangular);
        assert_eq!(projected[0].1[0], vec![[1.0, 2.0]]);
        assert_eq!(projected[1].1[0], vec![[0.0, 0.0], [1.0, 1.0]]);
    }

    #[test]
    fn tiles_round_trip_through_their_bounds() {
        let grid = TileGrid::new(6);
        let tile = grid.tile_for(2.17, 41.38);
        assert_eq!(tile, Tile { zoom: 6, x: 32, y: 23 });
        let bounds = grid.bounds(tile);
        assert!(bounds[0] <= 2.17 && 2.17 <= bounds[2]);
        assert!(bounds[1] <= 41.38 && 41.38 <= bounds[3]);
        assert!(grid.url("https://t/{z}/{x}/{y}.png", tile).contains("/6/32/23.png"));
    }

    #[test]
    fn tile_urls_require_https_and_a_public_host() {
        let grid = TileGrid::new(4);
        let tile = grid.tile_for(0.0, 0.0);
        assert!(grid.try_url("http://tiles.example/{z}/{x}/{y}.png", tile).is_err());
        assert!(grid.try_url("https://127.0.0.1/{z}/{x}/{y}.png", tile).is_err());
        assert!(grid.try_url("https://tiles.example/{z}/{x}/{y}.png", tile).is_ok());
        assert!(grid.url("file:///tmp/{z}", tile).is_empty());
    }

    #[test]
    fn an_out_of_range_zoom_does_not_overflow_the_tile_count() {
        let grid = TileGrid { zoom: 255 };
        let tile = grid.tile_for(0.0, 0.0);
        assert_eq!(tile.zoom, 255);
        let bounds = grid.bounds(tile);
        assert!(bounds.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn an_unsupported_geometry_is_reported() {
        let error = GeoJson::parse(r#"{"type":"CircularString","coordinates":[]}"#).expect_err("error");
        assert!(matches!(error, GeoError::Unsupported(_)));
    }
}

#[cfg(test)]
mod host_tests {
    use super::*;

    #[test]
    fn local_hosts_are_blocked_and_public_names_are_not() {
        let grid = TileGrid::new(1);
        let tile = grid.tile_for(0.0, 0.0);
        let allowed = |host: &str| grid.try_url(&format!("https://{host}/{{z}}/{{x}}/{{y}}"), tile).is_ok();
        for host in [
            "[::1]:8080",
            "[fd00::1]",
            "[fe80::1]",
            "[::ffff:10.0.0.1]",
            "127.0.0.1",
            "127.1",
            "0x7f000001",
            "10.0.0.5:443",
            "172.16.0.1",
            "LocalHost.",
            "user@192.168.1.1",
        ] {
            assert!(!allowed(host), "{host}");
        }
        for host in [
            "tile.openstreetmap.org",
            "10.tiles.example.com",
            "[2606:4700::1111]",
            "172.32.0.1",
        ] {
            assert!(allowed(host), "{host}");
        }
    }
}
