use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        System::Threading::{CreateMutexW, INFINITE, ReleaseMutex, WaitForSingleObject},
    },
    core::{Owned, w},
};

#[derive(Debug)]
pub(crate) struct InstallMutex {
    handle: Owned<HANDLE>,
}

impl InstallMutex {
    pub fn new() -> Result<Self, windows::core::Error> {
        Ok(Self {
            handle: unsafe {
                Owned::new(CreateMutexW(
                    None,
                    false,
                    w!("WinDivertDriverInstallMutex"),
                )?)
            },
        })
    }

    pub fn lock(&mut self) -> Result<InstallMutexGuard<'_>, windows::core::Error> {
        unsafe {
            match WaitForSingleObject(*self.handle, INFINITE) {
                WAIT_ABANDONED | WAIT_OBJECT_0 => {}
                _ => return Err(windows::core::Error::from_thread()),
            }
        }
        Ok(InstallMutexGuard { mutex: self })
    }
}

#[derive(Debug)]
pub(crate) struct InstallMutexGuard<'mutex> {
    mutex: &'mutex mut InstallMutex,
}

impl Drop for InstallMutexGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: The guard only exists while the current thread owns the mutex
        let result = unsafe { ReleaseMutex(*self.mutex.handle) };
        debug_assert!(
            result.is_ok() || std::thread::panicking(),
            "ReleaseMutex failed: {result:?}"
        );
    }
}
