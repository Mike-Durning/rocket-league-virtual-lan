use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use rl_protocol::*;
#[tokio::test]
async fn rejects_unsigned_profile_mutations_and_accepts_signed_identity() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let config = rl_community::ServerConfig {
        name: "Test community".into(),
        bind: "127.0.0.1:0".parse()?,
        public_url: "http://127.0.0.1".into(),
        database: temp.path().join("community.redb"),
        tls_cert: None,
        tls_key: None,
        relay_url: None,
        relay_bind: None,
        relay_tls_bind: None,
        relay_quic_bind: None,
        administrators: vec![],
        catalog: vec![],
        discord_client_id: None,
        discord_client_secret: None,
    };
    let state = rl_community::Community::new(config)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server =
        tokio::spawn(async move { axum::serve(listener, rl_community::router(state)).await });
    let base = format!("http://{address}");
    let client = reqwest::Client::new();
    assert_eq!(
        client
            .post(format!("{base}/v1/profile"))
            .body("{}")
            .send()
            .await?
            .status(),
        reqwest::StatusCode::BAD_REQUEST
    );
    let key = SigningKey::from_bytes(&[5; 32]);
    let identity = hex::encode(key.verifying_key().to_bytes());
    let challenge: Challenge = client
        .get(format!("{base}/v1/challenge/{identity}"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let body = serde_json::to_vec(&Profile {
        identity: String::new(),
        name: "Verified Player".into(),
        discord_id: Some("forged-discord-id".into()),
    })?;
    let signature = STANDARD.encode(
        key.sign(&auth_payload(
            "POST",
            "/v1/profile",
            &challenge.nonce,
            &body,
        ))
        .to_bytes(),
    );
    let response = client
        .post(format!("{base}/v1/profile"))
        .header("x-rl-identity", &identity)
        .header("x-rl-nonce", &challenge.nonce)
        .header("x-rl-signature", &signature)
        .body(body.clone())
        .send()
        .await?;
    let profile: Profile = response.error_for_status()?.json().await?;
    assert_eq!(profile.identity, identity);
    assert_eq!(profile.name, "Verified Player");
    assert_eq!(profile.discord_id, None);
    let replay = client
        .post(format!("{base}/v1/profile"))
        .header("x-rl-identity", identity)
        .header("x-rl-nonce", challenge.nonce)
        .header("x-rl-signature", signature)
        .body(body)
        .send()
        .await?;
    assert_eq!(replay.status(), reqwest::StatusCode::BAD_REQUEST);
    server.abort();
    Ok(())
}
