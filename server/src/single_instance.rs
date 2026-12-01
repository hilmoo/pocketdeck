use windows::{
    core::w,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        System::Threading::CreateMutexW,
    },
};

pub struct InstanceLock {
    _handle: HANDLE,
}

/// Returns `None` when another PocketDeck process already holds the lock.
/// The lock is released when the returned value is dropped or the process exits.
pub fn acquire() -> Option<InstanceLock> {
    unsafe {
        let handle = CreateMutexW(None, true, w!("Local\\PocketDeckServer")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(InstanceLock { _handle: handle })
    }
}
