//! Thin wrappers over the WinDivert C API, mockable under `cfg(test)`.
// Function, method and parameter names mirror the WinDivert C API, including the
// items that `mockall` generates from them.
#![allow(non_snake_case)]

#[cfg(test)]
use mockall::automock;

use windivert_sys::{WinDivertFlags, WinDivertLayer, address::WINDIVERT_ADDRESS};

// Under `cfg(test)` the code uses `MockSysWrapper`, so the real type is unused.
#[derive(Debug, Default)]
#[cfg_attr(test, allow(dead_code))]
pub(crate) struct SysWrapper;

#[cfg_attr(test, automock)]
#[cfg_attr(test, allow(dead_code))]
impl SysWrapper {
    pub(crate) fn new() -> Self {
        Self {}
    }

    #[inline]
    pub(crate) unsafe fn WinDivertOpen(
        &self,
        filter: *const core::ffi::c_char,
        layer: WinDivertLayer,
        priority: i16,
        flags: WinDivertFlags,
    ) -> std::os::windows::raw::HANDLE {
        unsafe { windivert_sys::WinDivertOpen(filter, layer, priority, flags) }
    }

    #[inline]
    pub(crate) unsafe fn WinDivertRecv(
        &self,
        handle: *mut core::ffi::c_void,
        pPacket: *mut core::ffi::c_void,
        packetLen: u32,
        pRecvLen: *mut u32,
        pAddr: *mut WINDIVERT_ADDRESS,
    ) -> i32 {
        unsafe { windivert_sys::WinDivertRecv(handle, pPacket, packetLen, pRecvLen, pAddr) }
    }

    #[inline]
    pub(crate) unsafe fn WinDivertRecvEx(
        &self,
        handle: *mut core::ffi::c_void,
        pPacket: *mut core::ffi::c_void,
        packetLen: u32,
        pRecvLen: *mut u32,
        flags: u64,
        pAddr: *mut WINDIVERT_ADDRESS,
        pAddrLen: *mut u32,
        lpOverlapped: *mut core::ffi::c_void,
    ) -> i32 {
        unsafe {
            windivert_sys::WinDivertRecvEx(
                handle,
                pPacket,
                packetLen,
                pRecvLen,
                flags,
                pAddr,
                pAddrLen,
                lpOverlapped,
            )
        }
    }

    #[inline]
    pub(crate) unsafe fn WinDivertSend(
        &self,
        handle: *mut core::ffi::c_void,
        pPacket: *const core::ffi::c_void,
        packetLen: u32,
        pSendLen: *mut u32,
        pAddr: *const WINDIVERT_ADDRESS,
    ) -> i32 {
        unsafe { windivert_sys::WinDivertSend(handle, pPacket, packetLen, pSendLen, pAddr) }
    }

    #[inline]
    pub(crate) unsafe fn WinDivertSendEx(
        &self,
        handle: *mut core::ffi::c_void,
        pPacket: *const core::ffi::c_void,
        packetLen: u32,
        pSendLen: *mut u32,
        flags: u64,
        pAddr: *const WINDIVERT_ADDRESS,
        addrLen: u32,
        lpOverlapped: *mut core::ffi::c_void,
    ) -> i32 {
        unsafe {
            windivert_sys::WinDivertSendEx(
                handle,
                pPacket,
                packetLen,
                pSendLen,
                flags,
                pAddr,
                addrLen,
                lpOverlapped,
            )
        }
    }
}
