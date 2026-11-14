//! UEFI `ConOut` text-mode adapter.

use anyhow::{Context as _, Result, anyhow};
use uefi::Handle;
use uefi::boot::{get_handle_for_protocol, open_protocol_exclusive};
use uefi::proto::console::gop::GraphicsOutput;
use uefi::proto::console::text::{Output, OutputMode};
use uefi::table::system_table_raw;

use super::SetupInfo;
use super::selection::{self, Policy, TextMode};

pub(super) fn init(policy: Policy) -> Result<SetupInfo> {
    let stdout = stdout_handle()?;
    let mut output =
        open_protocol_exclusive::<Output>(stdout).context("failed to open UEFI stdout protocol")?;

    let output_modes: Vec<OutputMode> = output.modes().collect();
    let available: Vec<TextMode> = output_modes.iter().copied().map(from_output_mode).collect();
    let previous = output
        .current_mode()
        .context("failed to query current UEFI text mode")?
        .map(from_output_mode);
    let screen = screen_resolution().ok();

    let selected_index = selection::choose(policy, previous, &available, screen)
        .ok_or_else(|| anyhow!("firmware reports no usable UEFI text modes"))?;
    let descending = matches!(policy, Policy::Max);
    let selected = set_mode_with_fallback(&mut output, &output_modes, selected_index, descending)?;

    Ok(SetupInfo {
        previous,
        selected,
        available,
        policy,
        screen,
    })
}

fn stdout_handle() -> Result<Handle> {
    let system_table =
        system_table_raw().ok_or_else(|| anyhow!("UEFI system table is not initialized"))?;

    // SAFETY: `setup_uefi_crate` stored a valid system table pointer, and the stub runs during
    // the UEFI boot services phase.
    let stdout = unsafe { system_table.as_ref().stdout_handle };
    // SAFETY: UEFI firmware provides a valid stdout handle for the boot services phase.
    unsafe { Handle::from_ptr(stdout) }.ok_or_else(|| anyhow!("UEFI stdout handle is null"))
}

fn screen_resolution() -> Result<(u32, u32)> {
    let handle = get_handle_for_protocol::<GraphicsOutput>().context("GOP is not available")?;
    let gop = open_protocol_exclusive::<GraphicsOutput>(handle).context("failed to open GOP")?;
    let (width, height) = gop.current_mode_info().resolution();

    Ok((
        u32::try_from(width).context("GOP width exceeds u32")?,
        u32::try_from(height).context("GOP height exceeds u32")?,
    ))
}

fn set_mode_with_fallback(
    output: &mut Output,
    modes: &[OutputMode],
    target_index: usize,
    descending: bool,
) -> Result<TextMode> {
    let mut ordered = modes.to_vec();
    ordered.sort_by_key(OutputMode::index);
    if descending {
        ordered.reverse();
    }

    let target_position = ordered
        .iter()
        .position(|mode| mode.index() == target_index)
        .ok_or_else(|| anyhow!("selected text mode {target_index} is not available"))?;

    let mut last_error = None;
    for mode in ordered
        .iter()
        .cycle()
        .skip(target_position)
        .take(ordered.len())
    {
        match output.set_mode(*mode) {
            Ok(()) => return Ok(from_output_mode(*mode)),
            Err(error) => last_error = Some(error),
        }
    }

    match last_error {
        Some(error) => Err(anyhow!("failed to set any UEFI text mode: {error}")),
        None => Err(anyhow!("firmware reports no usable UEFI text modes")),
    }
}

fn from_output_mode(mode: OutputMode) -> TextMode {
    TextMode {
        index: mode.index(),
        columns: mode.columns(),
        rows: mode.rows(),
    }
}
