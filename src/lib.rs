#![cfg_attr(not(test), deny(warnings))]

#[cfg(all(
    target_os = "windows",
    any(target_arch = "x86_64", target_arch = "x86")
))]
mod windows;
#[cfg(all(
    target_os = "windows",
    any(target_arch = "x86_64", target_arch = "x86")
))]
pub use windows::*;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(not(any(
    target_os = "macos",
    all(
        target_os = "windows",
        any(target_arch = "x86_64", target_arch = "x86")
    )
)))]
compile_error!("InputSim supports Windows x86/x64 and macOS.");
