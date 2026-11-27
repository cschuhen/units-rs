use core::fmt;

use crate::dimension::Dimension;
use crate::generated::{unit_def, UnitId};
use crate::presentation::Presentation;

/// Errors returned by algebraic unit operations or category checks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UnitError {
    /// Tried to multiply or divide a unit with a non-zero affine offset (e.g. `°C / h`).
    NonZeroOffset,
    /// Tried to multiply or divide a non-linear/reciprocal unit (e.g. `km/L` or scaled denominator).
    NonLinearTransform,
    /// Combined expression exceeded 3 distinct base unit terms.
    TooManyTerms,
    /// Exponent or denominator scale overflowed its integer range, or `factor == 0`.
    InvalidFactorOrExponent,
    /// Unit dimension does not match expected category dimension.
    DimensionMismatch,
    /// Category expression graph contains a cycle or exceeded resolution depth.
    CyclicCategory,
}

/// Conversion rule relative to the SI coherent unit of the same dimension.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Transform {
    /// `si = value * scale + offset` and `value = (si - offset) / scale`.
    Affine { scale: f64, offset: f64 },
    /// `si = scale / value` and `value = scale / si`.
    /// Used for efficiency units like `km/L` and `MPG` when canonical SI is consumption (`m³/m`).
    Reciprocal { scale: f64 },
}

/// Static catalog metadata for a named unit (stored once in Flash `.rodata`).
#[derive(Copy, Clone, Debug)]
pub struct UnitDef {
    pub id: UnitId,
    pub key: &'static str,
    pub dim: Dimension,
    pub transform: Transform,
    pub symbol: &'static str,
    pub ascii_symbol: &'static str,
    pub prefixable: bool,
    pub default_decimals: u8,
}

/// One term `(UnitId, exponent)` inside a compact [`Unit`] expression (2 bytes).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct UnitTerm {
    pub id: UnitId,
    pub exp: i8,
}

impl UnitTerm {
    pub const EMPTY: Self = Self {
        id: UnitId::None,
        exp: 0,
    };
}

/// Compact 8-byte `Copy` unit handle referencing static Flash metadata in `UNIT_TABLE`.
///
/// Represents either a single named catalog unit or a product/quotient of up to
/// 3 distinct catalog units with an optional integer denominator factor (e.g. `100` for `L/100km`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Unit {
    pub terms: [UnitTerm; 3],
    pub den_factor: u16,
}

#[inline]
const fn pow_f64(base: f64, exp: i8) -> f64 {
    let mut acc = 1.0;
    let n = if exp < 0 { -(exp as i16) } else { exp as i16 };
    let mut i = 0;
    while i < n {
        acc *= base;
        i += 1;
    }
    if exp < 0 {
        1.0 / acc
    } else {
        acc
    }
}

impl Unit {
    /// Construct a [`Unit`] wrapping a single catalog [`UnitId`].
    #[inline]
    pub const fn base(id: UnitId) -> Self {
        Self {
            terms: [UnitTerm { id, exp: 1 }, UnitTerm::EMPTY, UnitTerm::EMPTY],
            den_factor: 1,
        }
    }

    /// Return the static [`UnitDef`] if this is a plain single catalog unit (`exp == 1`, `den_factor == 1`).
    #[inline]
    pub fn as_single_def(self) -> Option<&'static UnitDef> {
        if self.den_factor == 1
            && self.terms[0].id != UnitId::None
            && self.terms[0].exp == 1
            && self.terms[1].id == UnitId::None
            && self.terms[2].id == UnitId::None
        {
            Some(unit_def(self.terms[0].id))
        } else {
            None
        }
    }

    /// Compute the physical [`Dimension`] of this unit.
    pub fn dimension(self) -> Dimension {
        if let Some(def) = self.as_single_def() {
            return def.dim;
        }
        let mut dim = Dimension::ZERO;
        for t in self.terms {
            if t.id != UnitId::None && t.exp != 0 {
                dim = dim.mul(unit_def(t.id).dim.pow(t.exp));
            }
        }
        dim
    }

    /// Whether metric SI auto-prefixing (`m`, `u`, `k`, `M`, ...) is valid for this unit.
    #[inline]
    pub fn is_prefixable(self) -> bool {
        self.as_single_def().map_or(false, |d| d.prefixable)
    }

    /// Default decimal places defined in YAML for this unit (1 for composed units).
    #[inline]
    pub fn default_decimals(self) -> u8 {
        self.as_single_def().map_or(1, |d| d.default_decimals)
    }

    /// Build the default [`Presentation`] for this unit.
    #[inline]
    pub fn default_presentation(self) -> Presentation {
        Presentation::new(self)
    }

    /// Convert a canonical SI value into this unit.
    pub fn from_si(self, si_value: f64) -> Option<f64> {
        if !si_value.is_finite() {
            return None;
        }
        if let Some(def) = self.as_single_def() {
            let out = match def.transform {
                Transform::Affine { scale, offset } => (si_value - offset) / scale,
                Transform::Reciprocal { scale } => {
                    if si_value == 0.0 {
                        return None;
                    }
                    scale / si_value
                }
            };
            return out.is_finite().then_some(out);
        }
        let scale = self.composite_scale()?;
        let out = si_value / scale;
        out.is_finite().then_some(out)
    }

    /// Convert a value expressed in this unit into canonical SI.
    pub fn to_si(self, value: f64) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }
        if let Some(def) = self.as_single_def() {
            let out = match def.transform {
                Transform::Affine { scale, offset } => value * scale + offset,
                Transform::Reciprocal { scale } => {
                    if value == 0.0 {
                        return None;
                    }
                    scale / value
                }
            };
            return out.is_finite().then_some(out);
        }
        let scale = self.composite_scale()?;
        let out = value * scale;
        out.is_finite().then_some(out)
    }

    fn composite_scale(self) -> Option<f64> {
        if self.den_factor == 0 {
            return None;
        }
        let mut scale = 1.0 / (self.den_factor as f64);
        for t in self.terms {
            if t.id != UnitId::None && t.exp != 0 {
                match unit_def(t.id).transform {
                    Transform::Affine { scale: s, offset } if offset == 0.0 => {
                        scale *= pow_f64(s, t.exp);
                    }
                    _ => return None,
                }
            }
        }
        scale.is_finite().then_some(scale)
    }

    /// Multiply two units algebraically (`self * rhs`), cancelling inverse terms.
    pub fn mul(self, rhs: Self) -> Result<Self, UnitError> {
        self.combine(rhs, 1)
    }

    /// Divide two units algebraically (`self / rhs`), cancelling shared terms.
    pub fn div(self, rhs: Self) -> Result<Self, UnitError> {
        self.combine(rhs, -1)
    }

    /// Compose `self / (factor * rhs)`, e.g. `LITRE.per(100, KILOMETRE)` → `"L/100km"`.
    pub fn per(self, factor: u16, rhs: Self) -> Result<Self, UnitError> {
        if factor == 0 {
            return Err(UnitError::InvalidFactorOrExponent);
        }
        let mut out = self.div(rhs)?;
        out.den_factor = out
            .den_factor
            .checked_mul(factor)
            .ok_or(UnitError::InvalidFactorOrExponent)?;
        Ok(out)
    }

    fn combine(self, rhs: Self, rhs_sign: i8) -> Result<Self, UnitError> {
        if rhs.den_factor != 1 || self.den_factor == 0 {
            return Err(UnitError::NonLinearTransform);
        }
        let mut out = [UnitTerm::EMPTY; 6];
        let mut count = 0usize;

        for (terms, sign) in [(self.terms, 1i8), (rhs.terms, rhs_sign)] {
            for t in terms {
                if t.id == UnitId::None || t.exp == 0 {
                    continue;
                }
                let def = unit_def(t.id);
                match def.transform {
                    Transform::Affine { offset, .. } if offset == 0.0 => {}
                    Transform::Affine { .. } => return Err(UnitError::NonZeroOffset),
                    Transform::Reciprocal { .. } => return Err(UnitError::NonLinearTransform),
                }
                let delta = t
                    .exp
                    .checked_mul(sign)
                    .ok_or(UnitError::InvalidFactorOrExponent)?;
                if let Some(existing) = out[..count].iter_mut().find(|x| x.id == t.id) {
                    existing.exp = existing
                        .exp
                        .checked_add(delta)
                        .ok_or(UnitError::InvalidFactorOrExponent)?;
                } else {
                    out[count] = UnitTerm {
                        id: t.id,
                        exp: delta,
                    };
                    count += 1;
                }
            }
        }

        // Compact out cancelled terms before enforcing the 3-term storage limit.
        let mut compacted = [UnitTerm::EMPTY; 3];
        let mut idx = 0usize;
        for t in out[..count].iter().copied() {
            if t.exp != 0 {
                if idx >= 3 {
                    return Err(UnitError::TooManyTerms);
                }
                compacted[idx] = t;
                idx += 1;
            }
        }

        Ok(Self {
            terms: compacted,
            den_factor: self.den_factor,
        })
    }

    /// Format this unit's symbol using either Unicode (`°C`, `m/s²`) or 7-bit ASCII (`C`, `m/s^2`).
    pub fn fmt_symbol(&self, ascii_only: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut num_written = 0usize;
        for t in self.terms {
            if t.id != UnitId::None && t.exp > 0 {
                if num_written > 0 {
                    f.write_str(if ascii_only { "*" } else { "·" })?;
                }
                let def = unit_def(t.id);
                f.write_str(if ascii_only { def.ascii_symbol } else { def.symbol })?;
                if t.exp > 1 {
                    write!(f, "^{}", t.exp)?;
                }
                num_written += 1;
            }
        }
        let has_den = self.terms.iter().any(|t| t.id != UnitId::None && t.exp < 0)
            || self.den_factor > 1;
        if has_den {
            if num_written == 0 {
                f.write_str("1")?;
            }
            f.write_str("/")?;
            if self.den_factor > 1 {
                write!(f, "{}", self.den_factor)?;
            }
            let mut den_written = 0usize;
            for t in self.terms {
                if t.id != UnitId::None && t.exp < 0 {
                    if den_written > 0 {
                        f.write_str(if ascii_only { "*" } else { "·" })?;
                    }
                    let def = unit_def(t.id);
                    f.write_str(if ascii_only { def.ascii_symbol } else { def.symbol })?;
                    let p = -(t.exp as i16);
                    if p > 1 {
                        write!(f, "^{p}")?;
                    }
                    den_written += 1;
                }
            }
        }
        Ok(())
    }

    /// Return a `Display` wrapper selecting Unicode or 7-bit ASCII symbols.
    #[inline]
    pub fn display_symbol(&self, ascii_only: bool) -> UnitSymbolDisplay<'_> {
        UnitSymbolDisplay {
            unit: self,
            ascii_only,
        }
    }
}

/// Helper implementing [`fmt::Display`] for [`Unit`] with selectable Unicode or ASCII symbols.
pub struct UnitSymbolDisplay<'a> {
    unit: &'a Unit,
    ascii_only: bool,
}

impl<'a> fmt::Display for UnitSymbolDisplay<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.unit.fmt_symbol(self.ascii_only, f)
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_symbol(false, f)
    }
}
