use crate::address::WinDivertAddress;
use crate::prelude::*;
use crate::utils::*;

use super::{DivertBackend, DivertInner};

impl WinDivert<ForwardLayer> {
    /// WinDivert constructor for forward layer.
    pub fn forward(
        filter: impl AsRef<str>,
        priority: i16,
        flags: WinDivertFlags,
    ) -> Result<Self, WinDivertError> {
        Self::new(filter.as_ref(), WinDivertLayer::Forward, priority, flags)
    }

    /// Single packet blocking recv function.
    pub fn recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<WinDivertPacket<'a, ForwardLayer>, WinDivertError> {
        self.inner.recv(buffer)
    }

    /// Single packet blocking recv that won't error with [`WinDivertRecvError::InsufficientBuffer`] and will return a [partial packet](`WinDivertPartialPacket`) instead.
    pub fn partial_recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<PacketEither<'a, ForwardLayer>, WinDivertError> {
        self.inner.partial_recv(buffer)
    }

    /// Batched blocking recv function.
    pub fn recv_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
    ) -> Result<Vec<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        self.inner.recv_ex(buffer, packet_count)
    }

    /// Single packet send function.
    pub fn send(&self, packet: &WinDivertPacket<ForwardLayer>) -> Result<u32, WinDivertError> {
        self.inner.send(packet)
    }

    /// Batched packet send function.
    /// Windivert only allows up to [`WINDIVERT_BATCH_MAX`](windivert_sys::WINDIVERT_BATCH_MAX) packets to be sent at once.
    pub fn send_ex<'packets, 'data: 'packets>(
        &self,
        packets: &'packets [WinDivertPacket<'data, ForwardLayer>],
    ) -> Result<u32, WinDivertError> {
        self.inner.send_ex(packets)
    }

    /// Single packet blocking recv function with timeout.
    /// A timeout of 0 will return the queued data without blocking
    pub fn recv_wait<'a>(
        &self,
        buffer: &'a mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        self.inner.recv_wait(buffer, timeout_ms)
    }

    /// Batched blocking recv function with timeout.
    /// A timeout of 0 will return the queued data without blocking
    pub fn recv_wait_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
        timeout_ms: u32,
    ) -> Result<Vec<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        self.inner.recv_wait_ex(buffer, packet_count, timeout_ms)
    }
}

impl<B: DivertBackend> DivertInner<ForwardLayer, B> {
    pub(crate) fn recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<WinDivertPacket<'a, ForwardLayer>, WinDivertError> {
        self.internal_recv(Some(buffer))
    }

    pub(crate) fn partial_recv<'a>(
        &self,
        buffer: &'a mut [u8],
    ) -> Result<PacketEither<'a, ForwardLayer>, WinDivertError> {
        self.internal_partial_recv(Some(buffer))
    }

    pub(crate) fn recv_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
    ) -> Result<Vec<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        let (mut buffer, addresses) = self.internal_recv_ex(Some(buffer), packet_count)?;
        let mut packets = Vec::with_capacity(addresses.len());
        for addr in addresses.into_iter() {
            packets.push(WinDivertPacket {
                address: WinDivertAddress::<ForwardLayer>::from_raw(addr),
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
        packet: &WinDivertPacket<ForwardLayer>,
    ) -> Result<u32, WinDivertError> {
        self.internal_send(packet)
    }

    pub(crate) fn send_ex<'packets, 'data: 'packets>(
        &self,
        packets: &'packets [WinDivertPacket<'data, ForwardLayer>],
    ) -> Result<u32, WinDivertError> {
        self.internal_send_ex(packets)
    }

    pub(crate) fn recv_wait<'a>(
        &self,
        buffer: &'a mut [u8],
        timeout_ms: u32,
    ) -> Result<Option<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        self.internal_recv_wait_ex(Some(buffer), 1, timeout_ms)
            .map(|result| {
                let Some((data, addr)) = result else {
                    return None;
                };
                Some(WinDivertPacket {
                    address: WinDivertAddress::<ForwardLayer>::from_raw(addr[0]),
                    data: data.unwrap_or_default().into(),
                })
            })
    }

    pub(crate) fn recv_wait_ex<'a>(
        &self,
        buffer: &'a mut [u8],
        packet_count: u8,
        timeout_ms: u32,
    ) -> Result<Vec<WinDivertPacket<'a, ForwardLayer>>, WinDivertError> {
        let Some((mut buffer, addresses)) =
            self.internal_recv_wait_ex(Some(buffer), packet_count, timeout_ms)?
        else {
            return Ok(Vec::new());
        };
        let mut packets = Vec::with_capacity(addresses.len());
        for addr in addresses.into_iter() {
            packets.push(WinDivertPacket {
                address: WinDivertAddress::<ForwardLayer>::from_raw(addr),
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
