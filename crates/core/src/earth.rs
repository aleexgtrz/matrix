//! The countries of the world on a grid of half degrees. `map/earth.pl` makes it from Natural Earth and says how it is written.
use std::sync::LazyLock;

const W: usize = 720;
const H: usize = 360;
/// Antarctica and Greenland, which are white.
const ICE: [&str; 2] = ["AQ", "GL"];

pub struct Earth {
    countries: Vec<(String, f32, f32)>,
    grid: Vec<u8>,
}
pub static EARTH: LazyLock<Earth> = LazyLock::new(|| read(include_bytes!("../map/earth.map")));

fn read(b: &[u8]) -> Earth {
    let n = b[0] as usize;
    let num = |a: u8, b: u8| i16::from_le_bytes([a, b]) as f32 / 100.0;
    let countries = b[1..=n * 6].as_chunks::<6>().0.iter().map(|c| (String::from_utf8_lossy(&c[..2]).into(), num(c[2], c[3]), num(c[4], c[5]))).collect();
    let grid = b[n * 6 + 1..].as_chunks::<2>().0.iter().flat_map(|p| std::iter::repeat_n(p[0], p[1] as usize)).collect();
    Earth { countries, grid }
}

impl Earth {
    /// The number of the country there, zero for the sea. In degrees.
    pub fn at(&self, lon: f32, lat: f32) -> u8 {
        let x = ((lon + 180.0).rem_euclid(360.0) * 2.0) as usize % W;
        let y = (((90.0 - lat) * 2.0).max(0.0) as usize).min(H - 1);
        self.grid[y * W + x]
    }
    /// The country at or next to a place: a town by the sea may be in the water on a grid this coarse.
    pub fn near(&self, lon: f32, lat: f32) -> Option<u8> {
        let far = |x: i32, y: i32| x * x + y * y;
        let mut around: Vec<(i32, i32)> = (0..49).map(|i| (i % 7 - 3, i / 7 - 3)).collect();
        around.sort_by_key(|p| far(p.0, p.1));
        around.iter().map(|(x, y)| self.at(lon + *x as f32 * 0.5, lat + *y as f32 * 0.5)).find(|c| *c != 0)
    }
    /// By its two letters.
    pub fn coded(&self, code: &str) -> Option<u8> {
        self.countries.iter().position(|c| c.0.eq_ignore_ascii_case(code)).map(|i| i as u8 + 1)
    }
    /// Longitude and latitude of the middle of a country.
    pub fn middle(&self, country: u8) -> Option<(f32, f32)> {
        self.countries.get((country as usize).checked_sub(1)?).map(|c| (c.1, c.2))
    }
    pub fn icy(&self, country: u8) -> bool {
        (country as usize).checked_sub(1).and_then(|i| self.countries.get(i)).is_some_and(|c| ICE.contains(&c.0.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towns_are_in_their_countries() {
        assert_eq!(EARTH.grid.len(), W * H);
        for (code, lon, lat) in [
            ("ES", 2.17, 41.39),
            ("ES", -3.7, 40.4),
            ("ES", -15.4, 28.1),
            ("PT", -9.14, 38.72),
            ("FR", 2.35, 48.86),
            ("US", -122.42, 37.77),
            ("JP", 139.69, 35.69),
            ("AU", 151.2, -33.87),
            ("NZ", 174.76, -36.85),
            ("PL", 20.0, 50.0),
        ] {
            assert_eq!(EARTH.near(lon, lat), EARTH.coded(code), "{code}");
        }
        assert_eq!(EARTH.near(-35.0, 30.0), None);
    }
    #[test]
    fn every_country_is_somewhere() {
        for i in 1..=EARTH.countries.len() as u8 {
            assert!(EARTH.grid.contains(&i), "{}", EARTH.countries[i as usize - 1].0);
            assert!(EARTH.middle(i).is_some());
        }
        assert!(EARTH.coded("es").is_some() && EARTH.coded("??").is_none() && EARTH.middle(0).is_none());
        // Outside the world, too.
        for (lon, lat) in [(180.0, 90.0), (-180.0, -90.0), (900.0, 400.0), (-900.0, -400.0)] {
            EARTH.at(lon, lat);
        }
    }
}
