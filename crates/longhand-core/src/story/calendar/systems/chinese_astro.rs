//! Astronomical primitives for the Traditional Chinese lunisolar calendar:
//! ΔT ephemeris correction, apparent solar longitude, major solar terms
//! (*zhongqi*), and true new moons (Jean Meeus, *Astronomical Algorithms*;
//! Dershowitz & Reingold, *Calendrical Calculations*).

use std::f64::consts::PI;

use crate::num::LossyFrom;

/// RD of J2000.0 (2000-01-01 12:00 TT).
const J2000_RD: f64 = 730_120.5;

/// JDE offset from RD (`JDE = RD + RD_TO_JD`).
const RD_TO_JD: f64 = 1_721_424.5;

/// Mean synodic month in days.
pub const MEAN_SYNODIC_MONTH: f64 = 29.530_588_861;

fn deg_to_rad(deg: f64) -> f64 {
    deg * (PI / 180.0)
}

fn sin_deg(deg: f64) -> f64 {
    deg_to_rad(deg).sin()
}

fn mod360(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// Approximate ΔT = TT - UT in days (Espenak & Meeus polynomial fits).
pub fn delta_t_days(year: f64) -> f64 {
    let secs = if year < -500.0 {
        let u = (year - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    } else if year < 500.0 {
        let u = year / 100.0;
        10_583.6
            + u * (-1_014.41
                + u * (33.783_11 + u * (-5.952_053 + u * (-0.179_845_2 + u * (0.022_174_192 + u * 0.009_031_652_1)))))
    } else if year < 1600.0 {
        let u = (year - 1000.0) / 100.0;
        1_574.2
            + u * (-556.01
                + u * (71.234_72 + u * (0.319_781 + u * (-0.850_346_3 + u * (-0.005_050_998 + u * 0.008_357_207_3)))))
    } else if year < 1700.0 {
        let t = year - 1600.0;
        120.0 + t * (-0.9808 + t * (-0.015_32 + t / 7129.0))
    } else if year < 1800.0 {
        let t = year - 1700.0;
        8.83 + t * (0.1603 + t * (-0.005_928_5 + t * (0.000_133_36 - t / 1_174_000.0)))
    } else if year < 1900.0 {
        let t = year - 1800.0;
        13.72 + t * (-0.332_447 + t * (0.006_861_2 + t * (0.004_111_6 + t * (-0.000_374_36 + t * 0.000_012_127_2))))
    } else if year < 2005.0 {
        let t = year - 1900.0;
        let u = (year - 2000.0) / 100.0;
        if year < 1986.0 {
            -2.79 + t * (1.494_119 + t * (-0.059_893_9 + t * (0.006_196_6 - t * 0.000_197)))
        } else {
            63.86 + u * (33.45 + u * (-603.74 + u * 1727.5))
        }
    } else if year < 2050.0 {
        let t = year - 2000.0;
        62.92 + t * (0.322_17 + t * 0.005_589)
    } else {
        let u = (year - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    };
    secs / 86_400.0
}

/// Chinese civil time offset from UT in days: UTC+8 from 1929 onward,
/// Beijing meridian (116°25'E) before 1929 (Dershowitz & Reingold).
pub fn chinese_zone_days(rd: f64) -> f64 {
    // 1929-01-01 is RD 704_186.
    if rd < 704_186.0 { (1_397.0 / 180.0) / 24.0 } else { 8.0 / 24.0 }
}

/// Convert a Dynamical Time (TT) Rata Die instant to Chinese local civil day.
pub fn tt_to_chinese_day(tt_rd: f64) -> i64 {
    let approx_year = (tt_rd - 1.0) / 365.2425 + 1.0;
    let ut_rd = tt_rd - delta_t_days(approx_year);
    let local_rd = ut_rd + chinese_zone_days(ut_rd);
    i64::lossy_from(local_rd.floor())
}

/// Convert Chinese midnight (00:00 local time) of `local_day` to TT Rata Die.
pub fn chinese_midnight_tt(local_day: i64) -> f64 {
    let d = f64::lossy_from(local_day);
    let ut_rd = d - chinese_zone_days(d);
    let approx_year = (ut_rd - 1.0) / 365.2425 + 1.0;
    ut_rd + delta_t_days(approx_year)
}

/// Apparent solar longitude in degrees `[0, 360)` at TT Rata Die `tt_rd`
/// (Meeus Chapter 25).
pub fn solar_longitude(tt_rd: f64) -> f64 {
    let t = (tt_rd - J2000_RD) / 36_525.0;
    let l0 = mod360(280.466_46 + t * (36_000.769_83 + t * 0.000_303_2));
    let m = mod360(357.529_11 + t * (35_999.050_29 - t * 0.000_153_7));
    let c = (1.914_602 - t * (0.004_817 + t * 0.000_014)) * sin_deg(m)
        + (0.019_993 - t * 0.000_101) * sin_deg(2.0 * m)
        + 0.000_289 * sin_deg(3.0 * m);
    let omega = 125.04 - 1_934.136 * t;
    mod360(l0 + c - 0.005_69 - 0.004_78 * sin_deg(omega))
}

/// Index `0..12` of the 30° zodiacal sector (major solar term / *zhongqi*)
/// at Chinese midnight of `local_day`.
pub fn major_solar_term_index(local_day: i64) -> u32 {
    let lon = solar_longitude(chinese_midnight_tt(local_day));
    u32::lossy_from((lon / 30.0).floor().rem_euclid(12.0))
}

/// TT Rata Die of the instant the Sun reaches longitude `target_deg` (`0..360`)
/// near `approx_tt_rd` (Newton iteration, converges in 3–4 steps to < 1 second).
pub fn solar_longitude_near(target_deg: f64, approx_tt_rd: f64) -> f64 {
    let mut t = approx_tt_rd;
    for _ in 0..8 {
        let lon = solar_longitude(t);
        let mut diff = (target_deg - lon).rem_euclid(360.0);
        if diff > 180.0 {
            diff -= 360.0;
        }
        let step = diff * (365.2422 / 360.0);
        t += step;
        if step.abs() < 1e-6 {
            break;
        }
    }
    t
}

/// Chinese local civil day of Winter Solstice (solar longitude 270°) in Gregorian `year`.
pub fn winter_solstice_day(year: i64) -> i64 {
    // Dec 21 of `year` is roughly RD = (year - 1)*365.2425 + 355.
    let approx = f64::lossy_from(year - 1) * 365.2425 + 356.0;
    let tt = solar_longitude_near(270.0, approx);
    tt_to_chinese_day(tt)
}

/// TT Rata Die of the `k`-th true New Moon (`k = 0` is 6 Jan 2000; Meeus Ch. 49).
pub fn nth_new_moon_tt(k: i64) -> f64 {
    let kf = f64::lossy_from(k);
    let t = kf / 1_236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t3 * t;
    let jde_mean = 2_451_550.097_66 + MEAN_SYNODIC_MONTH * kf + 0.000_154_37 * t2 - 0.000_000_150 * t3
        + 0.000_000_000_73 * t4;
    let e = 1.0 - 0.002_516 * t - 0.000_007_4 * t2;
    let m = mod360(2.5534 + 29.105_356_70 * kf - 0.000_001_4 * t2 - 0.000_000_11 * t3);
    let mp = mod360(201.5643 + 385.816_935_28 * kf + 0.010_758_2 * t2 + 0.000_012_38 * t3 - 0.000_000_058 * t4);
    let f = mod360(160.7108 + 390.670_502_84 * kf - 0.001_611_8 * t2 - 0.000_002_27 * t3 + 0.000_000_011 * t4);
    let omega = mod360(124.7746 - 1.563_755_88 * kf + 0.002_067_2 * t2 + 0.000_002_15 * t3);
    let corr = -0.407_20 * sin_deg(mp)
        + 0.172_41 * e * sin_deg(m)
        + 0.016_08 * sin_deg(2.0 * mp)
        + 0.010_39 * sin_deg(2.0 * f)
        + 0.007_39 * e * sin_deg(mp - m)
        - 0.005_14 * e * sin_deg(mp + m)
        + 0.002_08 * e * e * sin_deg(2.0 * m)
        - 0.001_11 * sin_deg(mp - 2.0 * f)
        - 0.000_57 * sin_deg(mp + 2.0 * f)
        + 0.000_56 * e * sin_deg(2.0 * mp + m)
        - 0.000_42 * sin_deg(3.0 * mp)
        + 0.000_42 * e * sin_deg(m + 2.0 * f)
        + 0.000_38 * e * sin_deg(m - 2.0 * f)
        - 0.000_24 * e * sin_deg(2.0 * mp - m)
        - 0.000_17 * sin_deg(omega)
        - 0.000_07 * sin_deg(mp + 2.0 * m)
        + 0.000_04 * sin_deg(2.0 * mp - 2.0 * f)
        + 0.000_04 * sin_deg(3.0 * m)
        + 0.000_03 * sin_deg(mp + m - 2.0 * f)
        + 0.000_03 * sin_deg(2.0 * mp + 2.0 * f)
        - 0.000_03 * sin_deg(mp + m + 2.0 * f)
        + 0.000_03 * sin_deg(mp - m + 2.0 * f)
        - 0.000_02 * sin_deg(mp - m - 2.0 * f)
        - 0.000_02 * sin_deg(3.0 * mp + m)
        + 0.000_02 * sin_deg(4.0 * mp);
    // Additional planetary arguments (A1..A6, principal terms).
    let a1 = 299.77 + 0.107_408 * kf - 0.009_173 * t2;
    let a2 = 251.88 + 0.016_321 * kf;
    let a3 = 251.83 + 26.651_886 * kf;
    let a4 = 349.42 + 36.412_478 * kf;
    let a5 = 84.66 + 18.206_239 * kf;
    let planetary = 0.000_325 * sin_deg(a1)
        + 0.000_165 * sin_deg(a2)
        + 0.000_164 * sin_deg(a3)
        + 0.000_126 * sin_deg(a4)
        + 0.000_110 * sin_deg(a5);
    (jde_mean + corr + planetary) - RD_TO_JD
}

/// Lunation index `k` of the New Moon whose Chinese local day is `<= day`
/// (the latest New Moon on or before `day`).
pub fn new_moon_k_on_or_before(day: i64) -> i64 {
    let approx = ((f64::lossy_from(day) - 730_125.6) / MEAN_SYNODIC_MONTH).floor();
    let mut k = i64::lossy_from(approx);
    while tt_to_chinese_day(nth_new_moon_tt(k + 1)) <= day {
        k += 1;
    }
    while tt_to_chinese_day(nth_new_moon_tt(k)) > day {
        k -= 1;
    }
    k
}
