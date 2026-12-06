# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Fix non capturing layers returning `WinDivertRecvError::NoData` on wait variants of `recv`
- Fix `WinDivert::install()` error handling reporting success on service start errors.
- Fix driver event-log registry initialization. Failing to register the event source no longer aborts `WinDivert::install()`.
- Avoid possible panics in winapi abstraction drops.
- Avoid passing the buffer to the driver through a pointer derived from a shared borrow on `recv` methods.
- Avoid reading an uninitialized address in `recv` / `partial_recv` when the driver doesn't write it.
- Fix `WinDivertPacket::dec_ttl()` writing through a borrowed (read-only) buffer.
- Send methods now return `WinDivertSendError::BufferTooLarge` instead of silently truncating lengths above `u32::MAX`.

### Changed

- Updated `windows` dependencies to 0.101
- Removed unused `windows` crate features
- Added `windows-registry` dependency (0.101) and removed the `Win32_System_Registry` feature
  from `windows`.
- Updated MSRV to 1.85 and rust to 2024 edition
- **BREAKING**: `WinDivert::install()` requires an absolute path to an existing driver file on a
  local volume. Added new `WinDivertError::InvalidDriverPath` variant to reflect install path errors.
- **BREAKING**: `WinDivertPacket::dec_ttl()` now returns a `#[must_use]` `bool`: `false` when the
  TTL / hop limit would reach zero.
- **BREAKING**: Added `WinDivertSendError::BufferTooLarge`. Exhaustive matches on
  `WinDivertSendError` no longer compile and must handle the new variant.
- Internal refactor with no public API change to improve testing and add MIRI checks support.
- Added MIRI CI job

## [Unreleased-sys]

### Fixed

- Cross compilation path issues in `windivert-sys` gnu build script.
- Fix a false error on `WinDivert::uninstall()`
- Fix missing `WinDivertDllEntry` entry point in the `vendored` gnu dll

### Changed

- Updated MSRV to 1.85 and rust to 2024 edition

## [sys-0.11.0-beta.2] - 2025-10-11

### Added

- Add `BOOL` type alias to increase clarity in return types

### Changed

- Fix `WinDivertHelperParsePacket` signature (#23)
- MSRV updated to 1.64

## [0.7.0-beta.4] - 2025-09-25

### Changed

- Make `recv_wait` return `Ok(None)` whenever there is no queued data.

### Fixed

- Fix incorrect shutdown handling on non blocking `recv_wait` calls.

### Removed

- Removed `WinDivertError::Timeout`

## [0.7.0-beta.3] - 2025-09-25

### Changed

- Make `recv_wait_ex` not blocking when `timeout_ms` is `0`.
- Change `recv_wait` return type. `Ok(None)` is returned when `timeout_ms` is 0 and there is no queued data

## [0.7.0-beta.2] - 2025-09-24

### Added

- Add `shutdown_recv()` and `shutdown_send()` methods to `ShutdownHandle`.

### Changed

- Added `ShutdownHandle` variant to `WinDivertSendError` to indicate that the
  send operation was attempted on a handle that has been shutdown.
- Make `recv_wait` not blocking when `timeout_ms` is `0`.

## [0.7.0-beta.1] - 2025-08-10

### Added

- Add `Drop` implementation for `WinDivert` to automatically close the handle
  when it goes out of scope.
- Add `ShutdownHandle` struct to improve multithreaded handle shutdown
  ergonomics.
- Add `WinDivert::shutdown_handle(&self)` to create a `ShutdownHandle` for the
  current instance.

### Changed

- MSRV bumped to 1.83
- Bump `windows` to 0.61
- Bump `etherparse` to 0.18
- Bump `thiserror` to 2.0
- Changed `WinDivert::close()` method to be consuming, and remove it's `action`
  parameter.

### Removed

- Removed `CloseAction`
- Removed `Windivert::shutdown()` method in favor of
  `Windivert::shutdown_handle()`.

## [sys-0.11.0-beta.1] - 2025-08-10

### Changed

- Bump `thiserror` to 2.0

## [0.7.0-beta.0] - 2024-12-08

### Added

- Add `wait` recv methods back
- Partial single recv `WinDivert::partial_recv()`
- `WinDivertSendError`
- Add `WinDivert<()>::install(path: &Path)`
- Internal abstractions over low level apis to facilitate testing

### Changed

- MSRV bumped to 1.74
- `WinDivertError` has a `Send` variant
- `WinDivert::recv()` and `WinDivert::recv_ex()` buffer made mandatory on data
  capturing layers and removed from non-capturing layers.
- Bumped `windows-rs` to 0.58.0
- Code refactor and cleanup
- Removed IOError variant from `WinDivertError`

### Fixed

- All generic OS errors will be properly handled as `WinDivertError::OsError`

## [sys-0.11.0-beta.0] - 2024-12-08

### Changed

- Remove `windows` to decouple this crate from `windows-sys`
- Replace `std::os::raw` with `core::ffi`
- Fix typo in enum variant name: `WinDivertEvent::FlowStablished` to
  `WinDivertEvent::FlowEstablished`

## [0.6.0]

### Added

- Add `static` feature to statically link to windivert library.

## [sys-0.10.0]

### Added

- Add `WinDivertFlags::<layer>_default` methods.
- Add `static` feature to statically link to windivert library.

### Changed

- Refactor build scripts.

## [sys-0.9.3] - 2023-04-03

### Fixed

- Fix wrong comparison in `MF` and `DF` flag getters

## [sys-0.9.2] - 2023-03-23

### Fixed

- Downgrade windows to `0.43` to avoid build issues with `windivert` due to
  different windows versions

## [0.5.5] - 2023-03-23

### Added

- Add `WinDivert::<()>::MAX_BATCH`

### Fixed

- Fix `close` errors due to double inner close call

## [sys-0.9.1] - 2023-02-06

### Fixed

- Fix logic error in bitflag methods
  ([#2](https://github.com/Rubensei/windivert-rust/issues/2))
- Fix incorrect links in documentation
  ([#3](https://github.com/Rubensei/windivert-rust/issues/3))

## [0.5.3] - 2023-01-07

### Fixed

- Fix `send_ex` error due to incorrect use of iterator.

## [0.5.3] - 2023-01-03

### Changed

- Add Debug and Clone trait bounds to the types used for typestate pattern

## [sys-0.9.0] - 2022-12-21

### Added

- Initial tagged release

## [0.5.1] - 2022-12-21

### Changed

- Make typestate types public

## [0.5.0] - 2022-12-21

### Added

- Initial tagged release

[unreleased]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.6.0...HEAD
[unreleased-sys]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.11.0...HEAD
[sys-0.11.0-beta.2]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.11.0-beta.1...windivert-sys-0.11.0-beta.2
[0.7.0-beta.4]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.7.0-beta.3...windivert-0.7.0-beta.4
[0.7.0-beta.3]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.7.0-beta.2...windivert-0.7.0-beta.3
[0.7.0-beta.2]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.7.0-beta.1...windivert-0.7.0-beta.2
[0.7.0-beta.1]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.7.0-beta.0...windivert-0.7.0-beta.1
[sys-0.11.0-beta.1]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.11.0-beta.0...windivert-sys-0.11.0-beta.1
[0.7.0-beta.0]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.6.0...windivert-0.7.0-beta.0
[sys-0.11.0-beta.0]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.10.0...windivert-sys-0.11.0-beta.0
[0.6.0]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.5.5...windivert-0.6.0
[sys-0.10.0]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.9.3...windivert-sys-0.10.0
[sys-0.9.3]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.9.2...windivert-sys-0.9.3
[sys-0.9.2]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.9.1...windivert-sys-0.9.2
[0.5.5]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.5.4...windivert-0.5.5
[sys-0.9.1]: https://github.com/Rubensei/windivert-rust/compare/windivert-sys-0.9.0...windivert-sys-0.9.1
[0.5.4]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.5.3...windivert-0.5.4
[0.5.3]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.5.1...windivert-0.5.3
[sys-0.9.0]: https://github.com/Rubensei/windivert-rust/releases/tag/windivert-sys-0.9.0
[0.5.1]: https://github.com/Rubensei/windivert-rust/compare/windivert-0.5.0...windivert-0.5.1
[0.5.0]: https://github.com/Rubensei/windivert-rust/releases/tag/windivert-0.5.0
