use std::{
    borrow::Cow,
    ffi::{CString, c_void},
    marker::PhantomData,
    path::Path,
    sync::{Arc, Weak},
};

use windows::{
    Win32::{
        Foundation::{ERROR_IO_PENDING, ERROR_SERVICE_DOES_NOT_EXIST, HANDLE, WIN32_ERROR},
        System::Services::{SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE},
    },
    core::{BOOL, HSTRING},
};

use windivert_sys::{
    WinDivertClose, WinDivertGetParam, WinDivertParam, WinDivertSetParam, WinDivertShutdown,
    WinDivertShutdownMode, address::WINDIVERT_ADDRESS,
};

#[cfg(test)]
use crate::core::MockSysWrapper as SysWrapper;

#[cfg(not(test))]
use crate::core::SysWrapper;

#[cfg(test)]
use crate::core::winapi::overlapped::MockOverlapped as Overlapped;

#[cfg(not(test))]
use crate::core::winapi::overlapped::Overlapped;

use crate::core::winapi::{
    mutex::InstallMutex,
    sc_manager::ScManager,
    service::{WinDivertDriverService, register_event_source},
    tls::TlsIndex,
};
use crate::layer;
use crate::prelude::*;

mod flow;
mod forward;
mod install;
mod network;
mod reflect;
mod socket;

/// Main wrapper struct around windivert functionalities.
#[non_exhaustive]
#[derive(Debug)]
pub struct WinDivert<L: layer::WinDivertLayerTrait> {
    handle: Arc<HANDLE>,
    tls_index: TlsIndex,
    core: SysWrapper,
    _layer: PhantomData<L>,
}

unsafe impl<L: layer::WinDivertLayerTrait> Send for WinDivert<L> {}
unsafe impl<L: layer::WinDivertLayerTrait> Sync for WinDivert<L> {}

const ADDR_SIZE: usize = std::mem::size_of::<WINDIVERT_ADDRESS>();

/// Try converting to the expected u32 propagating wrong value errors
fn try_into_send_len(len: usize) -> Result<u32, WinDivertSendError> {
    u32::try_from(len).map_err(|_| WinDivertSendError::BufferTooLarge)
}

/// Convert optionally provided buffer to it's raw components
fn raw_buf(buffer: &mut Option<&mut [u8]>) -> (*mut c_void, u32) {
    match buffer {
        Some(buffer) => (
            buffer.as_mut_ptr() as *mut c_void,
            u32::try_from(buffer.len()).unwrap_or(u32::MAX),
        ),
        None => (std::ptr::null_mut(), 0),
    }
}

impl<L: layer::WinDivertLayerTrait> WinDivert<L> {
    /// Open a handle using the specified parameters.
    fn new(
        filter: &str,
        layer: WinDivertLayer,
        priority: i16,
        flags: WinDivertFlags,
    ) -> Result<Self, WinDivertError> {
        let filter = CString::new(filter)?;
        let windivert_tls_idx = TlsIndex::alloc_tls()?;
        let sys_wrapper = SysWrapper::new();
        let handle =
            unsafe { HANDLE(sys_wrapper.WinDivertOpen(filter.as_ptr(), layer, priority, flags)) };
        if handle.is_invalid() {
            let open_err = WinDivertOpenError::try_from(windows::core::Error::from_thread())?;
            Err(open_err.into())
        } else {
            Ok(Self {
                handle: Arc::new(handle),
                tls_index: windivert_tls_idx,
                core: sys_wrapper,
                _layer: PhantomData::<L>,
            })
        }
    }

    pub(crate) fn internal_recv<'a>(
        &self,
        mut buffer: Option<&'a mut [u8]>,
    ) -> Result<WinDivertPacket<'a, L>, WinDivertError> {
        let mut packet_length = 0;
        let mut addr = WINDIVERT_ADDRESS::default();
        let (buffer_ptr, buffer_len) = raw_buf(&mut buffer);

        let res = unsafe {
            BOOL(self.core.WinDivertRecv(
                self.handle.0,
                buffer_ptr,
                buffer_len,
                &mut packet_length,
                &mut addr,
            ))
        }
        .ok();

        if let Err(err) = res {
            let recv_error = WinDivertRecvError::try_from(err)?;
            return Err(recv_error.into());
        }

        Ok(WinDivertPacket {
            address: WinDivertAddress::<L>::from_raw(addr),
            data: buffer
                .map(|b| Cow::Borrowed(&b[..packet_length as usize]))
                .unwrap_or_default(),
        })
    }

    pub(crate) fn internal_partial_recv<'a>(
        &self,
        mut buffer: Option<&'a mut [u8]>,
    ) -> Result<PacketEither<'a, L>, WinDivertError> {
        let mut packet_length = 0;
        let mut addr = WINDIVERT_ADDRESS::default();
        let (buffer_ptr, buffer_len) = raw_buf(&mut buffer);

        let res = unsafe {
            BOOL(self.core.WinDivertRecv(
                self.handle.0,
                buffer_ptr,
                buffer_len,
                &mut packet_length,
                &mut addr,
            ))
        }
        .ok();

        let mut is_partial = false;
        if let Err(err) = res {
            let recv_error = WinDivertRecvError::try_from(err)?;
            if let WinDivertRecvError::InsufficientBuffer = recv_error {
                is_partial = true;
            } else {
                return Err(recv_error.into());
            }
        }

        if is_partial {
            Ok(PacketEither::Partial(WinDivertPartialPacket {
                address: WinDivertAddress::<L>::from_raw(addr),
                data: buffer.map(|b| Cow::Borrowed(&*b)).unwrap_or_default(),
            }))
        } else {
            Ok(PacketEither::Full(WinDivertPacket {
                address: WinDivertAddress::<L>::from_raw(addr),
                data: buffer
                    .map(|b| Cow::Borrowed(&b[..packet_length as usize]))
                    .unwrap_or_default(),
            }))
        }
    }

    pub(crate) fn internal_recv_ex<'a>(
        &self,
        mut buffer: Option<&'a mut [u8]>,
        packet_count: u8,
    ) -> Result<(Option<&'a [u8]>, Vec<WINDIVERT_ADDRESS>), WinDivertError> {
        let mut packet_length = 0;

        let mut addr_len = ADDR_SIZE as u32 * packet_count as u32;
        let mut addr_buffer: Vec<WINDIVERT_ADDRESS> =
            vec![WINDIVERT_ADDRESS::default(); packet_count as usize];

        let (buffer_ptr, buffer_len) = raw_buf(&mut buffer);

        let res = unsafe {
            BOOL(self.core.WinDivertRecvEx(
                self.handle.0,
                buffer_ptr,
                buffer_len,
                &mut packet_length,
                0,
                addr_buffer.as_mut_ptr(),
                &mut addr_len,
                std::ptr::null_mut(),
            ))
        }
        .ok();

        if let Err(err) = res {
            let recv_error = WinDivertRecvError::try_from(err)?;
            return Err(recv_error.into());
        }

        addr_buffer.truncate((addr_len / ADDR_SIZE as u32) as usize);
        Ok((
            buffer.map(|buffer| &buffer[..packet_length as usize]),
            addr_buffer,
        ))
    }

    pub(crate) fn internal_recv_wait_ex<'a>(
        &self,
        mut buffer: Option<&'a mut [u8]>,
        packet_count: u8,
        timeout_ms: u32,
    ) -> Result<Option<(Option<&'a [u8]>, Vec<WINDIVERT_ADDRESS>)>, WinDivertError> {
        let mut addr_len = ADDR_SIZE as u32 * packet_count as u32;
        let mut addr_buffer: Vec<WINDIVERT_ADDRESS> =
            vec![WINDIVERT_ADDRESS::default(); packet_count as usize];

        let (buffer_ptr, buffer_len) = raw_buf(&mut buffer);

        let mut overlapped = Overlapped::init(&self.handle, &self.tls_index)?;

        let res = unsafe {
            BOOL(self.core.WinDivertRecvEx(
                self.handle.0,
                buffer_ptr,
                buffer_len,
                std::ptr::null_mut(),
                0,
                addr_buffer.as_mut_ptr(),
                &mut addr_len,
                overlapped.as_raw_mut(),
            ))
        }
        .ok();

        if let Err(err) = res {
            if err.code() != ERROR_IO_PENDING.to_hresult() {
                overlapped.cancel()?;
                let recv_error = WinDivertRecvError::try_from(err)?;
                return Err(recv_error.into());
            }
        }

        if !overlapped.wait_for_object(timeout_ms)? {
            return Ok(None);
        };

        let packet_length = match overlapped.get_result() {
            Err(err) => {
                let recv_error = WinDivertRecvError::try_from(err)?;
                return Err(recv_error.into());
            }
            Ok(0) if L::captures_data() => {
                return Err(WinDivertRecvError::NoData.into());
            }
            Ok(length) => length,
        };

        addr_buffer.truncate((addr_len / ADDR_SIZE as u32) as usize);
        Ok(Some((
            buffer.map(|buffer| &buffer[..packet_length as usize]),
            addr_buffer,
        )))
    }

    pub(crate) fn internal_send(&self, packet: &WinDivertPacket<L>) -> Result<u32, WinDivertError> {
        let mut injected_length = 0;
        let packet_len = try_into_send_len(packet.data.len())?;

        let res = unsafe {
            BOOL(self.core.WinDivertSend(
                self.handle.0,
                packet.data.as_ptr() as *const c_void,
                packet_len,
                &mut injected_length,
                packet.address.as_ref(),
            ))
        }
        .ok();

        if let Err(err) = res {
            let send_error = WinDivertSendError::try_from(err)?;
            return Err(send_error.into());
        }

        Ok(injected_length)
    }

    pub(crate) fn internal_send_ex<'packets, 'data: 'packets>(
        &self,
        packets: &'packets [WinDivertPacket<'data, L>],
    ) -> Result<u32, WinDivertError> {
        if packets.len() > WinDivert::MAX_BATCH as usize {
            return Err(WinDivertSendError::TooManyPackets.into());
        }
        let packet_count = packets.len();
        let mut injected_length = 0;
        let mut address_buffer: Vec<WINDIVERT_ADDRESS> = Vec::with_capacity(packet_count);
        let mut data_buffer = Vec::with_capacity(packet_count);

        let mut capacity = 0;
        for packet in packets {
            address_buffer.push(*packet.address.as_ref());
            data_buffer.push(packet.data.as_ref());
            capacity += packet.data.len();
        }

        let packet_buffer_len = try_into_send_len(capacity)?;

        let mut packet_buffer: Vec<u8> = Vec::with_capacity(capacity);
        for data in data_buffer {
            packet_buffer.extend(data.iter());
        }

        let res = unsafe {
            BOOL(self.core.WinDivertSendEx(
                self.handle.0,
                packet_buffer.as_ptr() as *const c_void,
                packet_buffer_len,
                &mut injected_length,
                0,
                address_buffer.as_ptr(),
                (ADDR_SIZE * packet_count) as u32,
                std::ptr::null_mut(),
            ))
        }
        .ok();

        if let Err(err) = res {
            let send_error = WinDivertSendError::try_from(err)?;
            return Err(send_error.into());
        }

        Ok(injected_length)
    }

    /// Methods that allows to query the driver for parameters.
    pub fn get_param(&self, param: WinDivertParam) -> Result<u64, WinDivertError> {
        let mut value = 0;
        unsafe { BOOL(WinDivertGetParam(self.handle.0, param, &mut value)) }.ok()?;
        Ok(value)
    }

    /// Method that allows setting driver parameters.
    pub fn set_param(&self, param: WinDivertParam, value: u64) -> Result<(), WinDivertError> {
        if let WinDivertParam::VersionMajor | WinDivertParam::VersionMinor = param {
            return Err(WinDivertError::Parameter(param, value));
        } else {
            Ok(unsafe { BOOL(WinDivertSetParam(self.handle.0, param, value)) }.ok()?)
        }
    }

    /// Handle close function.
    pub fn close(self) {}

    /// Returns a new ShutdownHandle that can be used to remotely shutdown WinDivert handle
    pub fn shutdown_handle(&self) -> ShutdownHandle {
        ShutdownHandle {
            handle: Arc::downgrade(&self.handle),
        }
    }
}

/// Utility methods for WinDivert.
impl WinDivert<()> {
    /// Maximum number of packets that can be captured/sent in a single batched operation
    pub const MAX_BATCH: u8 = windivert_sys::WINDIVERT_BATCH_MAX as u8;
    /// Maximum size of Windivert buffer
    pub const MAX_PACKET_SIZE: usize = windivert_sys::WINDIVERT_MTU_MAX as usize;

    /// Manually installs and starts the WinDivert driver from the provided absolute path.
    pub fn install(path: &Path) -> Result<(), WinDivertError> {
        install::validate_driver_path(path)?;
        let path = HSTRING::from(path);

        let mut mutex = InstallMutex::new()?;
        let _guard = mutex.lock()?;

        let manager = ScManager::new(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
        match WinDivertDriverService::open(&manager, WinDivertDriverService::INSTALL_ACCESS) {
            Ok(service) => service.start()?,
            Err(error) if WIN32_ERROR::from_error(&error) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => {
                let service = WinDivertDriverService::install(&manager, &path)?;
                // The event source only affects how driver events are rendered in the event log
                // A failure must not prevent loading the driver
                let _ = register_event_source(&path);
                service.start()?;
                service.mark_for_deletion()?;
            }
            Err(error) => return Err(error.into()),
        }
        drop(_guard);
        Ok(())
    }

    /// Method that tries to uninstall WinDivert driver.
    pub fn uninstall() -> Result<(), WinDivertError> {
        let manager = ScManager::new(SC_MANAGER_CONNECT)?;
        let service =
            WinDivertDriverService::open(&manager, WinDivertDriverService::UNINSTALL_ACCESS)?;
        service.stop()?;
        Ok(())
    }
}

impl<L: layer::WinDivertLayerTrait> Drop for WinDivert<L> {
    fn drop(&mut self) {
        let _ = unsafe { BOOL(WinDivertClose(self.handle.0)) }.ok();
    }
}

/// Struct that allows remote signaling the shutdown on the associated handle
#[derive(Debug)]
pub struct ShutdownHandle {
    handle: Weak<HANDLE>,
}

unsafe impl Send for ShutdownHandle {}

impl ShutdownHandle {
    /// Shuts down the associated handle
    /// This will prevent any further send, as well as stopping ongoing recv
    /// Ongoing recv operations might not end immediately, all queued events/packets from the driver to the associated handle must be exhausted before reaching the `WinDivertRecvError::NoData` result.
    pub fn shutdown(&self) -> Result<(), WinDivertError> {
        if let Some(handle) = self.handle.upgrade() {
            unsafe { BOOL(WinDivertShutdown(handle.0, WinDivertShutdownMode::Both)) }.ok()?;
        };
        Ok(())
    }

    /// Shuts down the associated handle so no new packets are queued
    /// Ongoing recv operations might not end immediately, all queued events/packets from the driver to the associated handle must be exhausted before reaching the `WinDivertRecvError::NoData` result.
    pub fn shutdown_recv(&self) -> Result<(), WinDivertError> {
        if let Some(handle) = self.handle.upgrade() {
            unsafe { BOOL(WinDivertShutdown(handle.0, WinDivertShutdownMode::Recv)) }.ok()?;
        };
        Ok(())
    }

    /// Shuts down the associated handle preventing any further send
    pub fn shutdown_send(&self) -> Result<(), WinDivertError> {
        if let Some(handle) = self.handle.upgrade() {
            unsafe { BOOL(WinDivertShutdown(handle.0, WinDivertShutdownMode::Send)) }.ok()?;
        };
        Ok(())
    }
}
