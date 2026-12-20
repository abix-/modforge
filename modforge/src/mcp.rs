//! A Model Context Protocol server over the op registry, so an agent such
//! as Claude Code calls a running game's ops as its own tools. Two tools,
//! the ones jbot's MCP server (rmcp) gives over its registry: `ops` lists
//! every op, `op` runs one by name with its JSON arguments.
//!
//! Streamable HTTP, stateless (MCP 2025-06-18 "Streamable HTTP"): every
//! POST is one JSON-RPC message, answered with one JSON body, and a
//! notification with 202 and no body. No session is kept, so a client
//! keeps working across a restart of the game, as jbot's does.
//! Synchronous over [`crate::server::spawn`], its own listener thread, no
//! async runtime. Connect with
//! `claude mcp add --transport http <name> http://127.0.0.1:<port>/mcp`.

use crate::ops::OP_REGISTRY;

/// Serve the op registry as MCP tools on `127.0.0.1:<port>/mcp`. `name`
/// is the server's name the client shows.
pub fn serve<L>(port: u16, name: &'static str, thread_name: &'static str, on_log: L)
where
    L: Fn(&str) + Send + 'static,
{
    crate::server::spawn(
        crate::server::Config { port, endpoint: "/mcp", thread_name, auth_token: None },
        move |body| answer(body, name),
        on_log,
    );
}

/// The answer to one POSTed JSON-RPC message: its response's bytes, or no
/// bytes for a notification (the listener answers 202).
pub fn answer(body: &str, name: &str) -> Vec<u8> {
    OP_REGISTRY
        .to_mcp_server(
            name,
            env!("CARGO_PKG_VERSION"),
            "ops lists every op the game has registered with its arguments and what it does; op runs one by name with its arguments as a JSON object.",
        )
        .handle_json(body)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as Json, json};

    fn asked(body: Json) -> Json {
        serde_json::from_slice(&answer(&body.to_string(), "test")).unwrap()
    }

    #[test]
    fn a_notification_is_not_answered() {
        assert!(answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, "test").is_empty());
    }

    #[test]
    fn op_runs_a_registered_op() {
        OP_REGISTRY.register(crate::ops::OpDef::new("mcp_echo", "echo", "{}", |args| Ok(args.clone())));
        let r = asked(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "op", "arguments": {"name": "mcp_echo", "args": {"a": 1}}}}));
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["isError"], false);
        assert_eq!(serde_json::from_str::<Json>(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap(), json!({"a": 1}));
        let r = asked(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "op", "arguments": {"name": "no_such_op"}}}));
        assert_eq!(r["result"]["isError"], true);
    }
}
