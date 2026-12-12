//! Rates for the random reward groups (RANDOM and WEIGHT in reward.json).
//!
//! The client data only labels each row (大概率, 概率, 极小概率, ...); the official
//! weights live on the official server. These rates are this server's own choice. They
//! sit in drop_rates.toml beside config.toml, so tools that rewrite config.toml never
//! touch them.

use serde::{Deserialize, Deserializer, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const FILE_NAME: &str = "drop_rates.toml";

const TEMPLATE: &str = r#"# 随机掉落设置（本服自定，和 config.toml 分开放）
# 改完重启 gameserver 生效。删掉这个文件，下次启动会按默认值重新生成。

# 主线关卡的随机掉落总开关。false = 和以前一样，概率掉落一概不发（随机包裹不受影响）
stage_drops = true

# 可能为空的格子（一星格、二星格、额外奖励格等）：
#   "suffix" = 按组名后缀决定出东西的概率（_6 = 60%，_2 = 20%；没有后缀时空格算一个选项）
#   "always" = 每次都出
slot_mode = "suffix"

# 单独判定的物品：每次战斗单独掷一次，填百分比 0–100
[chance]
dagailv = 80       # 大概率
gailv = 50         # 概率
jixiaogailv = 20   # 极小概率（厄险 7 关的四星）

# 「一组里抽一个」时各标签的权重，只比大小。
# 厄险的三星/一星二选一：都填 1 就各一半；大概率 2、概率 1 时三星约 1/3
[weight]
dagailv = 1
gailv = 1
"#;

static RATES: OnceLock<DropRates> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DropRates {
    /// Roll the RANDOM and WEIGHT groups of main-story stage clears.
    pub stage_drops: bool,
    /// How WEIGHT groups that contain an empty row decide whether they give anything.
    pub slot_mode: SlotMode,
    /// Percent chance for a RANDOM row, by label.
    pub chance: Chances,
    /// Relative weight of a row inside a WEIGHT group, by label.
    pub weight: Weights,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotMode {
    /// The trailing number of the group name is the chance in tenths ("normal_mid_6" = 60%).
    /// Without one, the empty row counts as one option among the rows.
    Suffix,
    /// The empty row is never picked.
    Always,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chances {
    #[serde(deserialize_with = "number")]
    pub dagailv: f64,
    #[serde(deserialize_with = "number")]
    pub gailv: f64,
    #[serde(deserialize_with = "number")]
    pub jixiaogailv: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weights {
    #[serde(deserialize_with = "number")]
    pub dagailv: f64,
    #[serde(deserialize_with = "number")]
    pub gailv: f64,
}

impl Default for DropRates {
    fn default() -> Self {
        Self {
            stage_drops: true,
            slot_mode: SlotMode::Suffix,
            chance: Chances::default(),
            weight: Weights::default(),
        }
    }
}

impl Default for Chances {
    fn default() -> Self {
        Self {
            dagailv: 80.0,
            gailv: 50.0,
            jixiaogailv: 20.0,
        }
    }
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            dagailv: 1.0,
            gailv: 1.0,
        }
    }
}

impl DropRates {
    /// Probability (0 to 1) that a RANDOM row with this label drops. Fixed rows always
    /// drop; labels without a setting of their own use the 概率 chance.
    pub fn chance(&self, label: &str) -> f64 {
        let percent = match label {
            "guding" => 100.0,
            "dagailv" => self.chance.dagailv,
            "jixiaogailv" => self.chance.jixiaogailv,
            _ => self.chance.gailv,
        };
        let chance = percent / 100.0;
        if chance.is_finite() {
            chance.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Relative weight of a row with this label inside a WEIGHT group. Labels without a
    /// setting of their own weigh 1.
    pub fn weight(&self, label: &str) -> f64 {
        let weight = match label {
            "dagailv" => self.weight.dagailv,
            "gailv" => self.weight.gailv,
            _ => 1.0,
        };
        if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            0.0
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "stage drops {}; chance dagailv {}% / gailv {}% / jixiaogailv {}%; weight dagailv {} : gailv {}; empty slots {}",
            if self.stage_drops { "on" } else { "off" },
            self.chance.dagailv,
            self.chance.gailv,
            self.chance.jixiaogailv,
            self.weight.dagailv,
            self.weight.gailv,
            match self.slot_mode {
                SlotMode::Suffix => "by suffix",
                SlotMode::Always => "always give",
            },
        )
    }
}

pub fn parse(text: &str) -> Result<DropRates, toml::de::Error> {
    toml::from_str(text)
}

/// drop_rates.toml beside the config.toml the server loads.
pub fn default_path() -> PathBuf {
    crate::config_path()
        .parent()
        .map(|dir| dir.join(FILE_NAME))
        .unwrap_or_else(|| PathBuf::from(FILE_NAME))
}

/// Reads the rates, writing the default file first when there is none. A file that does
/// not parse falls back to the defaults with a warning instead of stopping the server.
pub fn load_or_create(path: &Path) -> DropRates {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text).unwrap_or_else(|error| {
            tracing::warn!(
                "{} is not valid, using the default drop rates: {error}",
                path.display()
            );
            DropRates::default()
        }),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if let Err(error) = fs::write(path, TEMPLATE) {
                tracing::warn!("Could not write {}: {error}", path.display());
            }
            DropRates::default()
        }
        Err(error) => {
            tracing::warn!(
                "Could not read {}, using the default drop rates: {error}",
                path.display()
            );
            DropRates::default()
        }
    }
}

pub fn init(rates: DropRates) {
    let _ = RATES.set(rates);
}

/// The rates set at startup, or the defaults when none were set.
pub fn get() -> &'static DropRates {
    RATES.get_or_init(DropRates::default)
}

fn number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Integer(i64),
        Float(f64),
    }

    Ok(match Number::deserialize(deserializer)? {
        Number::Integer(value) => value as f64,
        Number::Float(value) => value,
    })
}

#[cfg(test)]
mod tests;
