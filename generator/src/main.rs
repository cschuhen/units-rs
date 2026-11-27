use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
struct DimYaml {
    length: i8,
    mass: i8,
    time: i8,
    current: i8,
    temperature: i8,
    amount: i8,
    luminous: i8,
    angle: i8,
}

impl DimYaml {
    fn mul(self, rhs: Self) -> Self {
        Self {
            length: self.length + rhs.length,
            mass: self.mass + rhs.mass,
            time: self.time + rhs.time,
            current: self.current + rhs.current,
            temperature: self.temperature + rhs.temperature,
            amount: self.amount + rhs.amount,
            luminous: self.luminous + rhs.luminous,
            angle: self.angle + rhs.angle,
        }
    }

    fn div(self, rhs: Self) -> Self {
        Self {
            length: self.length - rhs.length,
            mass: self.mass - rhs.mass,
            time: self.time - rhs.time,
            current: self.current - rhs.current,
            temperature: self.temperature - rhs.temperature,
            amount: self.amount - rhs.amount,
            luminous: self.luminous - rhs.luminous,
            angle: self.angle - rhs.angle,
        }
    }
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum TransformKind {
    Affine,
    Reciprocal,
}

impl Default for TransformKind {
    fn default() -> Self {
        Self::Affine
    }
}

#[derive(Debug, Deserialize)]
struct UnitYaml {
    symbol: String,
    #[serde(default)]
    ascii_symbol: Option<String>,
    #[serde(default)]
    dimension: DimYaml,
    #[serde(default)]
    transform: TransformKind,
    scale: f64,
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    prefixable: bool,
    #[serde(default = "default_decimals")]
    default_decimals: u8,
}

fn default_decimals() -> u8 {
    1
}

#[derive(Debug, Deserialize)]
struct UnitsFile {
    units: BTreeMap<String, UnitYaml>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum PrefixModeYaml {
    Fixed,
    AutoSi,
}

#[derive(Debug, Deserialize)]
struct PresetYaml {
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    expr: Option<String>,
    #[serde(default)]
    decimals: Option<u8>,
    #[serde(default)]
    prefix_mode: Option<PrefixModeYaml>,
}

#[derive(Debug, Deserialize)]
struct PresetsBlock {
    metric_au: PresetYaml,
    nautical: PresetYaml,
    imperial: PresetYaml,
}

#[derive(Debug, Deserialize)]
struct CategoryYaml {
    canonical: String,
    allowed: Vec<String>,
    presets: PresetsBlock,
}

#[derive(Debug, Deserialize)]
struct CategoriesFile {
    categories: BTreeMap<String, CategoryYaml>,
}

fn to_pascal_case(snake: &str) -> String {
    snake
        .split('_')
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = String::new();
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
enum ParsedExpr {
    Div(String, String),
    Mul(String, String),
    Per(String, u16, String),
}

fn parse_expr(s: &str) -> Result<ParsedExpr, String> {
    let trimmed = s.trim();
    if let Some((lhs, rhs)) = trimmed.split_once('/') {
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if let Some(inner) = rhs.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            if let Some((factor_str, cat_str)) = inner.split_once('*') {
                let factor: u16 = factor_str
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid factor in expr '{s}'"))?;
                if factor == 0 {
                    return Err(format!("zero factor in expr '{s}'"));
                }
                return Ok(ParsedExpr::Per(
                    lhs.to_string(),
                    factor,
                    cat_str.trim().to_string(),
                ));
            }
        }
        return Ok(ParsedExpr::Div(lhs.to_string(), rhs.to_string()));
    }
    if let Some((lhs, rhs)) = trimmed.split_once('*') {
        return Ok(ParsedExpr::Mul(
            lhs.trim().to_string(),
            rhs.trim().to_string(),
        ));
    }
    Err(format!("unsupported category expr '{s}'"))
}

fn eval_category_dim(
    cat_key: &str,
    preset_name: &str,
    categories: &BTreeMap<String, CategoryYaml>,
    units: &BTreeMap<String, UnitYaml>,
    visiting: &mut HashSet<String>,
) -> Result<DimYaml, String> {
    if !visiting.insert(cat_key.to_string()) {
        return Err(format!("cyclic category expression involving '{cat_key}'"));
    }
    let cat = categories
        .get(cat_key)
        .ok_or_else(|| format!("unknown category '{cat_key}'"))?;
    let p = match preset_name {
        "metric_au" => &cat.presets.metric_au,
        "nautical" => &cat.presets.nautical,
        "imperial" => &cat.presets.imperial,
        _ => unreachable!(),
    };
    let dim = match (&p.unit, &p.expr) {
        (Some(u), None) => units
            .get(u)
            .ok_or_else(|| format!("unknown unit '{u}' in category '{cat_key}.{preset_name}'"))?
            .dimension,
        (None, Some(expr_str)) => match parse_expr(expr_str)? {
            ParsedExpr::Div(a, b) | ParsedExpr::Per(a, _, b) => {
                let da = eval_category_dim(&a, preset_name, categories, units, visiting)?;
                let db = eval_category_dim(&b, preset_name, categories, units, visiting)?;
                da.div(db)
            }
            ParsedExpr::Mul(a, b) => {
                let da = eval_category_dim(&a, preset_name, categories, units, visiting)?;
                let db = eval_category_dim(&b, preset_name, categories, units, visiting)?;
                da.mul(db)
            }
        },
        _ => {
            return Err(format!(
                "category '{cat_key}.{preset_name}' must specify exactly one of 'unit' or 'expr'"
            ));
        }
    };
    visiting.remove(cat_key);
    Ok(dim)
}

fn fmt_dim(d: DimYaml) -> String {
    format!(
        "Dimension {{ length: {}, mass: {}, time: {}, current: {}, temperature: {}, amount: {}, luminous: {}, angle: {} }}",
        d.length, d.mass, d.time, d.current, d.temperature, d.amount, d.luminous, d.angle
    )
}

fn fmt_f64(v: f64) -> String {
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn generate_rs(units: &BTreeMap<String, UnitYaml>, categories: &BTreeMap<String, CategoryYaml>) -> Result<String, String> {
    if units.len() > 254 {
        return Err(format!(
            "too many units ({}), UnitId #[repr(u8)] supports at most 254",
            units.len()
        ));
    }
    if categories.len() > 255 {
        return Err(format!(
            "too many categories ({}), CategoryId #[repr(u8)] supports at most 255",
            categories.len()
        ));
    }

    // Validate all units.
    for (key, u) in units {
        if !u.scale.is_finite() || u.scale == 0.0 {
            return Err(format!("unit '{key}' has invalid scale {}", u.scale));
        }
        if !u.offset.is_finite() {
            return Err(format!("unit '{key}' has non-finite offset"));
        }
        if u.transform == TransformKind::Reciprocal && u.offset != 0.0 {
            return Err(format!("reciprocal unit '{key}' cannot have non-zero offset"));
        }
    }

    // Validate all categories, allowed lists, and preset expression dimensions.
    for (cat_key, cat) in categories {
        let canonical = units.get(&cat.canonical).ok_or_else(|| {
            format!("category '{cat_key}' references unknown canonical unit '{}'", cat.canonical)
        })?;
        for allowed_key in &cat.allowed {
            let u = units.get(allowed_key).ok_or_else(|| {
                format!("category '{cat_key}' references unknown allowed unit '{allowed_key}'")
            })?;
            if u.dimension != canonical.dimension {
                return Err(format!(
                    "category '{cat_key}' allowed unit '{allowed_key}' has mismatched dimension {:?} != {:?}",
                    u.dimension, canonical.dimension
                ));
            }
        }
        for preset_name in ["metric_au", "nautical", "imperial"] {
            let mut visiting = HashSet::new();
            let dim = eval_category_dim(cat_key, preset_name, categories, units, &mut visiting)?;
            if dim != canonical.dimension {
                return Err(format!(
                    "category '{cat_key}.{preset_name}' resolved dimension {:?} != canonical {:?}",
                    dim, canonical.dimension
                ));
            }
        }
    }

    let mut out = String::new();
    writeln!(
        out,
        "// @generated by `units-generator` from `data/units.yaml` and `data/categories.yaml`."
    )
    .unwrap();
    writeln!(out, "// Do not edit by hand; run `cargo run -p units-generator`.\n").unwrap();
    writeln!(out, "use crate::dimension::Dimension;").unwrap();
    writeln!(out, "use crate::presentation::PrefixMode;").unwrap();
    writeln!(
        out,
        "use crate::profile::{{CategoryDef, CategoryExpr, PresetSpec}};"
    )
    .unwrap();
    writeln!(out, "use crate::unit::{{Transform, UnitDef}};\n").unwrap();

    // UnitId enum
    writeln!(
        out,
        "/// Generated catalog unit identifier (`1..=254`; `0` is empty slot sentinel)."
    )
    .unwrap();
    writeln!(out, "#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]").unwrap();
    writeln!(
        out,
        "#[cfg_attr(feature = \"serde\", derive(serde::Serialize, serde::Deserialize))]"
    )
    .unwrap();
    writeln!(out, "#[repr(u8)]").unwrap();
    writeln!(out, "pub enum UnitId {{").unwrap();
    writeln!(out, "    None = 0,").unwrap();
    for key in units.keys() {
        writeln!(out, "    {},", to_pascal_case(key)).unwrap();
    }
    writeln!(out, "}}\n").unwrap();

    writeln!(out, "impl UnitId {{").unwrap();
    writeln!(out, "    pub const COUNT: usize = {};", units.len() + 1).unwrap();
    writeln!(out, "}}\n").unwrap();

    // UNIT_TABLE
    writeln!(
        out,
        "static UNIT_TABLE: [UnitDef; {}] = [",
        units.len() + 1
    )
    .unwrap();
    writeln!(
        out,
        "    UnitDef {{ id: UnitId::None, key: \"none\", dim: Dimension::ZERO, transform: Transform::Affine {{ scale: 1.0, offset: 0.0 }}, symbol: \"\", ascii_symbol: \"\", prefixable: false, default_decimals: 0 }},"
    )
    .unwrap();
    for (key, u) in units {
        let variant = to_pascal_case(key);
        let ascii = u.ascii_symbol.as_deref().unwrap_or(&u.symbol);
        let transform = match u.transform {
            TransformKind::Affine => format!(
                "Transform::Affine {{ scale: {}, offset: {} }}",
                fmt_f64(u.scale),
                fmt_f64(u.offset)
            ),
            TransformKind::Reciprocal => {
                format!("Transform::Reciprocal {{ scale: {} }}", fmt_f64(u.scale))
            }
        };
        writeln!(
            out,
            "    UnitDef {{ id: UnitId::{variant}, key: {key:?}, dim: {}, transform: {transform}, symbol: {:?}, ascii_symbol: {:?}, prefixable: {}, default_decimals: {} }},",
            fmt_dim(u.dimension),
            u.symbol,
            ascii,
            u.prefixable,
            u.default_decimals,
        )
        .unwrap();
    }
    writeln!(out, "];\n").unwrap();

    writeln!(out, "#[inline]").unwrap();
    writeln!(out, "pub const fn unit_def(id: UnitId) -> &'static UnitDef {{").unwrap();
    writeln!(out, "    &UNIT_TABLE[id as usize]").unwrap();
    writeln!(out, "}}\n").unwrap();

    // catalog constants
    writeln!(
        out,
        "/// Predefined `const` [`Unit`] handles matching YAML catalog entries."
    )
    .unwrap();
    writeln!(out, "pub mod catalog {{").unwrap();
    writeln!(out, "    use super::UnitId;").unwrap();
    writeln!(out, "    use crate::unit::Unit;\n").unwrap();
    for key in units.keys() {
        let const_name = key.to_ascii_uppercase();
        let variant = to_pascal_case(key);
        writeln!(
            out,
            "    pub const {const_name}: Unit = Unit::base(UnitId::{variant});"
        )
        .unwrap();
    }
    writeln!(out, "}}\n").unwrap();

    // CategoryId enum
    writeln!(out, "/// Generated semantic presentation category identifier.").unwrap();
    writeln!(out, "#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]").unwrap();
    writeln!(
        out,
        "#[cfg_attr(feature = \"serde\", derive(serde::Serialize, serde::Deserialize))]"
    )
    .unwrap();
    writeln!(out, "#[repr(u8)]").unwrap();
    writeln!(out, "pub enum CategoryId {{").unwrap();
    for (idx, key) in categories.keys().enumerate() {
        writeln!(out, "    {} = {idx},", to_pascal_case(key)).unwrap();
    }
    writeln!(out, "}}\n").unwrap();

    writeln!(out, "impl CategoryId {{").unwrap();
    writeln!(out, "    pub const COUNT: usize = {};", categories.len()).unwrap();
    writeln!(out, "    pub const ALL: &'static [CategoryId] = &[").unwrap();
    for key in categories.keys() {
        writeln!(out, "        CategoryId::{},", to_pascal_case(key)).unwrap();
    }
    writeln!(out, "    ];\n").unwrap();
    writeln!(out, "    #[inline]").unwrap();
    writeln!(out, "    pub const fn dimension(self) -> Dimension {{").unwrap();
    writeln!(out, "        category_def(self).canonical_dim").unwrap();
    writeln!(out, "    }}\n").unwrap();
    writeln!(out, "    #[inline]").unwrap();
    writeln!(out, "    pub const fn key(self) -> &'static str {{").unwrap();
    writeln!(out, "        category_def(self).key").unwrap();
    writeln!(out, "    }}").unwrap();
    writeln!(out, "}}\n").unwrap();

    let fmt_preset = |p: &PresetYaml| -> Result<String, String> {
        let (rule_str, default_dec, default_pm) = match (&p.unit, &p.expr) {
            (Some(u_key), None) => {
                let u = &units[u_key];
                let pm = if u.prefixable {
                    "PrefixMode::AutoSi"
                } else {
                    "PrefixMode::Fixed"
                };
                (
                    format!("CategoryExpr::Direct(UnitId::{})", to_pascal_case(u_key)),
                    u.default_decimals,
                    pm,
                )
            }
            (None, Some(expr_str)) => {
                let rule = match parse_expr(expr_str)? {
                    ParsedExpr::Div(a, b) => format!(
                        "CategoryExpr::Div(CategoryId::{}, CategoryId::{})",
                        to_pascal_case(&a),
                        to_pascal_case(&b)
                    ),
                    ParsedExpr::Mul(a, b) => format!(
                        "CategoryExpr::Mul(CategoryId::{}, CategoryId::{})",
                        to_pascal_case(&a),
                        to_pascal_case(&b)
                    ),
                    ParsedExpr::Per(a, f, b) => format!(
                        "CategoryExpr::Per(CategoryId::{}, {f}, CategoryId::{})",
                        to_pascal_case(&a),
                        to_pascal_case(&b)
                    ),
                };
                (rule, 1, "PrefixMode::Fixed")
            }
            _ => unreachable!(),
        };
        let dec = p.decimals.unwrap_or(default_dec);
        let pm = match p.prefix_mode {
            Some(PrefixModeYaml::Fixed) => "PrefixMode::Fixed",
            Some(PrefixModeYaml::AutoSi) => "PrefixMode::AutoSi",
            None => default_pm,
        };
        Ok(format!(
            "PresetSpec {{ rule: {rule_str}, decimals: {dec}, prefix_mode: {pm} }}"
        ))
    };

    writeln!(
        out,
        "static CATEGORY_TABLE: [CategoryDef; {}] = [",
        categories.len()
    )
    .unwrap();
    for (cat_key, cat) in categories {
        let variant = to_pascal_case(cat_key);
        let canonical_dim = fmt_dim(units[&cat.canonical].dimension);
        let allowed_items: Vec<String> = cat
            .allowed
            .iter()
            .map(|u| format!("UnitId::{}", to_pascal_case(u)))
            .collect();
        let m_au = fmt_preset(&cat.presets.metric_au)?;
        let naut = fmt_preset(&cat.presets.nautical)?;
        let imp = fmt_preset(&cat.presets.imperial)?;
        writeln!(
            out,
            "    CategoryDef {{\n        id: CategoryId::{variant},\n        key: {cat_key:?},\n        canonical_dim: {canonical_dim},\n        allowed: &[{}],\n        metric_au: {m_au},\n        nautical: {naut},\n        imperial: {imp},\n    }},",
            allowed_items.join(", ")
        )
        .unwrap();
    }
    writeln!(out, "];\n").unwrap();

    writeln!(out, "#[inline]").unwrap();
    writeln!(
        out,
        "pub const fn category_def(id: CategoryId) -> &'static CategoryDef {{"
    )
    .unwrap();
    writeln!(out, "    &CATEGORY_TABLE[id as usize]").unwrap();
    writeln!(out, "}}").unwrap();

    Ok(out)
}

fn find_crate_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let check_only = std::env::args().any(|a| a == "--check");
    let root = find_crate_root();

    let units_yaml = fs::read_to_string(root.join("data/units.yaml"))?;
    let cats_yaml = fs::read_to_string(root.join("data/categories.yaml"))?;

    let units_file: UnitsFile = serde_yaml::from_str(&units_yaml)?;
    let cats_file: CategoriesFile = serde_yaml::from_str(&cats_yaml)?;

    let generated = generate_rs(&units_file.units, &cats_file.categories)
        .map_err(|e| format!("validation error: {e}"))?;
    let out_path = root.join("src/generated.rs");

    if check_only {
        let existing = fs::read_to_string(&out_path)?;
        if existing != generated {
            return Err("src/generated.rs is out of date; run `cargo run -p units-generator`".into());
        }
        println!("units-generator: src/generated.rs is up to date.");
    } else {
        fs::write(&out_path, generated)?;
        println!(
            "units-generator: wrote {} ({} units, {} categories).",
            out_path.display(),
            units_file.units.len(),
            cats_file.categories.len()
        );
    }
    Ok(())
}
