use windivert_sys::{ChecksumFlags, WinDivertHelperCalcChecksums};
use windows::core::BOOL;

use crate::{address::WinDivertAddress, layer, prelude::WinDivertError};

use std::{borrow::Cow, ffi::c_void, fmt::Debug};

/// Raw captured packet
#[derive(Debug, Clone)]
pub struct WinDivertPacket<'a, L: layer::WinDivertLayerTrait> {
    /// Address data
    pub address: WinDivertAddress<L>,
    /// Raw captured data
    pub data: Cow<'a, [u8]>,
}

impl<'a> WinDivertPacket<'a, layer::NetworkLayer> {
    /// Create a new network packet from a raw buffer
    /// # Safety
    /// `address` is zeroed, user must fill it with correct data before sending.
    pub unsafe fn new(data: Vec<u8>) -> Self {
        Self {
            address: unsafe { WinDivertAddress::<layer::NetworkLayer>::new() },
            data: Cow::from(data),
        }
    }

    /// Recalculate the checksums of the packet.
    pub fn recalculate_checksums(&mut self, flags: ChecksumFlags) -> Result<(), WinDivertError> {
        recalculate_checksums(&mut self.data, self.address.as_mut(), flags)
    }

    /// Decrements the TTL (IPv4) or hop limit (IPv6) of the packet and updates its checksum.
    #[must_use = "Returns false when the TTL expired and the packet should not be forwarded"]
    pub fn dec_ttl(&mut self) -> bool {
        let data = self.data.to_mut();
        unsafe {
            BOOL(windivert_sys::WinDivertHelperDecrementTTL(
                data.as_mut_ptr() as *mut c_void,
                data.len() as u32,
            ))
        }
        .as_bool()
    }
}

impl<'a> WinDivertPacket<'a, layer::ForwardLayer> {
    /// Create a new network forward packet from a raw buffer
    /// # Safety
    /// `address` is zeroed, user must fill it with correct data before sending.
    pub unsafe fn new(data: Vec<u8>) -> Self {
        Self {
            address: unsafe { WinDivertAddress::<layer::ForwardLayer>::new() },
            data: Cow::from(data),
        }
    }

    /// Recalculate the checksums of the packet.
    pub fn recalculate_checksums(&mut self, flags: ChecksumFlags) -> Result<(), WinDivertError> {
        recalculate_checksums(&mut self.data, self.address.as_mut(), flags)
    }
}

/// Recalculates the checksums of an owned packet.
fn recalculate_checksums(
    data: &mut Cow<'_, [u8]>,
    address: &mut windivert_sys::address::WINDIVERT_ADDRESS,
    flags: ChecksumFlags,
) -> Result<(), WinDivertError> {
    let Cow::Owned(data) = data else {
        return Ok(());
    };
    unsafe {
        BOOL(WinDivertHelperCalcChecksums(
            data.as_mut_ptr() as *mut c_void,
            data.len() as u32,
            address,
            flags,
        ))
    }
    .ok()?;
    Ok(())
}

impl<'a, L: layer::WinDivertLayerTrait> WinDivertPacket<'a, L> {
    /// Create an owned packet from a borrowed packet
    pub fn into_owned(self) -> WinDivertPacket<'static, L> {
        WinDivertPacket {
            address: self.address,
            data: Cow::Owned(self.data.into_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::ECHO_REQUEST;

    const TTL_OFFSET: usize = 8;
    const CHECKSUM_OFFSET: std::ops::Range<usize> = 10..12;

    fn network_packet(data: &'static [u8]) -> WinDivertPacket<'static, layer::NetworkLayer> {
        WinDivertPacket {
            address: unsafe { WinDivertAddress::<layer::NetworkLayer>::new() },
            data: Cow::Borrowed(data),
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "calls WinDivertHelper*, unsupported by Miri")]
    fn dec_ttl_on_borrowed_packet_copies_and_leaves_original_untouched() {
        let mut packet = network_packet(ECHO_REQUEST);
        assert_eq!(ECHO_REQUEST[TTL_OFFSET], 64);
        assert!(packet.dec_ttl());
        assert!(matches!(packet.data, Cow::Owned(_)));
        assert_eq!(packet.data[TTL_OFFSET], 63);
        assert_eq!(ECHO_REQUEST[TTL_OFFSET], 64);
    }

    #[test]
    #[cfg_attr(miri, ignore = "calls WinDivertHelper*, unsupported by Miri")]
    fn dec_ttl_returns_false_when_ttl_would_expire() {
        let mut data = ECHO_REQUEST.to_vec();
        data[TTL_OFFSET] = 1;
        let mut packet = unsafe { WinDivertPacket::<layer::NetworkLayer>::new(data) };
        assert!(!packet.dec_ttl());
        assert_eq!(packet.data[TTL_OFFSET], 1);
    }

    #[test]
    fn recalculate_checksums_is_noop_for_borrowed_packet() {
        let mut packet = network_packet(ECHO_REQUEST);
        packet
            .recalculate_checksums(ChecksumFlags::default())
            .unwrap();
        assert!(matches!(packet.data, Cow::Borrowed(_)));
    }

    #[test]
    #[cfg_attr(miri, ignore = "calls WinDivertHelper*, unsupported by Miri")]
    fn recalculate_checksums_applies_to_owned_network_packet() {
        let mut packet =
            unsafe { WinDivertPacket::<layer::NetworkLayer>::new(ECHO_REQUEST.to_vec()) };
        assert_eq!(&packet.data[CHECKSUM_OFFSET], &[0, 0]);
        packet
            .recalculate_checksums(ChecksumFlags::default())
            .unwrap();
        assert_ne!(&packet.data[CHECKSUM_OFFSET], &[0, 0]);
    }

    #[test]
    #[cfg_attr(miri, ignore = "calls WinDivertHelper*, unsupported by Miri")]
    fn recalculate_checksums_applies_to_owned_forward_packet() {
        let mut packet =
            unsafe { WinDivertPacket::<layer::ForwardLayer>::new(ECHO_REQUEST.to_vec()) };
        packet
            .recalculate_checksums(ChecksumFlags::default())
            .unwrap();
        assert_ne!(&packet.data[CHECKSUM_OFFSET], &[0, 0]);
    }

    #[test]
    #[cfg_attr(miri, ignore = "calls WinDivertHelper*, unsupported by Miri")]
    fn dec_ttl_then_recalculate_checksums_applies_to_formerly_borrowed_packet() {
        let mut packet = network_packet(ECHO_REQUEST);
        assert!(packet.dec_ttl());
        packet
            .recalculate_checksums(ChecksumFlags::default())
            .unwrap();
        assert_ne!(&packet.data[CHECKSUM_OFFSET], &[0, 0]);
    }
}
