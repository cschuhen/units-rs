use crate::dimension::Dimension;
use crate::generated::{category_def, CategoryId, UnitId};
use crate::presentation::{FormattedMeasurement, PrefixMode, Presentation, RoundingMode, SymbolStyle};
use crate::unit::{Unit, UnitError};

/// Built-in regional/domain unit profile presets.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PresetId {
    MetricAu,
    Nautical,
    Imperial,
}

/// Static algebraic expression describing a category's default unit in a preset.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CategoryExpr {
    Direct(UnitId),
    Div(CategoryId, CategoryId),
    Mul(CategoryId, CategoryId),
    Per(CategoryId, u16, CategoryId),
}

/// Preset defaults for a single semantic category.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PresetSpec {
    pub rule: CategoryExpr,
    pub decimals: u8,
    pub prefix_mode: PrefixMode,
}

/// Static metadata for a semantic category (stored in Flash `.rodata`).
#[derive(Copy, Clone, Debug)]
pub struct CategoryDef {
    pub id: CategoryId,
    pub key: &'static str,
    pub canonical_dim: Dimension,
    pub allowed: &'static [UnitId],
    pub metric_au: PresetSpec,
    pub nautical: PresetSpec,
    pub imperial: PresetSpec,
}

impl CategoryDef {
    #[inline]
    pub const fn preset(&self, preset: PresetId) -> &PresetSpec {
        match preset {
            PresetId::MetricAu => &self.metric_au,
            PresetId::Nautical => &self.nautical,
            PresetId::Imperial => &self.imperial,
        }
    }
}

/// Per-category runtime unit selection in [`UnitProfile`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CategoryRule {
    /// Follow the active preset (including dynamic algebraic rules like `distance_large / time_hours`).
    PresetDefault,
    /// User-pinned unit overriding the preset rule.
    Explicit(Unit),
}

/// Per-category user customization inside [`UnitProfile`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CategoryOverride {
    pub rule: CategoryRule,
    pub decimals: Option<u8>,
    pub prefix_mode: Option<PrefixMode>,
}

impl CategoryOverride {
    pub const DEFAULT: Self = Self {
        rule: CategoryRule::PresetDefault,
        decimals: None,
        prefix_mode: None,
    };
}

/// Runtime user unit preference profile (`no_std`, zero allocation, serializable).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct UnitProfile {
    pub base_preset: PresetId,
    entries: [CategoryOverride; CategoryId::COUNT],
    pub rounding: RoundingMode,
    pub symbol_style: SymbolStyle,
}

impl Default for UnitProfile {
    fn default() -> Self {
        Self::metric_au()
    }
}

impl UnitProfile {
    /// Construct a profile initialized to `base_preset` with no per-category overrides.
    pub const fn from_preset(base_preset: PresetId) -> Self {
        Self {
            base_preset,
            entries: [CategoryOverride::DEFAULT; CategoryId::COUNT],
            rounding: RoundingMode::Nearest,
            symbol_style: SymbolStyle::Unicode,
        }
    }

    #[inline]
    pub const fn metric_au() -> Self {
        Self::from_preset(PresetId::MetricAu)
    }

    #[inline]
    pub const fn nautical() -> Self {
        Self::from_preset(PresetId::Nautical)
    }

    #[inline]
    pub const fn imperial() -> Self {
        Self::from_preset(PresetId::Imperial)
    }

    /// Override a category's target unit after verifying dimensional compatibility.
    pub fn set_unit(&mut self, cat: CategoryId, unit: Unit) -> Result<(), UnitError> {
        if unit.dimension() != cat.dimension() {
            return Err(UnitError::DimensionMismatch);
        }
        self.entries[cat as usize].rule = CategoryRule::Explicit(unit);
        Ok(())
    }

    /// Reset a category back to its preset/derived default.
    pub fn clear_unit_override(&mut self, cat: CategoryId) {
        self.entries[cat as usize].rule = CategoryRule::PresetDefault;
    }

    pub fn set_decimals(&mut self, cat: CategoryId, decimals: Option<u8>) {
        self.entries[cat as usize].decimals = decimals;
    }

    pub fn set_prefix_mode(&mut self, cat: CategoryId, mode: Option<PrefixMode>) {
        self.entries[cat as usize].prefix_mode = mode;
    }

    pub fn get_override(&self, cat: CategoryId) -> CategoryOverride {
        self.entries[cat as usize]
    }

    /// Resolve the effective [`Unit`] for `cat`, evaluating derived category expressions dynamically.
    pub fn resolve_unit(&self, cat: CategoryId) -> Result<Unit, UnitError> {
        self.resolve_unit_depth(cat, 0)
    }

    fn resolve_unit_depth(&self, cat: CategoryId, depth: u8) -> Result<Unit, UnitError> {
        if depth > 8 {
            return Err(UnitError::CyclicCategory);
        }
        let entry = self.entries[cat as usize];
        match entry.rule {
            CategoryRule::Explicit(unit) => Ok(unit),
            CategoryRule::PresetDefault => {
                let spec = category_def(cat).preset(self.base_preset);
                match spec.rule {
                    CategoryExpr::Direct(id) => Ok(Unit::base(id)),
                    CategoryExpr::Div(lhs, rhs) => {
                        let a = self.resolve_unit_depth(lhs, depth + 1)?;
                        let b = self.resolve_unit_depth(rhs, depth + 1)?;
                        a.div(b)
                    }
                    CategoryExpr::Mul(lhs, rhs) => {
                        let a = self.resolve_unit_depth(lhs, depth + 1)?;
                        let b = self.resolve_unit_depth(rhs, depth + 1)?;
                        a.mul(b)
                    }
                    CategoryExpr::Per(lhs, factor, rhs) => {
                        let a = self.resolve_unit_depth(lhs, depth + 1)?;
                        let b = self.resolve_unit_depth(rhs, depth + 1)?;
                        a.per(factor, b)
                    }
                }
            }
        }
    }

    /// Resolve the effective [`Presentation`] for `cat` under this profile.
    pub fn resolve(&self, cat: CategoryId) -> Result<Presentation, UnitError> {
        let unit = self.resolve_unit(cat)?;
        let entry = self.entries[cat as usize];
        let spec = category_def(cat).preset(self.base_preset);

        let decimals = entry.decimals.unwrap_or(spec.decimals);
        let prefix_mode = entry.prefix_mode.unwrap_or_else(|| {
            if unit.is_prefixable() {
                spec.prefix_mode
            } else {
                PrefixMode::Fixed
            }
        });

        Ok(unit
            .default_presentation()
            .with_decimals(decimals)
            .with_prefix_mode(prefix_mode)
            .with_rounding(self.rounding)
            .with_symbol_style(self.symbol_style))
    }

    /// Resolve `cat` and format `si_value` into [`FormattedMeasurement`].
    pub fn format_si(&self, cat: CategoryId, si_value: f64) -> Option<FormattedMeasurement> {
        let pres = self.resolve(cat).ok()?;
        pres.format_si(si_value)
    }
}
