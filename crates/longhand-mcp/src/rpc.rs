//! JSON-RPC 2.0 envelopes and errors.

use serde_json::{Value, json};

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(INVALID_PARAMS, message)
    }
}

/// A message from the client, sorted by what it needs.
pub enum Incoming {
    /// A request: `id` is echoed in the response.
    Request { id: Value, method: String, params: Value },
    /// No response is expected.
    Notification,
    /// A response to something the server sent (it sends nothing that
    /// needs one, so these are ignored).
    Response,
    Invalid { id: Value, message: String },
}

impl Incoming {
    pub fn classify(message: Value) -> Self {
        let Value::Object(mut map) = message else {
            return Self::Invalid { id: Value::Null, message: "a message must be a JSON object".into() };
        };
        let id = map.remove("id");
        match map.remove("method") {
            Some(Value::String(method)) => {
                match id {
                    Some(id) => Self::Request { id, method, params: map.remove("params").unwrap_or(Value::Null) },
                    None => Self::Notification,
                }
            }
            Some(_) => Self::Invalid { id: id.unwrap_or(Value::Null), message: "`method` must be a string".into() },
            None if map.contains_key("result") || map.contains_key("error") => Self::Response,
            None => Self::Invalid { id: id.unwrap_or(Value::Null), message: "a request needs a `method`".into() },
        }
    }
}

pub fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub fn failure(id: Value, error: RpcError) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": error.code, "message": error.message } })
}
