#![no_std]

//! # `units`
//!
//! Zero-allocation `#![no_std]` physical unit conversion, algebraic unit composition,
//! semantic presentation categories, and runtime preference profiles driven by YAML.
//!
//! ## Architecture
//! - **Static Flash catalog (`UNIT_TABLE` / `CATEGORY_TABLE`):** Dimensions, affine/reciprocal
//!   transforms, and symbols are generated once into `.rodata` from `data/*.yaml`.
//! - **Compact 8-byte [`Unit`] handle:** Represents base units or algebraic compositions
//!   (`div`, `mul`, `per`) of up to 3 catalog [`UnitId`] terms with automatic cancellation.
//! - **[`Presentation`]:** Wraps a [`Unit`] with decimal precision, SI auto-prefixing (`AutoSi`),
//!   rounding mode, symbol charset (`Unicode` / `Ascii`), and split `number_text`/`unit_text` formatting.
//! - **[`UnitProfile`]:** Runtime preferences (`MetricAu`, `Nautical`, `Imperial`) over
//!   semantic [`CategoryId`]s, supporting both direct units and live derived category rules.

pub mod dimension;
pub mod generated;
pub mod inline_str;
pub mod presentation;
pub mod profile;
pub mod unit;

pub use dimension::Dimension;
pub use generated::{catalog, category_def, unit_def, CategoryId, UnitId};
pub use inline_str::InlineStr;
pub use presentation::{
    FormattedMeasurement, PrefixMode, Presentation, RoundingMode, SymbolStyle,
};
pub use profile::{
    CategoryDef, CategoryExpr, CategoryOverride, CategoryRule, PresetId, PresetSpec, UnitProfile,
};
pub use unit::{Transform, Unit, UnitDef, UnitError, UnitSymbolDisplay, UnitTerm};
