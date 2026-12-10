use crate::Args;
use rl_platform::EngineProfile;
use rl_protocol::{
    AppCommand, ControlError, ControlResult, ErrorCode, MAX_CONTROL_BYTES, decode_operation,
};
use serde_json::{Value, json};
use std::io::Read;

pub(crate) async fn invoke(args: &Args) -> ControlResult {
    let command = decode_operation(&args.operation, arguments(args.arguments.as_deref())?)?;
    let id = args
        .request_id
        .as_deref()
        .map(uuid::Uuid::parse_str)
        .transpose()
        .map_err(|e| ControlError::new(ErrorCode::Invalid, format!("Invalid request ID: {e}")))?
        .unwrap_or_else(uuid::Uuid::new_v4);
    let profile = EngineProfile::resolve(args.profile.as_deref())
        .map_err(|e| ControlError::new(ErrorCode::Internal, format!("{e:#}")))?;
    if args.start_if_stopped {
        profile
            .call(AppCommand::Start, uuid::Uuid::new_v4())
            .await?;
    }
    profile.call(command, id).await
}

fn arguments(input: Option<&str>) -> Result<Value, ControlError> {
    let Some(input) = input else {
        return Ok(json!({}));
    };
    let value = if input == "-" {
        let mut bytes = Vec::new();
        std::io::stdin()
            .take(MAX_CONTROL_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| ControlError::new(ErrorCode::Internal, e.to_string()))?;
        if bytes.len() > MAX_CONTROL_BYTES {
            return Err(ControlError::new(
                ErrorCode::Invalid,
                "Input exceeds the request limit",
            ));
        }
        serde_json::from_slice(&bytes)
    } else {
        serde_json::from_str(input)
    };
    value.map_err(|e| ControlError::new(ErrorCode::Invalid, e.to_string()))
}
