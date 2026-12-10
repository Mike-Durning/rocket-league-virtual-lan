use anyhow::Result;
use redb::{Database, ReadableDatabase, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
const VALUES: TableDefinition<&str, &[u8]> = TableDefinition::new("community_v1");
pub struct Store {
    pub(crate) db: Database,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let db = Database::create(path)?;
        let write = db.begin_write()?;
        {
            write.open_table(VALUES)?;
        }
        write.commit()?;
        Ok(Self { db })
    }
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        database_operation(|| {
            let read = self.db.begin_read()?;
            let table = read.open_table(VALUES)?;
            Ok(table
                .get(key)?
                .map(|v| serde_json::from_slice(v.value()))
                .transpose()?)
        })
    }
    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        database_operation(|| {
            let bytes = serde_json::to_vec(value)?;
            let write = self.db.begin_write()?;
            {
                write.open_table(VALUES)?.insert(key, bytes.as_slice())?;
            }
            write.commit()?;
            Ok(())
        })
    }
    pub fn delete(&self, key: &str) -> Result<()> {
        database_operation(|| {
            let write = self.db.begin_write()?;
            {
                write.open_table(VALUES)?.remove(key)?;
            }
            write.commit()?;
            Ok(())
        })
    }
    pub fn prefix<T: DeserializeOwned>(&self, prefix: &str) -> Result<Vec<(String, T)>> {
        database_operation(|| {
            let read = self.db.begin_read()?;
            let table = read.open_table(VALUES)?;
            let mut out = vec![];
            for item in table.range(prefix..)? {
                let (k, v) = item?;
                if !k.value().starts_with(prefix) {
                    break;
                }
                out.push((k.value().to_string(), serde_json::from_slice(v.value())?));
                if out.len() >= 10_000 {
                    break;
                }
            }
            Ok(out)
        })
    }
}

fn database_operation<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    if tokio::runtime::Handle::try_current()
        .is_ok_and(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread)
    {
        tokio::task::block_in_place(work)
    } else {
        work()
    }
}
