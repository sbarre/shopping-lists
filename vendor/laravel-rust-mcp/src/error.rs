use std::fmt;

use laravel::validation::InvalidInput;
use rmcp::ErrorData;
use rmcp::model::{CallToolResult, ContentBlock, ErrorCode};
use serde_json::json;

/// Arguments that don't decode into a tool's or prompt's input type.
#[derive(Debug)]
pub(crate) struct InvalidArguments(pub(crate) String);

impl fmt::Display for InvalidArguments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "The arguments are invalid: {}", self.0)
    }
}

impl std::error::Error for InvalidArguments {}

/// The message a client may see for `error`. A `4xx` error's message is for the client, as an
/// HTTP response's is. A server error's message is only shown in debug mode, and the error is
/// reported.
pub(crate) fn message(error: &laravel::Error) -> String {
    if error.status().is_server_error() {
        laravel::report(error.clone());
        if !laravel::config().app.debug {
            return "Server Error".to_owned();
        }
    }

    error.to_string()
}

/// A failed tool call, as a result the model reads, so it can correct its arguments or tell the
/// user what went wrong. Validation errors list each field's messages.
pub(crate) fn tool_error(error: &laravel::Error) -> CallToolResult {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        return CallToolResult::structured_error(json!({
            "message": "The given data was invalid.",
            "errors": invalid,
        }));
    }

    CallToolResult::error(vec![ContentBlock::text(message(error))])
}

/// A failed request other than a tool call, as a protocol error.
pub(crate) fn protocol_error(error: &laravel::Error) -> ErrorData {
    let status = error.status();
    let code = match status.as_u16() {
        404 => ErrorCode::RESOURCE_NOT_FOUND,
        400 | 422 => ErrorCode::INVALID_PARAMS,
        _ if status.is_client_error() => ErrorCode::INVALID_REQUEST,
        _ => ErrorCode::INTERNAL_ERROR,
    };
    let data = error
        .downcast_ref::<InvalidInput>()
        .map(|invalid| json!({ "errors": invalid }));

    ErrorData::new(code, message(error), data)
}
