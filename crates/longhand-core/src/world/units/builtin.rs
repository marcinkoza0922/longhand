//! Built-in SI, imperial, nautical, astronomical, speed, and acceleration
//! units shipped with Longhand.

use super::{
    AU_METERS, DIM_ACCELERATION, DIM_LENGTH, DIM_MASS, DIM_SPEED, LIGHT_YEAR_METERS, PARSEC_METERS,
    SPEED_OF_LIGHT_MPS, STANDARD_GRAVITY_MPS2, UnitDef,
};

fn base_unit(id: &str, singular: &str, plural: &str, symbol: &str, dim: &str, aliases: &[&str]) -> UnitDef {
    UnitDef {
        id: id.into(),
        singular: singular.into(),
        plural: plural.into(),
        symbol: Some(symbol.into()),
        aliases: aliases.iter().map(|s| (*s).to_owned()).collect(),
        dimension: dim.into(),
        base: true,
        value: None,
        in_unit: None,
        note: String::new(),
    }
}

#[expect(clippy::too_many_arguments, reason = "compact constructor for the static built-in unit table")]
fn derived_unit(
    id: &str,
    singular: &str,
    plural: &str,
    symbol: &str,
    dim: &str,
    value: f64,
    in_unit: &str,
    aliases: &[&str],
) -> UnitDef {
    UnitDef {
        id: id.into(),
        singular: singular.into(),
        plural: plural.into(),
        symbol: Some(symbol.into()),
        aliases: aliases.iter().map(|s| (*s).to_owned()).collect(),
        dimension: dim.into(),
        base: false,
        value: Some(value),
        in_unit: Some(in_unit.into()),
        note: String::new(),
    }
}

/// Built-in SI, imperial, nautical, astronomical, speed, and acceleration units.
pub fn builtin_units() -> Vec<UnitDef> {
    vec![
        // Length (base: m)
        base_unit("m", "meter", "meters", "m", DIM_LENGTH, &["metre", "metres"]),
        derived_unit("cm", "centimeter", "centimeters", "cm", DIM_LENGTH, 0.01, "m", &["centimetre", "centimetres"]),
        derived_unit("km", "kilometer", "kilometers", "km", DIM_LENGTH, 1_000.0, "m", &["kilometre", "kilometres"]),
        derived_unit("ft", "foot", "feet", "ft", DIM_LENGTH, 0.3048, "m", &[]),
        derived_unit("yd", "yard", "yards", "yd", DIM_LENGTH, 0.9144, "m", &[]),
        derived_unit("mi", "mile", "miles", "mi", DIM_LENGTH, 1_609.344, "m", &[]),
        derived_unit("nmi", "nautical mile", "nautical miles", "nmi", DIM_LENGTH, 1_852.0, "m", &["nm"]),
        derived_unit("au", "astronomical unit", "astronomical units", "au", DIM_LENGTH, AU_METERS, "m", &["AU"]),
        derived_unit("ls", "light-second", "light-seconds", "ls", DIM_LENGTH, SPEED_OF_LIGHT_MPS, "m", &[]),
        derived_unit("lm", "light-minute", "light-minutes", "lm", DIM_LENGTH, SPEED_OF_LIGHT_MPS * 60.0, "m", &[]),
        derived_unit("lh", "light-hour", "light-hours", "lh", DIM_LENGTH, SPEED_OF_LIGHT_MPS * 3_600.0, "m", &[]),
        derived_unit("ld", "light-day", "light-days", "ld", DIM_LENGTH, SPEED_OF_LIGHT_MPS * 86_400.0, "m", &[]),
        derived_unit("ly", "light-year", "light-years", "ly", DIM_LENGTH, LIGHT_YEAR_METERS, "m", &["lightyear", "lightyears"]),
        derived_unit("kly", "kilolight-year", "kilolight-years", "kly", DIM_LENGTH, LIGHT_YEAR_METERS * 1_000.0, "m", &[]),
        derived_unit("pc", "parsec", "parsecs", "pc", DIM_LENGTH, PARSEC_METERS, "m", &[]),
        // Mass (base: kg)
        base_unit("kg", "kilogram", "kilograms", "kg", DIM_MASS, &[]),
        derived_unit("g", "gram", "grams", "g", DIM_MASS, 0.001, "kg", &[]),
        derived_unit("t", "metric ton", "metric tons", "t", DIM_MASS, 1_000.0, "kg", &["tonne", "tonnes"]),
        derived_unit("oz", "ounce", "ounces", "oz", DIM_MASS, 0.028_349_523_125, "kg", &[]),
        derived_unit("lb", "pound", "pounds", "lb", DIM_MASS, 0.453_592_37, "kg", &["lbs"]),
        derived_unit("ton", "short ton", "short tons", "ton", DIM_MASS, 907.184_74, "kg", &["tons"]),
        // Speed (base: m/s; compound `<length>/<time>` also resolved dynamically)
        base_unit("mps", "meter per second", "meters per second", "m/s", DIM_SPEED, &["m/s"]),
        derived_unit("kn", "knot", "knots", "kn", DIM_SPEED, 1_852.0 / 3_600.0, "mps", &["kt", "kts"]),
        derived_unit("c", "speed of light", "times light speed", "c", DIM_SPEED, SPEED_OF_LIGHT_MPS, "mps", &[]),
        // Acceleration (base: m/s^2)
        base_unit("mps2", "meter per second squared", "meters per second squared", "m/s²", DIM_ACCELERATION, &["m/s2", "m/s^2"]),
        derived_unit("g_accel", "standard gravity", "g", "g", DIM_ACCELERATION, STANDARD_GRAVITY_MPS2, "mps2", &["gee", "gees"]),
    ]
}
