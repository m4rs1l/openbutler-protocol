//! The identity family's request payloads: device sessions first, with
//! user/keys/auth actions joining as their dispatch arms adopt typed
//! parsing.

use serde_json::{Map, Value};

use crate::error::ValidationError;
use crate::payload::require_string;

use super::Payload;

/// `device.list` carries no payload fields; the connection's account is
/// the only input. Braced (not unit) so the JSON Schema reads as an
/// empty object, which is what travels on the wire.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct DeviceListPayload {}

impl Payload for DeviceListPayload {
    fn parse(_payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {})
    }
}

/// `device.revoke`: the device session to revoke.
#[derive(schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
#[schemars(rename_all = "camelCase")]
pub struct DeviceRevokePayload {
    pub session_id: String,
}

impl Payload for DeviceRevokePayload {
    fn parse(payload: &Map<String, Value>) -> Result<Self, ValidationError> {
        Ok(Self {
            session_id: require_string(payload.get("sessionId"), "sessionId", 64)?,
        })
    }
}
