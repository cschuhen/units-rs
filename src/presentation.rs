use core::fmt::{self, Write};

use crate::inline_str::InlineStr;
use crate::unit::Unit;

/// Controls metric SI prefix scaling during presentation formatting.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PrefixMode {
    /// Always render in the unit's fixed scale (e.g., `"V"`, `"km/h"`).
    Fixed,
    /// Auto-scale with metric SI prefixes (`p`, `n`, `u`/`µ`, `m`, `""`, `k`, `M`, `G`)
    /// when `unit.is_prefixable()` is `true`.
    AutoSi,
}

/// Rounding rule applied when formatting numbers to fixed decimal places.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RoundingMode {
    /// Standard round-half-to-even (`core::fmt`).
    Nearest,
    /// Truncate toward zero at the configured decimal precision.
    Truncate,
}

/// Controls whether rendered unit strings use Unicode (`°C`, `µA`, `·`) or 7-bit ASCII (`C`, `uA`, `*`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SymbolStyle {
    Unicode,
    Ascii,
}

/// Presentation rules layered on top of a [`Unit`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Presentation {
    pub unit: Unit,
    pub decimals: u8,
    pub prefix_mode: PrefixMode,
    pub rounding: RoundingMode,
    pub symbol_style: SymbolStyle,
    pub show_plus: bool,
    pub show_unit: bool,
    pub space_before_unit: bool,
}

/// Split formatted measurement output for UI widgets that draw value and unit separately.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FormattedMeasurement {
    pub value: f64,
    pub decimals: u8,
    pub number_text: InlineStr<16>,
    pub unit_text: InlineStr<24>,
    pub space_before_unit: bool,
}

impl fmt::Display for FormattedMeasurement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.number_text.as_str())?;
        if !self.unit_text.is_empty() {
            if self.space_before_unit {
                f.write_str(" ")?;
            }
            f.write_str(self.unit_text.as_str())?;
        }
        Ok(())
    }
}

#[inline]
const fn pow10_f64(exp: u8) -> f64 {
    let mut acc = 1.0;
    let mut i = 0;
    while i < exp {
        acc *= 10.0;
        i += 1;
    }
    acc
}

fn is_negative_zero_str(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('-') else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b == b'0' || b == b'.')
}

impl Presentation {
    /// Construct the default presentation for `unit`.
    pub fn new(unit: Unit) -> Self {
        Self {
            unit,
            decimals: unit.default_decimals(),
            prefix_mode: if unit.is_prefixable() {
                PrefixMode::AutoSi
            } else {
                PrefixMode::Fixed
            },
            rounding: RoundingMode::Nearest,
            symbol_style: SymbolStyle::Unicode,
            show_plus: false,
            show_unit: true,
            space_before_unit: true,
        }
    }

    #[inline]
    pub const fn with_decimals(mut self, decimals: u8) -> Self {
        self.decimals = decimals;
        self
    }

    #[inline]
    pub const fn with_prefix_mode(mut self, mode: PrefixMode) -> Self {
        self.prefix_mode = mode;
        self
    }

    #[inline]
    pub const fn with_rounding(mut self, rounding: RoundingMode) -> Self {
        self.rounding = rounding;
        self
    }

    #[inline]
    pub const fn with_symbol_style(mut self, style: SymbolStyle) -> Self {
        self.symbol_style = style;
        self
    }

    #[inline]
    pub const fn with_show_plus(mut self, show_plus: bool) -> Self {
        self.show_plus = show_plus;
        self
    }

    #[inline]
    pub const fn with_show_unit(mut self, show_unit: bool) -> Self {
        self.show_unit = show_unit;
        self
    }

    #[inline]
    pub const fn with_space_before_unit(mut self, space: bool) -> Self {
        self.space_before_unit = space;
        self
    }

    /// Convert a canonical SI `f64` value and format it with zero heap allocations.
    pub fn format_si(&self, si_value: f64) -> Option<FormattedMeasurement> {
        let mut val = self.unit.from_si(si_value)?;
        let mut prefix = "";
        let ascii_only = self.symbol_style == SymbolStyle::Ascii;

        if self.prefix_mode == PrefixMode::AutoSi && self.unit.is_prefixable() && val != 0.0 {
            const BIG: [&str; 4] = ["k", "M", "G", "T"];
            const SMALL_UNI: [&str; 4] = ["m", "µ", "n", "p"];
            const SMALL_ASC: [&str; 4] = ["m", "u", "n", "p"];
            let small = if ascii_only { &SMALL_ASC } else { &SMALL_UNI };

            let mut abs = if val < 0.0 { -val } else { val };
            if abs >= 1000.0 {
                for p in BIG {
                    if abs < 1000.0 {
                        break;
                    }
                    val /= 1000.0;
                    abs /= 1000.0;
                    prefix = p;
                }
            } else if abs < 1.0 {
                for p in small {
                    if abs >= 1.0 {
                        break;
                    }
                    val *= 1000.0;
                    abs *= 1000.0;
                    prefix = p;
                }
            }
        }

        let decimals = self.decimals.min(9);
        if self.rounding == RoundingMode::Truncate {
            let factor = pow10_f64(decimals);
            let scaled = val * factor;
            if (if scaled < 0.0 { -scaled } else { scaled }) < 4.5e15 {
                val = (scaled as i64) as f64 / factor;
            }
        }
        if val == 0.0 {
            val = 0.0; // clear -0.0 sign bit
        }

        let mut raw_num: InlineStr<16> = InlineStr::new();
        let prec = decimals as usize;
        write!(raw_num, "{val:.prec$}").ok()?;

        let mut number_text: InlineStr<16> = InlineStr::new();
        if is_negative_zero_str(raw_num.as_str()) {
            // Avoid "-0.0" or "+0.0" from tiny negative rounding.
            number_text
                .set_bytes_from_str(raw_num.as_str().strip_prefix('-').unwrap_or("0"))
                .ok()?;
        } else if self.show_plus && val > 0.0 && !raw_num.as_str().starts_with('-') {
            write!(number_text, "+{}", raw_num.as_str()).ok()?;
        } else {
            number_text = raw_num;
        }

        let mut unit_text: InlineStr<24> = InlineStr::new();
        if self.show_unit {
            write!(unit_text, "{prefix}{}", self.unit.display_symbol(ascii_only)).ok()?;
        }

        Some(FormattedMeasurement {
            value: val,
            decimals,
            number_text,
            unit_text,
            space_before_unit: self.space_before_unit,
        })
    }
}
