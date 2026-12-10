use anyhow::Result;
use futures_util::StreamExt;
use tokio::sync::watch;
pub(crate) fn start() -> (watch::Sender<bool>, watch::Receiver<bool>) {
    let (enabled, mut active) = watch::channel(false);
    let (state, observed) = watch::channel(false);
    tokio::spawn(async move {
        loop {
            if !*active.borrow_and_update() {
                if active.changed().await.is_err() {
                    break;
                }
                continue;
            }
            let _ = monitor(&mut active, &state).await;
            state.send_replace(false);
            tokio::select! {_=active.changed()=>{},_=tokio::time::sleep(std::time::Duration::from_secs(5))=>{}}
            if active.has_changed().is_err() {
                break;
            }
        }
    });
    (enabled, observed)
}
async fn monitor(enabled: &mut watch::Receiver<bool>, state: &watch::Sender<bool>) -> Result<()> {
    use tokio_tungstenite::{
        connect_async_with_config,
        tungstenite::{Message, protocol::WebSocketConfig},
    };
    let config = WebSocketConfig::default()
        .max_message_size(Some(256 * 1024))
        .max_frame_size(Some(256 * 1024));
    let (mut stream, _) = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        connect_async_with_config("ws://127.0.0.1:49124", Some(config), false),
    )
    .await??;
    loop {
        tokio::select! {
            result=enabled.changed()=>{result?;if !*enabled.borrow_and_update(){break;}},
            next=tokio::time::timeout(std::time::Duration::from_secs(5),stream.next())=>{
                match next?.transpose()? {
                    Some(Message::Text(text))=>{if let Some(value)=observation(text.as_bytes())? && *state.borrow()!=value{state.send_replace(value);}},
                    Some(Message::Close(_))|None=>break,_=>{}
                }
            }
        }
    }
    Ok(())
}
fn observation(bytes: &[u8]) -> Result<Option<bool>> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    Ok(match value["Event"].as_str() {
        Some("MatchDestroyed" | "MatchEnded" | "ReplayCreated") => Some(false),
        Some("UpdateState") => {
            let data = &value["Data"];
            let game = &data["Game"];
            Some(
                data["MatchGuid"].as_str().is_some_and(|s| !s.is_empty())
                    && game["Arena"]
                        .as_str()
                        .is_some_and(|a| a.eq_ignore_ascii_case("Labs_Utopia_P"))
                    && game["bReplay"] != true,
            )
        }
        _ => None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_live_match_on_prepared_map() {
        assert_eq!(
            observation(br#"{"Event":"UpdateState","Data":{"Game":{"Arena":"Labs_Utopia_P"}}}"#)
                .unwrap(),
            Some(false)
        );
        assert_eq!(observation(br#"{"Event":"UpdateState","Data":{"MatchGuid":"lan-match","Game":{"Arena":"Labs_Utopia_P","bReplay":false}}}"#).unwrap(),Some(true));
        assert_eq!(
            observation(br#"{"Event":"MatchDestroyed","Data":{}}"#).unwrap(),
            Some(false)
        );
    }
}
