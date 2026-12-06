/// Winapi abstractions and safe wrappers around some winapi concepts and blocking calls
pub(crate) mod winapi;

mod ffi;

#[cfg(test)]
pub(crate) use ffi::MockSysWrapper;
#[cfg(not(test))]
pub(crate) use ffi::SysWrapper;
