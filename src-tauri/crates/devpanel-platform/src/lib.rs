//! Cross-platform OS abstraction layer.
//!
//! All `#[cfg(target_os = "...")]` modules are isolated strictly inside this crate.

pub mod error;
pub mod hosts;
pub mod ports;
pub mod traits;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

pub use error::PlatformError;
pub use hosts::{default_hosts_path, remove_hosts_block, upsert_hosts_block};
pub use traits::*;

/// Return the [`PlatformBundle`] for the compiled host OS.
#[must_use]
pub fn current_platform() -> PlatformBundle {
    #[cfg(target_os = "linux")]
    {
        linux::current_platform()
    }
    #[cfg(target_os = "macos")]
    {
        macos::current_platform()
    }
    #[cfg(target_os = "windows")]
    {
        windows::current_platform()
    }
}
