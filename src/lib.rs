//! Testable components of the UEFI stub.

#![cfg_attr(feature = "uefi", feature(uefi_std))]

#[cfg(feature = "console")]
pub mod console;
pub mod loadfile2;
pub mod log;
pub mod pe;
pub mod policy;
pub mod security;
#[cfg(feature = "tpm")]
pub mod tpm2;
pub mod vars;
