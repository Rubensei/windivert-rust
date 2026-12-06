//! Driver path validation for [`WinDivert::install`](crate::WinDivert::install)
use std::path::{Component, Path, Prefix};

use crate::error::WinDivertError;

/// Check if it is an absolute path to an existing regular file on a local volume.
pub(crate) fn validate_driver_path(path: &Path) -> Result<(), WinDivertError> {
    if !path.is_absolute() {
        return Err(WinDivertError::InvalidDriverPath(path.to_path_buf()));
    }

    if let Some(Component::Prefix(prefix)) = path.components().next() {
        if matches!(prefix.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..)) {
            return Err(WinDivertError::InvalidDriverPath(path.to_path_buf()));
        }
    }
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        _ => Err(WinDivertError::InvalidDriverPath(path.to_path_buf())),
    }
}

#[cfg(test)]
mod test {
    use std::path::PathBuf;

    use super::*;

    fn assert_invalid(path: &Path) {
        match validate_driver_path(path) {
            Err(WinDivertError::InvalidDriverPath(rejected)) => assert_eq!(rejected, path),
            other => panic!("expected InvalidDriverPath for {path:?}, got {other:?}"),
        }
    }

    /// Temporary file removed on drop.
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("windivert-test-{}-{name}.sys", std::process::id()));
            std::fs::write(&path, b"").unwrap();
            Self(path)
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn relative_path_is_rejected() {
        assert_invalid(Path::new("WinDivert64.sys"));
        assert_invalid(Path::new(r".\WinDivert64.sys"));
        // Drive-relative and root-relative paths are not absolute either.
        assert_invalid(Path::new(r"C:WinDivert64.sys"));
        assert_invalid(Path::new(r"\WinDivert64.sys"));
    }

    #[test]
    fn unc_path_is_rejected() {
        assert_invalid(Path::new(r"\\server\share\WinDivert64.sys"));
        assert_invalid(Path::new(r"\\?\UNC\server\share\WinDivert64.sys"));
    }

    #[test]
    #[cfg_attr(
        miri,
        ignore = "touches the file system, unsupported with Miri isolation"
    )]
    fn nonexistent_path_is_rejected() {
        let path =
            std::env::temp_dir().join(format!("windivert-test-{}-missing.sys", std::process::id()));
        assert_invalid(&path);
    }

    #[test]
    #[cfg_attr(
        miri,
        ignore = "touches the file system, unsupported with Miri isolation"
    )]
    fn directory_is_rejected() {
        assert_invalid(&std::env::temp_dir());
    }

    #[test]
    #[cfg_attr(
        miri,
        ignore = "touches the file system, unsupported with Miri isolation"
    )]
    fn existing_absolute_file_is_accepted() {
        let file = TempFile::new("valid");
        assert!(file.0.is_absolute());
        assert!(validate_driver_path(&file.0).is_ok());
    }

    #[test]
    fn install_rejects_relative_path_before_touching_the_scm() {
        let result = crate::WinDivert::install(Path::new("WinDivert64.sys"));
        assert!(matches!(result, Err(WinDivertError::InvalidDriverPath(_))));
    }
}
