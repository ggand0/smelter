//! AV1 reference frame manager.
//!
//! AV1 uses a simple 8-slot Virtual Buffer Index (VBI) for reference frames.
//! Each slot can hold one reference frame, identified by its order_hint.
//! The `refresh_frame_flags` bitmask from each frame header specifies which
//! VBI slots get updated with the decoded frame.

use super::obu::{FrameHeader, FrameType};

/// Unique identifier for a decoded frame (maps to DPB slot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReferenceId(pub u64);

/// Information about a reference frame in a VBI slot.
#[derive(Debug, Clone)]
pub struct RefFrameInfo {
    pub reference_id: ReferenceId,
    pub order_hint: u8,
    pub frame_type: FrameType,
}

/// AV1 reference frame context (8-slot VBI).
pub struct AV1ReferenceContext {
    /// Virtual Buffer Index: 8 slots mapping to reference frames.
    slots: [Option<RefFrameInfo>; 8],
    next_id: u64,
}

impl AV1ReferenceContext {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
            next_id: 0,
        }
    }

    /// Process a decoded frame: update VBI slots per refresh_frame_flags.
    /// Returns the ReferenceId assigned to this frame and any dropped reference IDs.
    pub fn put_frame(
        &mut self,
        fh: &FrameHeader,
    ) -> (ReferenceId, Vec<ReferenceId>) {
        let new_id = ReferenceId(self.next_id);
        self.next_id += 1;

        let mut dropped = Vec::new();

        // Update VBI slots flagged by refresh_frame_flags
        for i in 0..8 {
            if fh.refresh_frame_flags & (1 << i) != 0 {
                // Drop the old reference in this slot
                if let Some(old) = self.slots[i].take() {
                    // Only drop if no other slot references the same ID
                    let still_referenced = self.slots.iter().any(|s| {
                        s.as_ref().map(|r| r.reference_id == old.reference_id).unwrap_or(false)
                    });
                    if !still_referenced {
                        dropped.push(old.reference_id);
                    }
                }
                // Store new reference
                self.slots[i] = Some(RefFrameInfo {
                    reference_id: new_id,
                    order_hint: fh.order_hint,
                    frame_type: fh.frame_type,
                });
            }
        }

        (new_id, dropped)
    }

    /// Get reference info for a VBI slot.
    pub fn get_slot(&self, vbi_index: usize) -> Option<&RefFrameInfo> {
        self.slots.get(vbi_index).and_then(|s| s.as_ref())
    }

    /// Build the reference info for all 7 named references (LAST..ALTREF)
    /// from the frame header's ref_frame_idx.
    pub fn build_reference_list(
        &self,
        fh: &FrameHeader,
    ) -> Vec<(usize, ReferenceId, u8, FrameType)> {
        // ref_frame_idx[i] maps reference name (i+1 = LAST..ALTREF) to VBI slot
        let mut refs = Vec::new();
        if fh.is_intra_frame {
            return refs;
        }
        for i in 0..7 {
            let vbi_slot = fh.ref_frame_idx[i] as usize;
            if let Some(info) = self.get_slot(vbi_slot) {
                refs.push((vbi_slot, info.reference_id, info.order_hint, info.frame_type));
            }
        }
        refs
    }

    /// Get order hints for all 8 VBI slots (for StdVideoDecodeAV1PictureInfo.OrderHints).
    pub fn order_hints(&self) -> [u8; 8] {
        std::array::from_fn(|i| {
            self.slots[i].as_ref().map(|r| r.order_hint).unwrap_or(0)
        })
    }

    /// Get frame type for a VBI slot.
    pub fn frame_type(&self, vbi_index: usize) -> u8 {
        self.slots.get(vbi_index)
            .and_then(|s| s.as_ref())
            .map(|r| r.frame_type as u8)
            .unwrap_or(0)
    }

    /// Reset all slots (on key frame with show_frame).
    pub fn reset(&mut self) {
        self.slots = std::array::from_fn(|_| None);
    }
}
