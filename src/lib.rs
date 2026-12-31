//! Portable parts of the launcher. Windows-specific operations are isolated in the binary.
pub mod cli;
pub mod metrics;
pub mod plan;
pub mod priority;
pub mod trace;
pub type AppResult<T> = Result<T, String>;
pub mod bench;
pub mod glb;
