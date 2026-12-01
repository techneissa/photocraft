//! Fork: desktop PSD hard memory limit based on installed physical RAM plus scratch room.
//!
//! Official `memory::resolve_budget_credited` caps the hard limit at three quarters of currently
//! free RAM (`ram_hard_room`), plus scratch credit. On macOS free/reclaimable RAM is routinely low
//! because of file caches, compressed memory and idle apps, so a PSD PhotoCraft saved on a 24 GB
//! Mac can be refused outright (`PsdHardBudget`) even when the Mac can hold it.
//!
//! With this hook:
//! - Desktop (`Platform::Native`) uses installed physical RAM (plus scratch disk room for
//!   spillable tiles, still bounded by commit headroom when known and by `native_platform_cap`) as
//!   the hard refusal boundary, while keeping the soft (automatic) limit based on currently free
//!   RAM so large files still ask for confirmation first.
//! - A fail-closed `Some(0)` available RAM reading stays zero.
//! - WebAssembly (`Platform::Web`) is untouched.

/// Total installed physical RAM on this machine, or `None` when unavailable.
#[cfg(all(not(target_arch = "wasm32"), any(test, not(feature = "testgen"))))]
fn host_installed_ram() -> Option<u64> {
    static TOTAL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *TOTAL.get_or_init(|| {
        let total = photocraft_raster::memory::measure().total_bytes;
        (total > 0).then_some(total)
    })
}

#[cfg(any(test, feature = "testgen"))]
thread_local! {
    /// Mocked installed RAM for tests: `Some(None)` = unknown, `Some(Some(n))` = `n` bytes.
    static MOCK_INSTALLED_RAM: std::cell::Cell<Option<Option<u64>>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with a mocked installed physical RAM size on this thread.
#[cfg(test)]
pub(crate) fn with_mock_installed_ram<R>(total: Option<u64>, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<Option<u64>>);
    impl Drop for Reset {
        fn drop(&mut self) {
            MOCK_INSTALLED_RAM.with(|m| m.set(self.0));
        }
    }
    let _reset = Reset(MOCK_INSTALLED_RAM.with(|m| m.replace(Some(total))));
    f()
}

/// Installed physical RAM for the desktop hard-limit ceiling.
///
/// Test builds return `None` unless a test explicitly mocks installed RAM, so official tests that
/// pass synthetic `MemorySnapshot` values remain deterministic and independent of the test host's
/// installed RAM.
pub(crate) fn installed_ram() -> Option<u64> {
    #[cfg(any(test, feature = "testgen"))]
    {
        MOCK_INSTALLED_RAM.with(std::cell::Cell::get).flatten()
    }
    #[cfg(not(any(test, feature = "testgen")))]
    {
        #[cfg(not(target_arch = "wasm32"))]
        {
            host_installed_ram()
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }
}

/// Desktop hard-limit room from RAM, paired with whether installed RAM raised it above the
/// free-RAM fallback (`fallback_room`).
///
/// A zero `available_ram` stays zero so fail-closed cgroup / zero-capacity readings still refuse.
/// When installed RAM raises the ceiling, closing other apps cannot raise the hard limit further,
/// so the caller omits the free-memory refusal advice.
pub(crate) fn desktop_ram_hard_room(available_ram: u64, fallback_room: u64) -> (u64, bool) {
    if available_ram == 0 {
        return (0, false);
    }
    match installed_ram() {
        Some(total) if total > fallback_room => (total, true),
        _ => (fallback_room, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IoError;
    use crate::memory::{BudgetDecision, MemorySnapshot, evaluate_psd_admission, resolve_budget_with_scratch, with_mock_scratch};

    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;

    /// A 24 GiB Mac with 8.7 GiB currently free and a 16.8 GiB PSD estimate gets the approval
    /// prompt (or opens automatically when scratch covers enough tiles), never a hard refusal;
    /// an estimate above installed RAM plus scratch room is still refused.
    #[test]
    fn installed_ram_allows_approval_when_free_ram_is_low() {
        if cfg!(any(target_arch = "wasm32", target_pointer_width = "32")) {
            return;
        }
        let installed = 24 * GIB;
        let free_ram = 8_900 * MIB; // ~8.7 GiB
        let required = 18_085_483_712; // ~16.8 GiB
        let snap = MemorySnapshot { available_ram: Some(free_ram), swap_free: None, commit_headroom: None };

        with_mock_installed_ram(Some(installed), || {
            // Even with no scratch disk, 16.8 GiB fits within 24 GiB installed RAM: prompt, not refusal.
            with_mock_scratch(None, || {
                let first = evaluate_psd_admission(required, 0, 0, false, None, snap);
                assert!(matches!(first, Ok(_) | Err(IoError::PsdApprovalRequired { .. })), "expected approval prompt or automatic open, got {first:?}");
                let approved = evaluate_psd_admission(required, 0, 0, true, Some(required), snap);
                assert!(approved.is_ok(), "approved open must succeed within installed RAM: {approved:?}");

                // `file.approveMemory` recheck path (`resolve_budget_with_scratch(..., u64::MAX)`).
                let recheck = resolve_budget_with_scratch(snap, None, u64::MAX);
                assert_ne!(recheck.decide(required), BudgetDecision::Refused, "approveMemory must not hard-refuse");

                // Above installed RAM (with no scratch room): still hard-refused, without free-RAM advice.
                let impossible = installed + GIB;
                let refused = evaluate_psd_admission(impossible, 0, 0, true, Some(impossible), snap);
                assert!(
                    matches!(refused, Err(IoError::PsdImportBudget { free_memory: None, .. })),
                    "above installed RAM must stay hard-refused without free-RAM advice, got {refused:?}"
                );
            });

            // With scratch room covering part of the file (matching the reported 12.9 GiB old ceiling):
            // still prompts instead of hard-refusing, and refuses only past installed RAM + scratch.
            let scratch_room = 6_500 * MIB;
            let tiles = 6_500 * MIB;
            with_mock_scratch(Some(scratch_room), || {
                let first = evaluate_psd_admission(required, tiles, 0, false, None, snap);
                assert!(
                    matches!(first, Ok(_) | Err(IoError::PsdApprovalRequired { .. })),
                    "expected approval prompt or automatic open with scratch, got {first:?}"
                );
                let approved = evaluate_psd_admission(required, tiles, 0, true, Some(required), snap);
                assert!(approved.is_ok(), "approved open with scratch must succeed: {approved:?}");

                let over_all = installed + scratch_room + GIB;
                let refused = evaluate_psd_admission(over_all, over_all, 0, true, Some(over_all), snap);
                assert!(
                    matches!(refused, Err(IoError::PsdImportBudget { free_memory: None, .. })),
                    "above installed RAM + scratch must stay hard-refused, got {refused:?}"
                );
            });
        });

        #[cfg(not(target_arch = "wasm32"))]
        assert!(host_installed_ram().is_some_and(|n| n > 0), "native host reports installed physical RAM");
    }
}
