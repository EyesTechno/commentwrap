//! Wraps the code comments that are too long. `main.rs` is the program, and `wasm.rs` what a web page
//! uses.

mod block;
mod code;
mod commented;
mod directive;
mod docstring;
pub mod editorconfig;
pub mod files;
mod gitignore;
mod glob;
pub mod language;
pub mod options;
mod prose;
pub mod rewrite;
mod scan;
mod sentence;
mod shape;
mod stable;
#[cfg(target_arch = "wasm32")]
mod wasm;
mod words;
pub mod wrap;
