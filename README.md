# `units`

A `#![no_std]`, zero-allocation Rust crate for physical unit conversions, algebraic unit composition, semantic presentation categories, and user preference profiles driven by YAML.

## Features

- **YAML-Driven Catalog (`data/units.yaml`, `data/categories.yaml`):**
  - `units-generator` validates dimensional consistency at generation time and emits static Flash `.rodata` tables (`src/generated.rs`) with zero runtime parsing overhead.
- **Compact 8-Byte `Unit` Handle:**
  - `Unit` is an 8-byte `Copy` symbolic handle (`[UnitTerm; 3]` + `den_factor: u16`) referencing `UNIT_TABLE`.
  - Supports `Affine` (`°C`, `°F`, `kPa`, `kn`, ...) and `Reciprocal` (`km/L`, `MPG` from canonical `m³/m`) transforms.
- **Runtime & `const` Unit Algebra:**
  - Compose units with `mul`, `div`, and `per` (e.g., `KILOMETRE.div(HOUR)` → `"km/h"`, `LITRE.per(100, KILOMETRE)` → `"L/100km"`, `(L/h) / (km/h)` → `"L/km"`, `(m/s) / s` → `"m/s^2"`).
  - Automatically rejects invalid combinations on affine-offset units (e.g., `CELSIUS / HOUR`).
- **`Presentation` Formatting:**
  - Builds on top of `Unit` with decimal precision, `AutoSi` metric prefixing (`p`, `n`, `µ`/`u`, `m`, `k`, `M`, `G`), `RoundingMode` (`Nearest` / `Truncate`), `SymbolStyle` (`Unicode` / `Ascii` for embedded ASCII bitmap fonts), and split `number_text` + `unit_text` output.
- **Semantic Categories & `UnitProfile`:**
  - Built-in presets (`MetricAu`, `Nautical`, `Imperial`) with algebraic category rules (e.g., changing `DistanceLarge` dynamically updates `Speed` and `FuelEconomy` unless explicitly overridden).
  - Optional `serde` feature for persisting `UnitProfile` in JSON/YAML/Flash storage.

## Quick Start

```rust
use units::{catalog, CategoryId, SymbolStyle, UnitProfile};

// Direct unit conversion & presentation
let kph = catalog::KILOMETRE.div(catalog::HOUR).unwrap();
let speed = kph.default_presentation().format_si(10.0).unwrap();
assert_eq!(speed.number_text.as_str(), "36.0");
assert_eq!(speed.unit_text.as_str(), "km/h");

// Semantic category formatting via active user profile
let profile = UnitProfile::metric_au();
let econ = profile.format_si(CategoryId::FuelEconomy, 5.0e-7).unwrap();
assert_eq!(econ.to_string(), "50.0 L/100km");

// Battery monitor Auto-SI current formatting
let curr = catalog::AMPERE
    .default_presentation()
    .with_show_plus(true)
    .with_symbol_style(SymbolStyle::Ascii)
    .format_si(0.045)
    .unwrap();
assert_eq!(curr.to_string(), "+45.00 mA");
```

## Regenerating Tables & Running Checks

```sh
# Regenerate src/generated.rs from data/units.yaml and data/categories.yaml
cargo run -p units-generator

# Verify generated code is up to date
cargo run -p units-generator -- --check

# Run unit tests (default + serde)
cargo test
cargo test --features serde

# Verify no_std compilation on embedded targets
cargo check --target thumbv7m-none-eabi --features serde
source ~/export-esp.sh && cargo +esp check -Z build-std=core --target xtensa-esp32s3-none-elf --features serde
```

> **Note on crates.io publication:** Currently named `units` locally; if publishing to crates.io where `units` is already taken, update `[package] name` in `Cargo.toml` before `cargo publish`.

## License

Dual-licensed under `MIT OR Apache-2.0`. See [LICENSE-MIT](LICENSE-MIT).
