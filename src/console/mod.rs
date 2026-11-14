//! Console setup for the UEFI stub.

pub mod selection;
mod text;

/// Mode selection policy used when the feature is enabled.
pub const DEFAULT_POLICY: selection::Policy = selection::Policy::Max;

/// Result of console setup.
#[derive(Debug)]
pub struct SetupInfo {
    /// Mode that was active before setup.
    pub previous: Option<selection::TextMode>,
    /// Mode that was successfully selected.
    pub selected: selection::TextMode,
    /// Modes reported by the firmware.
    pub available: Vec<selection::TextMode>,
    /// Policy used for selection.
    pub policy: selection::Policy,
    /// Current GOP resolution, when available.
    pub screen: Option<(u32, u32)>,
}

/// Selects a console mode using [`DEFAULT_POLICY`].
///
/// # Errors
///
/// Returns an error when the UEFI console protocol cannot be opened or no text mode can be set.
pub fn init() -> anyhow::Result<SetupInfo> {
    text::init(DEFAULT_POLICY)
}
