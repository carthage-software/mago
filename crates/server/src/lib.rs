//! Editor queries and edits for a PHP codebase, without a wire protocol.
//!
//! A [`Server`] owns one loaded workspace and never touches the filesystem, so it also runs in WebAssembly. Native
//! callers use `workspace::registry::Workspaces` to route paths, share open buffers and apply disk changes.
//!
//! Every offset is a zero-based **byte** offset into a file, and every span is half-open. Frontends convert both to
//! their own positions.

#![allow(clippy::wildcard_imports)]
#![allow(clippy::exhaustive_enums)]
#![allow(clippy::pub_use)]
#![allow(clippy::similar_names)]
#![allow(clippy::single_char_lifetime_names)]

mod call_analysis;
pub mod capabilities;
pub mod diagnostics;
mod doc_names;
mod documentation;
pub mod domain;
pub mod file_analysis;
pub mod guard;
pub mod linter;
pub mod lookup;
mod matcher;
mod method_presentation;
mod resolved_names;
pub mod semantic_index;
pub mod server;
pub mod settings;
pub mod suppressions;
mod symbol_resolution;
#[cfg(test)]
mod testing;
mod variables;
#[cfg(not(target_arch = "wasm32"))]
pub mod workspace;

pub use domain::*;
pub use file_analysis::FileAnalysis;
pub use guard::GuardContext;
pub use linter::LinterContext;
pub use server::Server;
pub use settings::Excludes;
pub use settings::Features;
pub use settings::Settings;
pub use suppressions::Suppressions;
pub use symbol_resolution::resolved_symbol_name;

pub use mago_database::file::FileId;
