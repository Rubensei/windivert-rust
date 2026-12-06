use std::ffi::c_void;

use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        IO::{CancelIo, GetOverlappedResult, OVERLAPPED},
        Threading::WaitForSingleObject,
    },
};

use super::tls::TlsIndex;
use crate::core::backend::OverlappedIo;

pub(crate) struct Overlapped {
    inner: OVERLAPPED,
    handle: HANDLE,
}

impl Overlapped {
    pub fn init(handle: &HANDLE, tls_index: &TlsIndex) -> Result<Self, windows::core::Error> {
        Ok(Self {
            inner: {
                let mut inner = OVERLAPPED::default();
                inner.hEvent = tls_index.get_or_init_event()?;
                inner
            },
            // SAFETY
            // This is safe since the cloned handle is only used internally during a single overlapped io that will block the thread
            handle: handle.clone(),
        })
    }
}

impl OverlappedIo for Overlapped {
    fn as_raw_mut(&mut self) -> *mut c_void {
        &mut self.inner as *mut OVERLAPPED as *mut c_void
    }

    /// Method that waits until the overlapped event is signaled
    /// It will return `true` if the operation completed, and `false` if the timeout expired
    fn wait_for_object(&self, timeout_ms: u32) -> Result<bool, windows::core::Error> {
        unsafe {
            match WaitForSingleObject(self.inner.hEvent, timeout_ms) {
                WAIT_OBJECT_0 => Ok(true),
                WAIT_TIMEOUT => {
                    CancelIo(self.handle)?;
                    Ok(false)
                }
                _ => {
                    CancelIo(self.handle)?;
                    Err(windows::core::Error::from_thread())
                }
            }
        }
    }

    fn get_result(self) -> Result<u32, windows::core::Error> {
        let mut written_bytes: u32 = 0;
        unsafe { GetOverlappedResult(self.handle, &self.inner, &mut written_bytes, false)? };
        Ok(written_bytes)
    }

    fn cancel(self) -> Result<(), windows::core::Error> {
        unsafe { CancelIo(self.handle) }
    }
}
