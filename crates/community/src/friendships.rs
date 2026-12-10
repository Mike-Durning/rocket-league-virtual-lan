use anyhow::{Result, ensure};
use redb::{ReadableTable, TableDefinition};
use rl_protocol::{FriendAction, FriendRecord};
const VALUES: TableDefinition<&str, &[u8]> = TableDefinition::new("community_v1");
impl crate::store::Store {
    pub fn friendship(&self, id: &str, action: FriendAction) -> Result<()> {
        ensure!(
            action.identity.len() == 64
                && hex::decode(&action.identity)?.len() == 32
                && action.identity != id,
            "Invalid friend identity"
        );
        let mine = format!("friend:{id}:{}", action.identity);
        let theirs = format!("friend:{}:{id}", action.identity);
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(VALUES)?;
            let read = |key: &str| -> Result<Option<FriendRecord>> {
                Ok(table
                    .get(key)?
                    .map(|v| serde_json::from_slice(v.value()))
                    .transpose()?)
            };
            let current = read(&mine)?;
            let other = read(&theirs)?;
            let other_blocked = other.as_ref().is_some_and(|v| v.status == "blocked");
            let mut mine_status = None;
            let mut their_status = None;
            match action.action.as_str() {
                "request" => {
                    ensure!(!other_blocked, "Friend request unavailable");
                    ensure!(
                        current.as_ref().is_none_or(|v| v.status != "accepted"),
                        "Already friends"
                    );
                    for who in [id, action.identity.as_str()] {
                        let prefix = format!("friend:{who}:");
                        let count = table
                            .range(prefix.as_str()..)?
                            .take_while(|item| {
                                item.as_ref()
                                    .is_ok_and(|(k, _)| k.value().starts_with(&prefix))
                            })
                            .take(256)
                            .count();
                        ensure!(count < 256, "Friend limit reached");
                    }
                    mine_status = Some("outgoing");
                    their_status = Some("incoming");
                }
                "accept" => {
                    ensure!(
                        !other_blocked
                            && current.as_ref().is_some_and(|v| v.status == "incoming")
                            && other.as_ref().is_some_and(|v| v.status == "outgoing"),
                        "No incoming request"
                    );
                    mine_status = Some("accepted");
                    their_status = Some("accepted");
                }
                "remove" => {}
                "block" => mine_status = Some("blocked"),
                _ => anyhow::bail!("Unknown friend action"),
            }
            match mine_status {
                Some(status) => {
                    table.insert(
                        mine.as_str(),
                        serde_json::to_vec(&FriendRecord {
                            identity: action.identity,
                            status: status.into(),
                        })?
                        .as_slice(),
                    )?;
                }
                None => {
                    table.remove(mine.as_str())?;
                }
            }
            if !other_blocked {
                match their_status {
                    Some(status) => {
                        table.insert(
                            theirs.as_str(),
                            serde_json::to_vec(&FriendRecord {
                                identity: id.into(),
                                status: status.into(),
                            })?
                            .as_slice(),
                        )?;
                    }
                    None => {
                        table.remove(theirs.as_str())?;
                    }
                }
            }
        }
        write.commit()?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removal_cannot_erase_the_other_players_block() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::store::Store::open(&dir.path().join("db")).unwrap();
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let action = |identity: String, action: &str| FriendAction {
            identity,
            action: action.into(),
        };
        store.friendship(&a, action(b.clone(), "block")).unwrap();
        store.friendship(&b, action(a.clone(), "remove")).unwrap();
        assert!(store.friendship(&b, action(a.clone(), "request")).is_err());
        assert_eq!(
            store
                .get::<FriendRecord>(&format!("friend:{a}:{b}"))
                .unwrap()
                .unwrap()
                .status,
            "blocked"
        );
        store.friendship(&a, action(b.clone(), "remove")).unwrap();
        store.friendship(&b, action(a.clone(), "request")).unwrap();
        store.friendship(&a, action(b.clone(), "accept")).unwrap();
        assert_eq!(
            store
                .get::<FriendRecord>(&format!("friend:{a}:{b}"))
                .unwrap()
                .unwrap()
                .status,
            "accepted"
        );
    }
}
