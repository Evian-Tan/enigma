// Activity type 155 stage drops: per chapter, the event currency (itemId1) and a possible extra (itemId2).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity155Drop {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    #[serde(rename = "chapterId")]
    pub chapter_id: i32,
    pub id: i32,
    #[serde(rename = "itemId1")]
    pub item_id1: String,
    #[serde(rename = "itemId2")]
    pub item_id2: String,
}
use std::collections::HashMap;

pub struct Activity155DropTable {
    records: Vec<Activity155Drop>,
    by_id: HashMap<i32, usize>,
}

impl Activity155DropTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity155Drop> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&Activity155Drop> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity155Drop> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}
