//! Boot policy seam.

use anyhow::Result;

/// Returns the final kernel command line to boot with, given the UKI's embedded one.
///
/// The command line is copied into policy-owned memory.
///
/// # Errors
///
/// Returns an error if the command line copy cannot be allocated.
pub fn cmdline(base: Option<&[u8]>) -> Result<Option<Vec<u8>>> {
    let Some(base) = base else {
        return Ok(None);
    };

    let mut copy = Vec::new();
    copy.try_reserve_exact(base.len())
        .map_err(|e| anyhow::anyhow!("kernel command line allocation failed: {e}"))?;
    copy.extend_from_slice(base);

    Ok(Some(copy))
}
