use crate::AppCommand;
use schemars::SchemaGenerator;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// Version of the local application API. The peer protocol has an independent version.
pub const CONTROL_VERSION: u16 = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ControlRequest {
    pub version: u16,
    pub request_id: uuid::Uuid,
    pub command: AppCommand,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ControlMessage {
    Call(ControlRequest),
    Subscribe {
        version: u16,
        #[serde(default = "live_observer")]
        keep_alive: bool,
    },
}

fn live_observer() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Invalid,
    Conflict,
    Busy,
    Stopped,
    NotFound,
    Forbidden,
    Incompatible,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct ControlError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
}

impl ControlError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            retryable: code == ErrorCode::Busy,
            code,
            message: message.into(),
        }
    }
}

pub type ControlResult = Result<Value, ControlError>;

#[derive(Debug, Serialize, Deserialize)]
pub struct ControlReply {
    pub version: u16,
    pub result: ControlResult,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// Derive the public catalogue from the deserializer's tagged variants. Inline nested
/// schemas so each MCP tool and each CLI description can be consumed independently.
pub fn operations() -> &'static [OperationSpec] {
    static SPECS: LazyLock<Vec<OperationSpec>> = LazyLock::new(|| {
        let mut settings = schemars::generate::SchemaSettings::draft2020_12();
        settings.inline_subschemas = true;
        let schema = SchemaGenerator::new(settings)
            .into_root_schema_for::<AppCommand>()
            .to_value();
        schema["oneOf"]
            .as_array()
            .expect("command variants")
            .iter()
            .map(|variant| {
                let mut input = variant.clone();
                let description = input
                    .as_object_mut()
                    .unwrap()
                    .remove("description")
                    .unwrap();
                let fields = input["properties"].as_object_mut().unwrap();
                let tag = fields.remove("operation").expect("command discriminator");
                let name = tag["const"]
                    .as_str()
                    .expect("stable command name")
                    .to_owned();
                input["required"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|key| key != "operation");
                OperationSpec {
                    name,
                    description: description.as_str().unwrap().to_owned(),
                    input_schema: input,
                }
            })
            .collect()
    });
    &SPECS
}

pub fn decode_operation(name: &str, arguments: Value) -> Result<AppCommand, ControlError> {
    let mut fields: Map<String, Value> = serde_json::from_value(arguments)
        .map_err(|_| ControlError::new(ErrorCode::Invalid, "Arguments must be a JSON object"))?;
    if fields.insert("operation".into(), json!(name)).is_some() {
        return Err(ControlError::new(
            ErrorCode::Invalid,
            "Pass the operation name separately",
        ));
    }
    serde_json::from_value(Value::Object(fields))
        .map_err(|e| ControlError::new(ErrorCode::Invalid, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_no_argument_operation_enforces_its_schema_in_the_wire_request() {
        let empty = operations()
            .iter()
            .filter(|op| op.input_schema["properties"] == json!({}));
        let mut checked = Vec::new();
        for op in empty {
            let command = decode_operation(&op.name, json!({})).unwrap();
            let mut wire = json!({"version": CONTROL_VERSION, "request_id": uuid::Uuid::nil(), "command": command});
            assert_eq!(wire["command"], json!({"operation": op.name}));
            assert!(serde_json::from_value::<ControlRequest>(wire.clone()).is_ok());
            wire["command"]["unexpected"] = json!(true);
            let error = serde_json::from_value::<ControlRequest>(wire).unwrap_err();
            assert!(
                error.to_string().contains("unexpected"),
                "{}: {error}",
                op.name
            );
            assert_eq!(
                decode_operation(&op.name, json!({"unexpected": true}))
                    .unwrap_err()
                    .code,
                ErrorCode::Invalid
            );
            checked.push(op.name.as_str());
        }
        assert!(checked.contains(&"status") && checked.contains(&"shutdown"));
    }
}
