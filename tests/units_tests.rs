use core::mem::size_of;
use units::{
    catalog, CategoryId, Dimension, PrefixMode, PresetId, RoundingMode, SymbolStyle, Unit,
    UnitError, UnitId, UnitProfile,
};

fn approx(a: f64, b: f64, eps: f64) {
    let diff = (a - b).abs();
    assert!(diff <= eps, "expected {a} ≈ {b} (diff {diff} > {eps})");
}

#[test]
fn compact_memory_sizes() {
    assert_eq!(size_of::<UnitId>(), 1);
    assert_eq!(size_of::<CategoryId>(), 1);
    assert_eq!(size_of::<Unit>(), 8);
}

#[test]
fn linear_and_affine_conversions() {
    approx(catalog::KILOMETRE.from_si(1500.0).unwrap(), 1.5, 1e-12);
    approx(catalog::KILOMETRE.to_si(2.5).unwrap(), 2500.0, 1e-12);

    // Temperature: 348.15 K == 75.0 °C == 167.0 °F
    approx(catalog::CELSIUS.from_si(348.15).unwrap(), 75.0, 1e-9);
    approx(catalog::CELSIUS.to_si(75.0).unwrap(), 348.15, 1e-9);
    approx(catalog::FAHRENHEIT.from_si(348.15).unwrap(), 167.0, 1e-9);
    approx(catalog::FAHRENHEIT.to_si(167.0).unwrap(), 348.15, 1e-9);

    // Non-finite inputs return None
    assert_eq!(catalog::METRE.from_si(f64::NAN), None);
    assert_eq!(catalog::METRE.to_si(f64::INFINITY), None);
}

#[test]
fn reciprocal_fuel_economy_conversions() {
    // 18.0 L/h at 10.0 m/s (36 km/h) = 5.0e-7 m³/m = 50.0 L/100km = 2.0 km/L
    let si_econ = (18.0e-3 / 3600.0) / 10.0;
    approx(catalog::LITRE_PER_100KM.from_si(si_econ).unwrap(), 50.0, 1e-9);
    approx(catalog::KM_PER_LITRE.from_si(si_econ).unwrap(), 2.0, 1e-9);
    approx(catalog::KM_PER_LITRE.to_si(2.0).unwrap(), si_econ, 1e-15);

    // Zero speed / infinite economy guard
    assert_eq!(catalog::KM_PER_LITRE.from_si(0.0), None);
    assert_eq!(catalog::KM_PER_LITRE.to_si(0.0), None);
}

#[test]
fn unit_algebra_composition_and_cancellation() {
    // Distance / Time -> Speed
    let kph = catalog::KILOMETRE.div(catalog::HOUR).unwrap();
    assert_eq!(kph.dimension(), Dimension::SPEED);
    assert_eq!(kph.to_string(), "km/h");
    approx(kph.from_si(10.0).unwrap(), 36.0, 1e-9);

    // (L/h) / (km/h) -> cancels Hour -> L/km
    let lph = catalog::LITRE.div(catalog::HOUR).unwrap();
    let l_per_km = lph.div(kph).unwrap();
    assert_eq!(l_per_km.dimension(), Dimension::FUEL_ECONOMY);
    assert_eq!(l_per_km.to_string(), "L/km");

    // L per 100 km
    let l_per_100km = catalog::LITRE.per(100, catalog::KILOMETRE).unwrap();
    assert_eq!(l_per_100km.dimension(), Dimension::FUEL_ECONOMY);
    assert_eq!(l_per_100km.to_string(), "L/100km");
    approx(l_per_100km.from_si(5.0e-7).unwrap(), 50.0, 1e-9);

    // Acceleration: (m/s) / s -> m/s^2
    let mps = catalog::METRE.div(catalog::SECOND).unwrap();
    let accel = mps.div(catalog::SECOND).unwrap();
    assert_eq!(accel.dimension(), Dimension::ACCELERATION);
    assert_eq!(accel.to_string(), "m/s^2");
    approx(accel.from_si(9.81).unwrap(), 9.81, 1e-12);

    // Energy: kW * h -> kW·h (Unicode) / kW*h (Ascii)
    let kwh = catalog::KILOWATT.mul(catalog::HOUR).unwrap();
    assert_eq!(kwh.dimension(), Dimension::ENERGY);
    assert_eq!(kwh.to_string(), "kW·h");
    assert_eq!(kwh.display_symbol(true).to_string(), "kW*h");
    approx(kwh.to_si(1.0).unwrap(), 3_600_000.0, 1e-6);

    // Full cancellation: m / m -> dimensionless empty symbol
    let dimless = catalog::METRE.div(catalog::METRE).unwrap();
    assert_eq!(dimless.dimension(), Dimension::ZERO);
    assert_eq!(dimless.to_string(), "");
    approx(dimless.from_si(2.5).unwrap(), 2.5, 1e-12);
}

#[test]
fn unit_algebra_error_guards() {
    assert_eq!(
        catalog::CELSIUS.div(catalog::HOUR),
        Err(UnitError::NonZeroOffset)
    );
    assert_eq!(
        catalog::CELSIUS.mul(catalog::SECOND),
        Err(UnitError::NonZeroOffset)
    );
    assert_eq!(
        catalog::KM_PER_LITRE.div(catalog::HOUR),
        Err(UnitError::NonLinearTransform)
    );
    assert_eq!(
        catalog::LITRE.per(0, catalog::KILOMETRE),
        Err(UnitError::InvalidFactorOrExponent)
    );

    // Exceeding 3 distinct terms returns TooManyTerms
    let three = catalog::METRE
        .mul(catalog::KILOGRAM)
        .unwrap()
        .div(catalog::SECOND)
        .unwrap();
    assert_eq!(three.mul(catalog::AMPERE), Err(UnitError::TooManyTerms));
}

#[test]
fn presentation_auto_si_and_formatting() {
    let p_curr = catalog::AMPERE
        .default_presentation()
        .with_show_plus(true);

    let f_ma = p_curr.format_si(0.045).unwrap();
    assert_eq!(f_ma.number_text.as_str(), "+45.00");
    assert_eq!(f_ma.unit_text.as_str(), "mA");
    assert_eq!(f_ma.to_string(), "+45.00 mA");

    let f_ua_uni = p_curr.format_si(0.000_045).unwrap();
    assert_eq!(f_ua_uni.number_text.as_str(), "+45.00");
    assert_eq!(f_ua_uni.unit_text.as_str(), "µA");

    let f_ua_asc = p_curr
        .with_symbol_style(SymbolStyle::Ascii)
        .format_si(0.000_045)
        .unwrap();
    assert_eq!(f_ua_asc.unit_text.as_str(), "uA");

    let f_kw = catalog::WATT
        .default_presentation()
        .with_decimals(2)
        .format_si(12_500.0)
        .unwrap();
    assert_eq!(f_kw.number_text.as_str(), "12.50");
    assert_eq!(f_kw.unit_text.as_str(), "kW");

    // Zero and sub-picoamp negative zero do not gain negative/plus clutter
    let f_zero = p_curr.format_si(0.0).unwrap();
    assert_eq!(f_zero.number_text.as_str(), "0.00");
    assert_eq!(f_zero.unit_text.as_str(), "A");

    let f_neg_zero = p_curr.format_si(-0.0).unwrap();
    assert_eq!(f_neg_zero.number_text.as_str(), "0.00");
    assert_eq!(f_neg_zero.unit_text.as_str(), "A");

    let f_sub_pa = p_curr.format_si(-1.0e-15).unwrap();
    assert_eq!(f_sub_pa.number_text.as_str(), "0.00");
    assert_eq!(f_sub_pa.unit_text.as_str(), "pA");

    // Negative zero suppression after rounding
    let f_neg_tiny = catalog::AMPERE
        .default_presentation()
        .with_prefix_mode(PrefixMode::Fixed)
        .with_decimals(2)
        .format_si(-0.0001)
        .unwrap();
    assert_eq!(f_neg_tiny.number_text.as_str(), "0.00");
    assert_eq!(f_neg_tiny.unit_text.as_str(), "A");

    // Truncate vs Nearest rounding
    let p_trunc = catalog::VOLT
        .default_presentation()
        .with_prefix_mode(PrefixMode::Fixed)
        .with_decimals(1)
        .with_rounding(RoundingMode::Truncate);
    assert_eq!(p_trunc.format_si(12.89).unwrap().number_text.as_str(), "12.8");
    assert_eq!(
        p_trunc
            .with_rounding(RoundingMode::Nearest)
            .format_si(12.89)
            .unwrap()
            .number_text
            .as_str(),
        "12.9"
    );

    // ASCII vs Unicode symbol style
    let p_temp = catalog::CELSIUS.default_presentation();
    assert_eq!(p_temp.format_si(298.15).unwrap().unit_text.as_str(), "°C");
    assert_eq!(
        p_temp
            .with_symbol_style(SymbolStyle::Ascii)
            .format_si(298.15)
            .unwrap()
            .unit_text
            .as_str(),
        "C"
    );
}

#[test]
fn unit_profile_presets_and_dynamic_derivation() {
    let mut au = UnitProfile::metric_au();
    assert_eq!(au.base_preset, PresetId::MetricAu);

    let speed_au = au.format_si(CategoryId::Speed, 10.0).unwrap();
    assert_eq!(speed_au.to_string(), "36.0 km/h");

    let econ_au = au.format_si(CategoryId::FuelEconomy, 5.0e-7).unwrap();
    assert_eq!(econ_au.to_string(), "50.0 L/100km");

    let temp_au = au.format_si(CategoryId::Temperature, 348.15).unwrap();
    assert_eq!(temp_au.to_string(), "75.0 °C");

    // Changing DistanceLarge in MetricAu dynamically recomputes derived Speed and FuelEconomy!
    au.set_unit(CategoryId::DistanceLarge, catalog::NAUTICAL_MILE)
        .unwrap();
    let speed_nm = au.format_si(CategoryId::Speed, 1852.0 / 3600.0).unwrap();
    assert_eq!(speed_nm.to_string(), "1.0 NM/h");
    let econ_nm = au.format_si(CategoryId::FuelEconomy, 1e-3 / (100.0 * 1852.0)).unwrap();
    assert_eq!(econ_nm.to_string(), "1.0 L/100NM");

    // Explicit override pins Speed while keeping DistanceLarge untouched
    au.set_unit(CategoryId::Speed, catalog::KNOT).unwrap();
    assert_eq!(
        au.format_si(CategoryId::Speed, 1852.0 / 3600.0)
            .unwrap()
            .to_string(),
        "1.0 kn"
    );

    // Dimension mismatch rejected
    assert_eq!(
        au.set_unit(CategoryId::Speed, catalog::CELSIUS),
        Err(UnitError::DimensionMismatch)
    );

    // Nautical & Imperial presets
    let naut = UnitProfile::nautical();
    assert_eq!(
        naut.format_si(CategoryId::Speed, 1852.0 / 3600.0)
            .unwrap()
            .to_string(),
        "1.0 kn"
    );
    assert_eq!(
        naut.format_si(CategoryId::PressureBarometric, 101_325.0)
            .unwrap()
            .to_string(),
        "1013.2 hPa"
    );

    let imp = UnitProfile::imperial();
    assert_eq!(
        imp.format_si(CategoryId::Temperature, 348.15)
            .unwrap()
            .to_string(),
        "167.0 °F"
    );
    assert_eq!(
        imp.format_si(CategoryId::FuelEconomy, 5.0e-7)
            .unwrap()
            .unit_text
            .as_str(),
        "MPG"
    );
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip() {
    let mut profile = UnitProfile::metric_au();
    profile.set_unit(CategoryId::SpeedVessel, catalog::KNOT).unwrap();
    profile.set_decimals(CategoryId::Voltage, Some(3));
    profile.symbol_style = SymbolStyle::Ascii;

    let json = serde_json::to_string(&profile).unwrap();
    let decoded: UnitProfile = serde_json::from_str(&json).unwrap();
    assert_eq!(profile, decoded);
    assert_eq!(
        decoded
            .format_si(CategoryId::SpeedVessel, 1852.0 / 3600.0)
            .unwrap()
            .to_string(),
        "1.0 kn"
    );
}
