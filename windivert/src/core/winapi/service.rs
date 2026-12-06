use windows::{
    Win32::{
        Foundation::{
            ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_CANNOT_ACCEPT_CTRL,
            ERROR_SERVICE_DISABLED, ERROR_SERVICE_EXISTS, ERROR_SERVICE_MARKED_FOR_DELETE,
            ERROR_SERVICE_NOT_ACTIVE, WIN32_ERROR,
        },
        Storage::FileSystem::DELETE,
        System::Services::{
            ControlService, CreateServiceW, DeleteService, OpenServiceW, QueryServiceStatus,
            SC_HANDLE, SERVICE_CONTROL_STOP, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL,
            SERVICE_KERNEL_DRIVER, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
            SERVICE_STATUS, SERVICE_STOP, StartServiceW,
        },
    },
    core::{HSTRING, Owned, PCWSTR, w},
};

use super::sc_manager::ScManager;

/// Filter out the listed Win32 error codes.
macro_rules! ok_on_win32_errors {
    ($result:expr, $($code:expr),+ $(,)?) => {
        match $result {
            Err(error)
                if ::windows::Win32::Foundation::WIN32_ERROR::from_error(&error)
                    .is_some_and(|code| $(code == $code)||+) =>
            {
                Ok(())
            }
            result => result,
        }
    };
}

#[derive(Debug)]
pub(crate) struct WinDivertDriverService {
    handle: Owned<SC_HANDLE>,
}

impl WinDivertDriverService {
    const WINDIVERT_DEVICE_NAME: PCWSTR = w!("WinDivert");

    /// Access rights needed to start the driver, check that it is running and mark it for deletion.
    pub const INSTALL_ACCESS: u32 = SERVICE_START | SERVICE_QUERY_STATUS | DELETE.0;
    /// Access rights needed to stop the driver.
    pub const UNINSTALL_ACCESS: u32 = SERVICE_STOP;

    pub fn open(manager: &ScManager, access: u32) -> Result<Self, windows::core::Error> {
        Ok(Self {
            handle: unsafe {
                Owned::new(OpenServiceW(
                    manager.into(),
                    Self::WINDIVERT_DEVICE_NAME,
                    access,
                )?)
            },
        })
    }

    /// Create the kernel driver service for the image at `path`.
    /// If the service was created concurrently, it is opened instead.
    pub fn install(manager: &ScManager, path: &HSTRING) -> Result<Self, windows::core::Error> {
        let created = unsafe {
            CreateServiceW(
                manager.into(),
                Self::WINDIVERT_DEVICE_NAME,
                Self::WINDIVERT_DEVICE_NAME,
                Self::INSTALL_ACCESS,
                SERVICE_KERNEL_DRIVER,
                SERVICE_DEMAND_START,
                SERVICE_ERROR_NORMAL,
                path,
                None,
                None,
                None,
                None,
                None,
            )
        };
        match created {
            // SAFETY: The handle was just returned by `CreateServiceW` and is owned by the current method.
            Ok(handle) => Ok(Self {
                handle: unsafe { Owned::new(handle) },
            }),
            Err(error) if WIN32_ERROR::from_error(&error) == Some(ERROR_SERVICE_EXISTS) => {
                Self::open(manager, Self::INSTALL_ACCESS)
            }
            Err(error) => Err(error),
        }
    }

    /// Start the driver service
    /// Succeeds if it is already running.
    pub fn start(&self) -> Result<(), windows::core::Error> {
        match unsafe { StartServiceW(*self.handle, None) } {
            // Service reports disabled when marked for deletion
            Err(error) if Some(ERROR_SERVICE_DISABLED) == WIN32_ERROR::from_error(&error) => {
                match self.is_running() {
                    Ok(true) => Ok(()),
                    Ok(false) | Err(_) => Err(error),
                }
            }
            result => ok_on_win32_errors!(result, ERROR_SERVICE_ALREADY_RUNNING),
        }
    }

    fn is_running(&self) -> Result<bool, windows::core::Error> {
        let mut status = SERVICE_STATUS::default();
        unsafe { QueryServiceStatus(*self.handle, &mut status)? };
        Ok(status.dwCurrentState == SERVICE_RUNNING)
    }

    pub fn mark_for_deletion(&self) -> Result<(), windows::core::Error> {
        ok_on_win32_errors!(
            unsafe { DeleteService(*self.handle) },
            ERROR_SERVICE_MARKED_FOR_DELETE
        )
    }

    pub fn stop(&self) -> Result<(), windows::core::Error> {
        let mut status = SERVICE_STATUS::default();
        // ControlService(SERVICE_CONTROL_STOP) only fails with ERROR_SERVICE_CANNOT_ACCEPT_CTRL
        // while the service is STOP_PENDING, so it is treated as success like an already
        // stopped service.
        ok_on_win32_errors!(
            unsafe { ControlService(*self.handle, SERVICE_CONTROL_STOP, &mut status) },
            ERROR_SERVICE_NOT_ACTIVE,
            ERROR_SERVICE_CANNOT_ACCEPT_CTRL,
        )
    }
}

/// Registers the WinDivert event-log source pointing at the driver image in `path`.
pub(crate) fn register_event_source(path: &HSTRING) -> Result<(), windows::core::Error> {
    let key = windows_registry::LOCAL_MACHINE
        .options()
        .create()
        .write()
        .volatile()
        .open(r"System\CurrentControlSet\Services\EventLog\System\WinDivert")?;
    key.set_hstring("EventMessageFile", path)?;
    key.set_u32("TypesSupported", 7)?;
    Ok(())
}

#[cfg(test)]
mod test {
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_INVALID_IMAGE_HASH};

    use super::*;

    fn fail(code: WIN32_ERROR) -> Result<(), windows::core::Error> {
        Err(windows::core::Error::from_hresult(code.to_hresult()))
    }

    #[test]
    fn listed_error_is_ok() {
        let result = ok_on_win32_errors!(
            fail(ERROR_SERVICE_ALREADY_RUNNING),
            ERROR_SERVICE_ALREADY_RUNNING
        );
        assert!(result.is_ok());
    }

    #[test]
    fn any_of_several_listed_errors_is_ok() {
        for code in [ERROR_SERVICE_NOT_ACTIVE, ERROR_SERVICE_CANNOT_ACCEPT_CTRL] {
            let result = ok_on_win32_errors!(
                fail(code),
                ERROR_SERVICE_NOT_ACTIVE,
                ERROR_SERVICE_CANNOT_ACCEPT_CTRL,
            );
            assert!(result.is_ok(), "{code:?} should be treated as success");
        }
    }

    #[test]
    fn other_errors_are_reported() {
        for code in [ERROR_INVALID_IMAGE_HASH, ERROR_ACCESS_DENIED] {
            let error = ok_on_win32_errors!(fail(code), ERROR_SERVICE_ALREADY_RUNNING).unwrap_err();
            assert_eq!(WIN32_ERROR::from_error(&error), Some(code));
        }
    }

    #[test]
    fn success_is_preserved() {
        let result: Result<(), windows::core::Error> = Ok(());
        assert!(ok_on_win32_errors!(result, ERROR_SERVICE_ALREADY_RUNNING).is_ok());
    }
}
