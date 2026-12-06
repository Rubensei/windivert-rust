//! Mockable abstractions to allow running miri on ci

use std::ffi::{c_char, c_void};

use windivert_sys::{WinDivertFlags, WinDivertLayer, address::WINDIVERT_ADDRESS};
use windows::{Win32::Foundation::HANDLE, core::BOOL};

use super::winapi::{overlapped::Overlapped, tls::TlsIndex};

#[cfg_attr(test, mockall::automock(type Overlapped = MockOverlappedIo;))]
pub(crate) trait DivertBackend {
    type Overlapped: OverlappedIo;

    unsafe fn open(
        &self,
        filter: *const c_char,
        layer: WinDivertLayer,
        priority: i16,
        flags: WinDivertFlags,
    ) -> HANDLE;

    unsafe fn recv(
        &self,
        handle: HANDLE,
        packet: *mut c_void,
        packet_len: u32,
        recv_len: *mut u32,
        addr: *mut WINDIVERT_ADDRESS,
    ) -> BOOL;

    unsafe fn recv_ex(
        &self,
        handle: HANDLE,
        packet: *mut c_void,
        packet_len: u32,
        recv_len: *mut u32,
        flags: u64,
        addr: *mut WINDIVERT_ADDRESS,
        addr_len: *mut u32,
        overlapped: *mut c_void,
    ) -> BOOL;

    unsafe fn send(
        &self,
        handle: HANDLE,
        packet: *const c_void,
        packet_len: u32,
        send_len: *mut u32,
        addr: *const WINDIVERT_ADDRESS,
    ) -> BOOL;

    unsafe fn send_ex(
        &self,
        handle: HANDLE,
        packet: *const c_void,
        packet_len: u32,
        send_len: *mut u32,
        flags: u64,
        addr: *const WINDIVERT_ADDRESS,
        addr_len: u32,
        overlapped: *mut c_void,
    ) -> BOOL;

    fn overlapped(
        &self,
        handle: &HANDLE,
        tls_index: &TlsIndex,
    ) -> windows::core::Result<Self::Overlapped>;
}

#[cfg_attr(test, mockall::automock)]
pub(crate) trait OverlappedIo {
    fn as_raw_mut(&mut self) -> *mut c_void;
    fn wait_for_object(&self, timeout_ms: u32) -> windows::core::Result<bool>;
    fn get_result(self) -> windows::core::Result<u32>;
    fn cancel(self) -> windows::core::Result<()>;
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct SysBackend;

impl DivertBackend for SysBackend {
    type Overlapped = Overlapped;

    #[inline]
    unsafe fn open(
        &self,
        filter: *const c_char,
        layer: WinDivertLayer,
        priority: i16,
        flags: WinDivertFlags,
    ) -> HANDLE {
        HANDLE(unsafe { windivert_sys::WinDivertOpen(filter, layer, priority, flags) })
    }

    #[inline]
    unsafe fn recv(
        &self,
        handle: HANDLE,
        packet: *mut c_void,
        packet_len: u32,
        recv_len: *mut u32,
        addr: *mut WINDIVERT_ADDRESS,
    ) -> BOOL {
        BOOL(unsafe { windivert_sys::WinDivertRecv(handle.0, packet, packet_len, recv_len, addr) })
    }

    #[inline]
    unsafe fn recv_ex(
        &self,
        handle: HANDLE,
        packet: *mut c_void,
        packet_len: u32,
        recv_len: *mut u32,
        flags: u64,
        addr: *mut WINDIVERT_ADDRESS,
        addr_len: *mut u32,
        overlapped: *mut c_void,
    ) -> BOOL {
        BOOL(unsafe {
            windivert_sys::WinDivertRecvEx(
                handle.0, packet, packet_len, recv_len, flags, addr, addr_len, overlapped,
            )
        })
    }

    #[inline]
    unsafe fn send(
        &self,
        handle: HANDLE,
        packet: *const c_void,
        packet_len: u32,
        send_len: *mut u32,
        addr: *const WINDIVERT_ADDRESS,
    ) -> BOOL {
        BOOL(unsafe { windivert_sys::WinDivertSend(handle.0, packet, packet_len, send_len, addr) })
    }

    #[inline]
    unsafe fn send_ex(
        &self,
        handle: HANDLE,
        packet: *const c_void,
        packet_len: u32,
        send_len: *mut u32,
        flags: u64,
        addr: *const WINDIVERT_ADDRESS,
        addr_len: u32,
        overlapped: *mut c_void,
    ) -> BOOL {
        BOOL(unsafe {
            windivert_sys::WinDivertSendEx(
                handle.0, packet, packet_len, send_len, flags, addr, addr_len, overlapped,
            )
        })
    }

    fn overlapped(
        &self,
        handle: &HANDLE,
        tls_index: &TlsIndex,
    ) -> windows::core::Result<Self::Overlapped> {
        Overlapped::init(handle, tls_index)
    }
}
