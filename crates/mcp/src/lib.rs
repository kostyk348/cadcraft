//! # DOCC contract
//! - **Class:** streamable
//! - **Purpose:** MCP JSON-RPC 2.0 over stdio: tools and resources bridged to a headless Session or a running app's control port.
//! - **Non-goals:** no drawing logic of its own; no file access outside the automation roots; no GUI.
//! - **Invariants:** refuses to start without --automation-read-root and --automation-write-root; connected and bridged modes verify the app enforces the same roots; every tool maps to an engine or control method (the same code as the GUI).
//! - **Complexity & budget:** per-request O(payload); line-delimited and bounded by the transport; one request at a time.
//! - **Ownership & residency:** owns the Headless session or the remote connection; no global state.
//! - **Thread-safety & degradation:** runs on its own stdin/stdout loop; malformed JSON returns a JSON-RPC error, never exits; transport errors end the session cleanly.

//! CADCraft MCP server.
//!
//! JSON-RPC 2.0 over stdio (newline-delimited), implementing the MCP lifecycle, tools and
//! resources. Tools map onto the app's control-channel methods, served either by a headless
//! [`Headless`] session in-process or by a running app through its loopback control port
//! ([`Remote`]). Agents can type at the command line exactly like a user (`command_line`), call
//! any command with JSON (`execute`), inspect the drawing and render it to a PNG.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod args;
mod backend;
pub mod control_token;
pub mod live;
mod server;
mod tools;

pub use backend::{Backend, Headless, Remote};
pub use live::{Live, LiveConfig};
pub use server::{PROTOCOL_VERSION, Server};

#[cfg(test)]
mod tests;
