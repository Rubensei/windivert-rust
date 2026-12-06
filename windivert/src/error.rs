use std::convert::TryFrom;
use std::ffi::NulError;
use std::path::PathBuf;

use thiserror::Error;
use windivert_sys::{WinDivertParam, WinDivertValueError};
use windows::Win32::Foundation::WIN32_ERROR;

/**
WinDivert error type.
*/
#[derive(Debug, Error)]
pub enum WinDivertError {
    /// Unexpected value in type conversions.
    #[error(transparent)]
    Value(#[from] WinDivertValueError),
    /// Specific errors for divert constructor invocation.
    #[error(transparent)]
    Open(#[from] WinDivertOpenError),
    /// Specific errors for `WinDivert::recv()`.
    #[error(transparent)]
    Recv(#[from] WinDivertRecvError),
    /// Specific errors for `WinDivert::send()`.
    #[error(transparent)]
    Send(#[from] WinDivertSendError),
    /// Error for nul terminated filter strings.
    #[error(transparent)]
    NullError(#[from] NulError),
    /// Generic OS error.
    #[error(transparent)]
    OSError(#[from] windows::core::Error),
    /// Error indicating that a wrong parameter was used in `WinDivert::set_param()`
    #[error("Invalid parameter for set_param(). Parameter: {0:?}, Value: {1}")]
    Parameter(WinDivertParam, u64),
    /// Invalid [`WinDivert::install()`](crate::WinDivert::install) path.
    #[error(
        "Invalid driver path {0:?}: an absolute path to an existing local driver file is required"
    )]
    InvalidDriverPath(PathBuf),
}

/// Possible errors for [`WinDivertOpen()`](fn@windivert_sys::WinDivertOpen)
#[derive(Debug, Error)]
pub enum WinDivertOpenError {
    /// The driver files WinDivert32.sys or WinDivert64.sys were not found.
    #[error("SYS driver file not found")]
    MissingSYS, // 2
    /// The calling application does not have Administrator privileges.
    #[error("Running without elevated access rights")]
    AccessDenied, // 5
    /// This indicates an invalid packet filter string, layer, priority, or flags.
    #[error("Invalid parameter (filter string, layer, priority, or flags)")]
    InvalidParameter, // 87
    /// The WinDivert32.sys or WinDivert64.sys driver does not have a valid digital signature.
    #[error("SYS driver file has invalid digital signature")]
    InvalidImageHash, // 577
    /// An incompatible version of the WinDivert driver is currently loaded.
    #[error("An incompatible version of the WinDivert driver is currently loaded")]
    IncompatibleVersion, // 654
    /// The handle was opened with the WINDIVERT_FLAG_NO_INSTALL flag and the WinDivert driver is not already installed.
    #[error(
        "The handle was opened with the WINDIVERT_FLAG_NO_INSTALL flag and the WinDivert driver is not already installed"
    )]
    MissingInstall, // 1060
    /// The WinDivert driver is blocked by security software or you are using a virtualization environment that does not support drivers.
    #[error(
        "WinDivert driver is blocked by security software or you are using a virtualization environment that does not support drivers"
    )]
    DriverBlocked, // 1257
    /// This error occurs when the Base Filtering Engine service has been disabled.
    #[error("Base Filtering Engine service has been disabled")]
    BaseFilteringEngineDisabled, // 1753
}

impl TryFrom<windows::core::Error> for WinDivertOpenError {
    type Error = windows::core::Error;

    fn try_from(error: windows::core::Error) -> Result<Self, Self::Error> {
        let Some(win32_error) = WIN32_ERROR::from_error(&error) else {
            return Err(error);
        };
        match win32_error {
            WIN32_ERROR(2u32) => Ok(WinDivertOpenError::MissingSYS),
            WIN32_ERROR(5u32) => Ok(WinDivertOpenError::AccessDenied),
            WIN32_ERROR(87u32) => Ok(WinDivertOpenError::InvalidParameter),
            WIN32_ERROR(577u32) => Ok(WinDivertOpenError::InvalidImageHash),
            WIN32_ERROR(654u32) => Ok(WinDivertOpenError::IncompatibleVersion),
            WIN32_ERROR(1060u32) => Ok(WinDivertOpenError::MissingInstall),
            WIN32_ERROR(1257u32) => Ok(WinDivertOpenError::DriverBlocked),
            WIN32_ERROR(1753u32) => Ok(WinDivertOpenError::BaseFilteringEngineDisabled),
            _ => Err(error),
        }
    }
}

impl TryFrom<WIN32_ERROR> for WinDivertOpenError {
    type Error = windows::core::Error;

    fn try_from(error: WIN32_ERROR) -> Result<Self, Self::Error> {
        WinDivertOpenError::try_from(windows::core::Error::from_hresult(error.to_hresult()))
    }
}

/// Possible errors for [`WinDivertRecv()`](fn@windivert_sys::WinDivertRecv)
#[derive(Debug, Error)]
pub enum WinDivertRecvError {
    /// The captured packet is larger than the provided buffer.
    #[error("Captured packet is larger than the provided buffer")]
    InsufficientBuffer, // 122
    /// The handle has been shutdown and the packet queue is empty.
    #[error("Not possible to get more data. Packet queue is empty and handle has been shutdown")]
    NoData, // 232
}

impl TryFrom<windows::core::Error> for WinDivertRecvError {
    type Error = windows::core::Error;

    fn try_from(error: windows::core::Error) -> Result<Self, Self::Error> {
        let Some(win32_error) = WIN32_ERROR::from_error(&error) else {
            return Err(error);
        };
        match win32_error {
            WIN32_ERROR(122u32) => Ok(WinDivertRecvError::InsufficientBuffer),
            WIN32_ERROR(232u32) => Ok(WinDivertRecvError::NoData),
            _ => Err(error),
        }
    }
}

impl TryFrom<WIN32_ERROR> for WinDivertRecvError {
    type Error = windows::core::Error;

    fn try_from(error: WIN32_ERROR) -> Result<Self, Self::Error> {
        WinDivertRecvError::try_from(windows::core::Error::from_hresult(error.to_hresult()))
    }
}

/// Possible errors for `WinDivert::send()` methods.
#[derive(Debug, Error)]
pub enum WinDivertSendError {
    /// WinDivert can't send more than [`WINDIVERT_BATCH_MAX`](windivert_sys::WINDIVERT_BATCH_MAX) packets at once.
    #[error("Provided packet slice is too large")]
    TooManyPackets,
    /// The packet data is larger than the maximum WinDivert can send in a single call.
    #[error("Packet data is too large to be sent")]
    BufferTooLarge,
    /// WinDivert handle was shut down for send operations
    #[error("WinDivert handle was shut down for send operations")]
    ShutdownHandle,
    /// WinDivert will return this error if the TTL of an _impostor_ packet reaches 0.
    #[error("Host unreachable")]
    HostUnrachable, // 1232
}

impl TryFrom<windows::core::Error> for WinDivertSendError {
    type Error = windows::core::Error;

    fn try_from(error: windows::core::Error) -> Result<Self, Self::Error> {
        let Some(win32_error) = WIN32_ERROR::from_error(&error) else {
            return Err(error);
        };
        match win32_error {
            WIN32_ERROR(1232u32) => Ok(WinDivertSendError::HostUnrachable),
            WIN32_ERROR(232u32) => Ok(WinDivertSendError::ShutdownHandle),
            _ => Err(error),
        }
    }
}

impl TryFrom<WIN32_ERROR> for WinDivertSendError {
    type Error = windows::core::Error;

    fn try_from(error: WIN32_ERROR) -> Result<Self, Self::Error> {
        WinDivertSendError::try_from(windows::core::Error::from_hresult(error.to_hresult()))
    }
}

#[cfg(test)]
mod test {
    use std::ffi::c_void;

    use windivert_sys::WinDivertFlags;
    use windows::Win32::Foundation::{HANDLE, SetLastError, WIN32_ERROR};
    use windows::core::BOOL;

    use crate::core::backend::MockDivertBackend;
    use crate::divert::DivertInner;
    use crate::prelude::*;

    fn open_failing_with(code: u32) -> WinDivertError {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_open()
            .times(1)
            .returning(move |_, _, _, _| unsafe {
                SetLastError(WIN32_ERROR(code));
                HANDLE(std::ptr::null_mut::<c_void>())
            });
        match DivertInner::<NetworkLayer, _>::new(
            backend,
            "false",
            WinDivertLayer::Network,
            0,
            WinDivertFlags::default(),
        ) {
            Ok(_) => panic!("open should have failed"),
            Err(error) => error,
        }
    }

    fn recv_failing_with(code: u32) -> WinDivertError {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_open()
            .times(1)
            .returning(|_, _, _, _| HANDLE(std::ptr::without_provenance_mut::<c_void>(1)));
        backend
            .expect_recv()
            .times(1)
            .returning(move |_, _, _, _, _| unsafe {
                SetLastError(WIN32_ERROR(code));
                BOOL(0)
            });
        let divert = DivertInner::<NetworkLayer, _>::new(
            backend,
            "false",
            WinDivertLayer::Network,
            0,
            WinDivertFlags::default(),
        )
        .expect("open should succeed");
        let mut buffer = vec![0; 1500];
        divert
            .recv(&mut buffer[..])
            .expect_err("recv should have failed")
    }

    fn send_divert(backend: MockDivertBackend) -> DivertInner<NetworkLayer, MockDivertBackend> {
        let mut backend = backend;
        backend
            .expect_open()
            .times(1)
            .returning(|_, _, _, _| HANDLE(std::ptr::without_provenance_mut::<c_void>(1)));
        DivertInner::<NetworkLayer, _>::new(
            backend,
            "false",
            WinDivertLayer::Network,
            0,
            WinDivertFlags::default(),
        )
        .expect("open should succeed")
    }

    fn test_packet() -> WinDivertPacket<'static, NetworkLayer> {
        WinDivertPacket {
            address: unsafe { WinDivertAddress::<NetworkLayer>::new() },
            data: std::borrow::Cow::Borrowed(crate::test_data::ECHO_REQUEST),
        }
    }

    fn send_failing_with(code: u32) -> WinDivertError {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_send()
            .times(1)
            .returning(move |_, _, _, _, _| unsafe {
                SetLastError(WIN32_ERROR(code));
                BOOL(0)
            });
        send_divert(backend)
            .send(&test_packet())
            .expect_err("send should have failed")
    }

    fn send_ex_failing_with(code: u32) -> WinDivertError {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_send_ex()
            .times(1)
            .returning(move |_, _, _, _, _, _, _, _| unsafe {
                SetLastError(WIN32_ERROR(code));
                BOOL(0)
            });
        send_divert(backend)
            .send_ex(&[test_packet()])
            .expect_err("send_ex should have failed")
    }

    #[test]
    fn test_error_send_host_unreachable() {
        assert!(matches!(
            send_failing_with(1232),
            WinDivertError::Send(WinDivertSendError::HostUnrachable)
        ));
    }

    #[test]
    fn test_error_send_shutdown_handle() {
        assert!(matches!(
            send_failing_with(232),
            WinDivertError::Send(WinDivertSendError::ShutdownHandle)
        ));
    }

    #[test]
    fn test_error_send_sys_error() {
        assert!(matches!(send_failing_with(2), WinDivertError::OSError(_)));
    }

    #[test]
    fn test_error_send_ex_host_unreachable() {
        assert!(matches!(
            send_ex_failing_with(1232),
            WinDivertError::Send(WinDivertSendError::HostUnrachable)
        ));
    }

    #[test]
    fn test_error_send_ex_shutdown_handle() {
        assert!(matches!(
            send_ex_failing_with(232),
            WinDivertError::Send(WinDivertSendError::ShutdownHandle)
        ));
    }

    #[test]
    fn test_error_send_ex_sys_error() {
        assert!(matches!(
            send_ex_failing_with(2),
            WinDivertError::OSError(_)
        ));
    }

    #[test]
    fn test_error_send_ex_too_many_packets_does_not_call_driver() {
        let mut backend = MockDivertBackend::new();
        backend.expect_send_ex().times(0);
        let divert = send_divert(backend);
        let packets: Vec<_> = (0..=WinDivert::MAX_BATCH as usize)
            .map(|_| test_packet())
            .collect();
        assert_eq!(packets.len(), 256);
        let error = divert.send_ex(&packets).unwrap_err();
        assert!(matches!(
            error,
            WinDivertError::Send(WinDivertSendError::TooManyPackets)
        ));
    }

    #[test]
    fn test_send_error_from_win32_error() {
        assert!(matches!(
            WinDivertSendError::try_from(WIN32_ERROR(1232)),
            Ok(WinDivertSendError::HostUnrachable)
        ));
        assert!(matches!(
            WinDivertSendError::try_from(WIN32_ERROR(232)),
            Ok(WinDivertSendError::ShutdownHandle)
        ));
        assert!(WinDivertSendError::try_from(WIN32_ERROR(5)).is_err());
    }

    #[test]
    fn test_send_error_display() {
        assert_eq!(
            WinDivertSendError::TooManyPackets.to_string(),
            "Provided packet slice is too large"
        );
        assert_eq!(
            WinDivertSendError::BufferTooLarge.to_string(),
            "Packet data is too large to be sent"
        );
    }
    #[test]
    fn test_error_open_missing_sys() {
        let error = open_failing_with(2);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::MissingSYS)
        ));
    }

    #[test]
    fn test_error_open_access_denied() {
        let error = open_failing_with(5);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::AccessDenied)
        ));
    }

    #[test]
    fn test_error_open_invalid_parameter() {
        let error = open_failing_with(87);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::InvalidParameter)
        ));
    }

    #[test]
    fn test_error_open_invalid_image_hash() {
        let error = open_failing_with(577);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::InvalidImageHash)
        ));
    }

    #[test]
    fn test_error_open_incompatible_version() {
        let error = open_failing_with(654);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::IncompatibleVersion)
        ));
    }

    #[test]
    fn test_error_open_missing_install() {
        let error = open_failing_with(1060);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::MissingInstall)
        ));
    }

    #[test]
    fn test_error_open_driver_blocked() {
        let error = open_failing_with(1257);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::DriverBlocked)
        ));
    }

    #[test]
    fn test_error_open_base_filtering_engine_disabled() {
        let error = open_failing_with(1753);
        assert!(matches!(
            error,
            WinDivertError::Open(WinDivertOpenError::BaseFilteringEngineDisabled)
        ));
    }

    #[test]
    fn test_error_open_sys_error() {
        let error = open_failing_with(1);
        assert!(matches!(error, WinDivertError::OSError(_)));
    }

    #[test]
    fn test_error_recv_insufficient_buffer() {
        let error = recv_failing_with(122);
        assert!(matches!(
            error,
            WinDivertError::Recv(WinDivertRecvError::InsufficientBuffer)
        ));
    }

    #[test]
    fn test_error_recv_no_data() {
        let error = recv_failing_with(232);
        assert!(matches!(
            error,
            WinDivertError::Recv(WinDivertRecvError::NoData)
        ));
    }

    #[test]
    fn test_error_recv_sys_error() {
        let error = recv_failing_with(2);
        assert!(matches!(error, WinDivertError::OSError(_)));
    }
}
