/// Winapi abstractions and safe wrappers around some winapi concepts and blocking calls
pub(crate) mod winapi;

/// Backend traits that allow mocking the driver calls and overlapped I/O in tests
pub(crate) mod backend;
