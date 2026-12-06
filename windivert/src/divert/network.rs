use crate::address::WinDivertAddress;
use crate::utils::*;

use super::*;

impl WinDivert<NetworkLayer> {
    /// WinDivert constructor for network layer.
    pub fn network(
        filter: impl AsRef<str>,
        priority: i16,
        flags: WinDivertFlags,
    ) -> Result<Self, WinDivertError> {
        Self::new(filter.as_ref(), WinDivertLayer::Network, priority, flags)
    }

    /// Single packet blocking recv function.
    pub fn recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<WinDivertPacket<'a, NetworkLayer>, WinDivertError> {
        self.inner.recv(buffer)
    }

    /// Single packet blocking recv that won't error with [`WinDivertRecvError::InsufficientBuffer`] and will return a [partial packet](`WinDivertPartialPacket`) instead.
    pub fn partial_recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<PacketEither<'a, NetworkLayer>, WinDivertError> {
        self.inner.partial_recv(buffer)
    }

    /// Batched blocking recv function.
    pub fn recv_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
    ) -> Result<Vec<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        self.inner.recv_ex(buffer, packet_count)
    }

    /// Single packet send function.
    pub fn send(&self, packet: &WinDivertPacket<NetworkLayer>) -> Result<u32, WinDivertError> {
        self.inner.send(packet)
    }

    /// Batched packet send function.
    /// Windivert only allows up to [`WINDIVERT_BATCH_MAX`](windivert_sys::WINDIVERT_BATCH_MAX) packets to be sent at once.
    pub fn send_ex<'packets, 'data: 'packets>(
        &self,
        packets: &'packets [WinDivertPacket<'data, NetworkLayer>],
    ) -> Result<u32, WinDivertError> {
        self.inner.send_ex(packets)
    }

    /// Single packet blocking recv function with timeout.
    /// A timeout of 0 will return the queued data without blocking
    pub fn recv_wait<'a>(
        &self,
        buffer: &'a mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        self.inner.recv_wait(buffer, timeout_ms)
    }

    /// Batched blocking recv function with timeout.
    /// A timeout of 0 will return the queued data without blocking
    pub fn recv_wait_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
        timeout_ms: u32,
    ) -> Result<Vec<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        self.inner.recv_wait_ex(buffer, packet_count, timeout_ms)
    }
}

impl<B: DivertBackend> DivertInner<NetworkLayer, B> {
    pub(crate) fn recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<WinDivertPacket<'a, NetworkLayer>, WinDivertError> {
        self.internal_recv(Some(buffer))
    }

    pub(crate) fn partial_recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<PacketEither<'a, NetworkLayer>, WinDivertError> {
        self.internal_partial_recv(Some(buffer))
    }

    pub(crate) fn recv_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
    ) -> Result<Vec<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        let (mut buffer, addresses) = self.internal_recv_ex(Some(buffer), packet_count)?;
        let mut packets = Vec::with_capacity(addresses.len());
        for addr in addresses.into_iter() {
            packets.push(WinDivertPacket {
                address: WinDivertAddress::<NetworkLayer>::from_raw(addr),
                data: buffer
                    .map(|inner_buffer| {
                        let (tail, data) = prepare_internet_slice_data(inner_buffer);
                        buffer = Some(tail);
                        data
                    })
                    .unwrap_or_default(),
            });
        }
        Ok(packets)
    }

    pub(crate) fn send(
        &self,
        packet: &WinDivertPacket<NetworkLayer>,
    ) -> Result<u32, WinDivertError> {
        self.internal_send(packet)
    }

    pub(crate) fn send_ex<'packets, 'data: 'packets>(
        &self,
        packets: &'packets [WinDivertPacket<'data, NetworkLayer>],
    ) -> Result<u32, WinDivertError> {
        self.internal_send_ex(packets)
    }

    pub(crate) fn recv_wait<'a>(
        &self,
        buffer: &'a mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        self.internal_recv_wait_ex(Some(buffer), 1, timeout_ms)
            .map(|result| {
                let Some((data, addr)) = result else {
                    return None;
                };
                Some(WinDivertPacket {
                    address: WinDivertAddress::<NetworkLayer>::from_raw(addr[0]),
                    data: data.unwrap_or_default().into(),
                })
            })
    }

    pub(crate) fn recv_wait_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
        timeout_ms: u32,
    ) -> Result<Vec<WinDivertPacket<'a, NetworkLayer>>, WinDivertError> {
        let Some((mut buffer, addresses)) =
            self.internal_recv_wait_ex(Some(buffer), packet_count, timeout_ms)?
        else {
            return Ok(Vec::new());
        };
        let mut packets = Vec::with_capacity(addresses.len());
        for addr in addresses.into_iter() {
            packets.push(WinDivertPacket {
                address: WinDivertAddress::<NetworkLayer>::from_raw(addr),
                data: buffer
                    .map(|inner_buffer| {
                        let (tail, data) = prepare_internet_slice_data(inner_buffer);
                        buffer = Some(tail);
                        data
                    })
                    .unwrap_or_default(),
            });
        }
        Ok(packets)
    }
}
#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::core::backend::{MockDivertBackend, MockOverlappedIo};
    use windows::Win32::Foundation::SetLastError;

    const EX_TEST_PACKET_COUNT: u8 = 5;

    fn setup_divert(backend: MockDivertBackend) -> DivertInner<NetworkLayer, MockDivertBackend> {
        DivertInner {
            handle: Arc::new(HANDLE(std::ptr::without_provenance_mut::<c_void>(1))),
            tls_index: TlsIndex::alloc_tls().unwrap(),
            backend,
            _layer: PhantomData::<NetworkLayer>,
        }
    }

    #[test]
    fn recv_ok() {
        let mut backend = MockDivertBackend::new();
        backend.expect_recv().times(1).returning(
            |_, packet, packet_len, recv_len, address| unsafe {
                let mut buffer =
                    std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                *recv_len = buffer.write(crate::test_data::ECHO_REQUEST).unwrap() as u32;
                *address = WINDIVERT_ADDRESS::default();
                BOOL(1)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500];
        let packet = divert.recv(&mut buffer[..]);
        assert!(packet.is_ok());
        let packet = packet.unwrap();
        assert_eq!(packet.data[..], crate::test_data::ECHO_REQUEST[..]);
    }

    #[test]
    fn recv_without_address_write_returns_zeroed_address() {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_recv()
            .times(1)
            .returning(|_, _, _, recv_len, _| unsafe {
                // Driver succeeds but writes neither the packet nor the address
                *recv_len = 0;
                BOOL(1)
            });
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500];
        let packet = divert.recv(&mut buffer[..]).unwrap();
        let raw: &WINDIVERT_ADDRESS = packet.address.as_ref();
        let bytes = unsafe {
            std::slice::from_raw_parts(raw as *const _ as *const u8, size_of::<WINDIVERT_ADDRESS>())
        };
        assert!(bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn partial_recv_full() {
        let mut backend = MockDivertBackend::new();
        backend.expect_recv().times(1).returning(
            |_, packet, packet_len, recv_len, address| unsafe {
                let mut buffer =
                    std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                *recv_len = buffer.write(crate::test_data::ECHO_REQUEST).unwrap() as u32;
                *address = WINDIVERT_ADDRESS::default();
                BOOL(1)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500];
        let packet = divert.partial_recv(&mut buffer[..]);
        assert!(packet.is_ok());
        let packet = packet.unwrap();
        match packet {
            PacketEither::Partial(_) => assert!(false),
            PacketEither::Full(packet) => {
                assert_eq!(packet.data[..], crate::test_data::ECHO_REQUEST[..]);
            }
        };
    }

    #[test]
    fn partial_recv_partial() {
        let mut backend = MockDivertBackend::new();
        backend.expect_recv().times(1).returning(
            |_, packet, packet_len, recv_len, address| unsafe {
                let mut buffer =
                    std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                *recv_len = buffer.write(crate::test_data::ECHO_REQUEST).unwrap() as u32;
                *address = WINDIVERT_ADDRESS::default();
                SetLastError(windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER);
                BOOL(0)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; crate::test_data::ECHO_REQUEST.len() - 10];
        let packet = divert.partial_recv(&mut buffer[..]);
        assert!(packet.is_ok());
        let packet = packet.unwrap();
        match packet {
            PacketEither::Full(_) => assert!(false),
            PacketEither::Partial(partial_packet) => {
                assert_eq!(
                    partial_packet.data[..],
                    crate::test_data::ECHO_REQUEST[..partial_packet.data.len()]
                );
            }
        };
    }

    #[test]
    fn recv_ex_ok() {
        let mut backend = MockDivertBackend::new();
        backend.expect_recv_ex().times(1).returning(
            |_, packet, packet_len, recv_len, _, addr, addr_len, _| unsafe {
                let packet_count = *addr_len as usize / size_of::<WINDIVERT_ADDRESS>();
                assert!(packet_len as usize > packet_count * crate::test_data::ECHO_REQUEST.len());
                let buffer = std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                let addresses = std::slice::from_raw_parts_mut(addr, packet_count);
                let mut index = 0;
                for address in &mut addresses[..] {
                    *address = WINDIVERT_ADDRESS::default();

                    buffer[index..index + crate::test_data::ECHO_REQUEST.len()]
                        .copy_from_slice(crate::test_data::ECHO_REQUEST);
                    index += crate::test_data::ECHO_REQUEST.len();
                }
                *recv_len = index as u32;
                BOOL(1)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500 * EX_TEST_PACKET_COUNT as usize];
        let packets = divert.recv_ex(&mut buffer[..], EX_TEST_PACKET_COUNT);
        assert!(packets.is_ok());
        let packets = packets.unwrap();
        assert_eq!(EX_TEST_PACKET_COUNT as usize, packets.len());
        for packet in packets.iter() {
            assert_eq!(packet.data[..], crate::test_data::ECHO_REQUEST[..]);
        }
    }

    #[test]
    fn recv_wait_ok() {
        let mut overlapped = MockOverlappedIo::new();
        overlapped.expect_as_raw_mut().returning(std::ptr::null_mut);
        overlapped.expect_wait_for_object().returning(|_| Ok(true));
        overlapped
            .expect_get_result()
            .returning(|| Ok(crate::test_data::ECHO_REQUEST.len() as u32));
        let mut backend = MockDivertBackend::new();
        backend
            .expect_overlapped()
            .times(1)
            .return_once(move |_, _| Ok(overlapped));
        backend.expect_recv_ex().times(1).returning(
            |_, packet, packet_len, _, _, addr, addr_len, _| unsafe {
                assert_eq!(size_of::<WINDIVERT_ADDRESS>(), *addr_len as usize);
                assert!(packet_len as usize > crate::test_data::ECHO_REQUEST.len());
                let buffer = std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                *addr = WINDIVERT_ADDRESS::default();
                buffer[0..crate::test_data::ECHO_REQUEST.len()]
                    .copy_from_slice(&crate::test_data::ECHO_REQUEST[..]);
                SetLastError(ERROR_IO_PENDING);
                BOOL(0)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500];
        let packet = divert.recv_wait(&mut buffer[..], 100);
        assert!(packet.is_ok());
        let packet = packet.unwrap().unwrap();
        assert_eq!(packet.data[..], crate::test_data::ECHO_REQUEST[..]);
    }

    #[test]
    fn recv_ex_wait_ok() {
        let mut overlapped = MockOverlappedIo::new();
        overlapped.expect_as_raw_mut().returning(std::ptr::null_mut);
        overlapped.expect_wait_for_object().returning(|_| Ok(true));
        overlapped.expect_get_result().returning(|| {
            Ok(crate::test_data::ECHO_REQUEST.len() as u32 * EX_TEST_PACKET_COUNT as u32)
        });
        let mut backend = MockDivertBackend::new();
        backend
            .expect_overlapped()
            .times(1)
            .return_once(move |_, _| Ok(overlapped));
        backend.expect_recv_ex().times(1).returning(
            |_, packet, packet_len, _, _, addr, addr_len, _| unsafe {
                let packet_count = *addr_len as usize / size_of::<WINDIVERT_ADDRESS>();
                assert!(packet_len as usize > packet_count * crate::test_data::ECHO_REQUEST.len());
                let buffer = std::slice::from_raw_parts_mut(packet as *mut u8, packet_len as usize);
                let addresses = std::slice::from_raw_parts_mut(addr, packet_count);
                let mut index = 0;
                for address in &mut addresses[..] {
                    *address = WINDIVERT_ADDRESS::default();

                    buffer[index..index + crate::test_data::ECHO_REQUEST.len()]
                        .copy_from_slice(crate::test_data::ECHO_REQUEST);
                    index += crate::test_data::ECHO_REQUEST.len();
                }
                SetLastError(ERROR_IO_PENDING);
                BOOL(0)
            },
        );
        let divert = setup_divert(backend);
        let mut buffer = vec![0; 1500 * EX_TEST_PACKET_COUNT as usize];
        let packets = divert.recv_wait_ex(&mut buffer[..], EX_TEST_PACKET_COUNT, 100);
        assert!(packets.is_ok());
        let packets = packets.unwrap();
        assert_eq!(EX_TEST_PACKET_COUNT as usize, packets.len());
        for packet in packets.iter() {
            assert_eq!(packet.data[..], crate::test_data::ECHO_REQUEST[..]);
        }
    }

    #[test]
    fn send_ok() {
        let mut backend = MockDivertBackend::new();
        backend
            .expect_send()
            .times(1)
            .returning(|_, packet, packet_len, send_len, _| unsafe {
                let buffer = std::slice::from_raw_parts(packet as *const u8, packet_len as usize);
                assert_eq!(buffer, crate::test_data::ECHO_REQUEST);
                *send_len = packet_len;
                BOOL(1)
            });
        let divert = setup_divert(backend);
        let packet = WinDivertPacket {
            address: unsafe { WinDivertAddress::<NetworkLayer>::new() },
            data: Cow::Borrowed(crate::test_data::ECHO_REQUEST),
        };
        let result = divert.send(&packet);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), crate::test_data::ECHO_REQUEST.len() as u32);
    }

    #[test]
    fn send_ex_ok() {
        let mut backend = MockDivertBackend::new();
        backend.expect_send_ex().times(1).returning(
            |_, packet, packet_len, send_len, _, _, _, _| unsafe {
                let buffer = std::slice::from_raw_parts(packet as *const u8, packet_len as usize);
                assert_eq!(
                    buffer,
                    crate::test_data::ECHO_REQUEST.repeat(EX_TEST_PACKET_COUNT as usize)
                );
                *send_len = packet_len;
                BOOL(1)
            },
        );
        let divert = setup_divert(backend);
        let packets: Vec<_> = (0..EX_TEST_PACKET_COUNT)
            .map(|_| WinDivertPacket {
                address: unsafe { WinDivertAddress::<NetworkLayer>::new() },
                data: Cow::Borrowed(crate::test_data::ECHO_REQUEST),
            })
            .collect();
        let result = divert.send_ex(&packets);
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            (crate::test_data::ECHO_REQUEST.len() * EX_TEST_PACKET_COUNT as usize) as u32
        );
    }
}
