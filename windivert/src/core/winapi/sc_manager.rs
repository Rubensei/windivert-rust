use windows::{
    Win32::System::Services::{OpenSCManagerW, SC_HANDLE},
    core::Owned,
};

#[derive(Debug)]
pub(crate) struct ScManager {
    handle: Owned<SC_HANDLE>,
}

impl ScManager {
    /// Opens the local service control manager with the given access rights
    /// (`SC_MANAGER_*` flags).
    pub fn new(access: u32) -> Result<Self, windows::core::Error> {
        Ok(Self {
            handle: unsafe { Owned::new(OpenSCManagerW(None, None, access)?) },
        })
    }
}

impl From<&ScManager> for SC_HANDLE {
    fn from(value: &ScManager) -> Self {
        *value.handle
    }
}
