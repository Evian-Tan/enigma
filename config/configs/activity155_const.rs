// Activity type 155 constants: row 1 `1#10` is the currency per point of stamina.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity155Const {
    pub id: i32,
    pub value1: i32,
    pub value2: String,
}
use std::collections::HashMap;

pub struct Activity155ConstTable {
    records: Vec<Activity155Const>,
    by_id: HashMap<i32, usize>,
}

impl Activity155ConstTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity155Const> = crate::load_rows(path)?;

        let mut by_id = HashMap::with_capacity(records.len());

        for (idx, record) in records.iter().enumerate() {
            by_id.insert(record.id, idx);
        }

        Ok(Self {
            records,
            by_id,
        })
    }

    #[inline]
    pub fn get(&self, id: i32) -> Option<&Activity155Const> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity155Const> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}
