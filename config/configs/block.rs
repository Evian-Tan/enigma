// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    #[serde(rename = "blockType")]
    pub block_type: i32,
    pub category: Option<serde_json::Value>,
    #[serde(rename = "defineId")]
    pub define_id: i32,
    pub guid: String,
    #[serde(rename = "prefabPath")]
    pub prefab_path: String,
    #[serde(rename = "resourceIds")]
    pub resource_ids: Vec<i32>,
    #[serde(rename = "waterAreaType")]
    pub water_area_type: i32,
    #[serde(rename = "waterLink")]
    pub water_link: i32,
    #[serde(rename = "waterType")]
    pub water_type: i32,
}
pub struct BlockTable {
    records: Vec<Block>,
}

impl BlockTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Block> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Block] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Block> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}