//! Numeric conversions that may lose information, named so each one says so.
//!
//! The workspace denies `as` casts (`clippy::as_conversions`), which silently
//! wrap, truncate or round. Convert with `From`/`into()` when the conversion
//! is lossless, `TryFrom` when a failure should be handled, and
//! [`LossyFrom`] when losing precision or range is acceptable and expected:
//! layout math in pixels, ratios, display counts.

/// A conversion that may lose information, with fixed, documented rules:
///
/// - integer → integer: saturates at the target's bounds (`as` would wrap);
/// - float → integer: rounds toward zero and saturates; NaN becomes 0;
/// - integer → float: rounds to the nearest representable value;
/// - `f64` → `f32`: rounds to nearest; out of range becomes ±infinity.
///
/// Round a float first (`floor`, `ceil`, `round`) when toward-zero isn't
/// what you mean.
pub trait LossyFrom<T> {
    fn lossy_from(value: T) -> Self;
}

/// [`LossyFrom`] the other way round: `n.lossy_into()`.
pub trait LossyInto<T> {
    fn lossy_into(self) -> T;
}

impl<T, U: LossyFrom<T>> LossyInto<U> for T {
    fn lossy_into(self) -> U {
        U::lossy_from(self)
    }
}

/// Integer → integer, saturating.
macro_rules! saturating {
    ($from:ty => $($to:ty),*) => {$(
        impl LossyFrom<$from> for $to {
            fn lossy_from(value: $from) -> Self {
                match Self::try_from(value) {
                    Ok(v) => v,
                    Err(_) if value > 0 => Self::MAX,
                    Err(_) => Self::MIN,
                }
            }
        }
    )*};
}

macro_rules! saturating_all {
    ($($from:ty),*) => {$(
        saturating!($from => u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, i128);
    )*};
}

saturating_all!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

/// Float ↔ integer and `f64` → `f32`: exactly what `as` does, by name.
macro_rules! as_cast {
    ($($from:ty => $to:ty),* $(,)?) => {$(
        impl LossyFrom<$from> for $to {
            fn lossy_from(value: $from) -> Self {
                value as $to
            }
        }
    )*};
}

macro_rules! float_to_ints {
    ($($float:ty),*) => {$(
        as_cast!(
            $float => u8, $float => u16, $float => u32, $float => u64, $float => usize,
            $float => i8, $float => i16, $float => i32, $float => i64, $float => isize, $float => i128,
        );
    )*};
}

macro_rules! ints_to_float {
    ($($float:ty),*) => {$(
        as_cast!(
            u32 => $float, u64 => $float, u128 => $float, usize => $float,
            i32 => $float, i64 => $float, i128 => $float, isize => $float,
        );
    )*};
}

#[expect(clippy::as_conversions, reason = "the one place lossy float casts happen; the rules are on `LossyFrom`")]
mod float_casts {
    use super::LossyFrom;

    float_to_ints!(f32, f64);
    ints_to_float!(f32, f64);
    as_cast!(f64 => f32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_saturate() {
        assert_eq!(u8::lossy_from(300_u32), u8::MAX);
        assert_eq!(u32::lossy_from(-5_i64), 0);
        assert_eq!(i32::lossy_from(u64::MAX), i32::MAX);
        assert_eq!(i8::lossy_from(-200_i32), i8::MIN);
        assert_eq!(usize::lossy_from(7_i64), 7);
        let n: i64 = 12_usize.lossy_into();
        assert_eq!(n, 12);
    }

    #[test]
    fn floats_truncate_and_saturate() {
        assert_eq!(usize::lossy_from(2.9_f32), 2);
        assert_eq!(usize::lossy_from(-1.5_f64), 0);
        assert_eq!(i64::lossy_from(-2.9_f64), -2);
        assert_eq!(u8::lossy_from(1e9_f64), u8::MAX);
        assert_eq!(usize::lossy_from(f32::NAN), 0);
    }

    #[test]
    fn integers_round_to_floats() {
        assert_eq!(f32::lossy_from(3_usize), 3.0);
        assert_eq!(f64::lossy_from(-4_i64), -4.0);
        assert_eq!(f32::lossy_from(16_777_217_u64), 16_777_216.0);
        assert_eq!(f32::lossy_from(0.1_f64), 0.1_f32);
    }
}
