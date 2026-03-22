//! Convert parsed AV1 temporal units into decode instructions.
//!
//! Follows the same pattern as vk-video's H.264 decoder_instructions.rs:
//! parsed frames → DecoderInstruction enum → VulkanDecoder processes them.

use super::obu::{FrameType, SequenceHeader};
use super::reference_manager::{AV1ReferenceContext, ReferenceId};
use super::TemporalUnit;

/// AV1 decode instruction (analogous to H.264's DecoderInstruction).
#[derive(Debug)]
pub enum AV1DecoderInstruction {
    /// New sequence header — may trigger session recreation.
    SequenceHeader(SequenceHeader),

    /// Decode a frame (key frame or inter frame).
    Decode {
        info: AV1DecodeInfo,
        reference_id: ReferenceId,
        is_key_frame: bool,
    },

    /// Drop reference frames no longer needed.
    Drop {
        reference_ids: Vec<ReferenceId>,
    },
}

/// Information needed to decode one AV1 frame.
#[derive(Debug)]
pub struct AV1DecodeInfo {
    /// Raw bitstream data to upload to GPU (Frame OBU with header).
    pub bitstream: Vec<u8>,
    /// Byte offset of the Frame OBU header within `bitstream`.
    pub frame_obu_offset: usize,
    /// Byte offset of the frame header payload within `bitstream`.
    pub frame_header_offset: usize,
    /// Byte offset of tile data within `bitstream`.
    pub tile_data_offset: usize,
    /// Size of tile data in bytes.
    pub tile_data_size: usize,

    // Frame header fields for Vulkan structures
    pub frame_type: FrameType,
    pub show_frame: bool,
    pub order_hint: u8,
    pub primary_ref_frame: u8,
    pub refresh_frame_flags: u8,
    pub current_frame_id: u32,
    pub error_resilient_mode: bool,
    pub disable_cdf_update: bool,
    pub allow_screen_content_tools: bool,
    pub force_integer_mv: bool,
    pub frame_size_override_flag: bool,
    pub allow_intrabc: bool,
    pub use_superres: bool,
    pub coded_denom: u8,
    pub is_intra_frame: bool,

    // Quantization
    pub base_q_idx: u8,
    pub delta_q_y_dc: i8,
    pub delta_q_u_dc: i8,
    pub delta_q_u_ac: i8,
    pub delta_q_v_dc: i8,
    pub delta_q_v_ac: i8,

    // Loop filter
    pub loop_filter_level: [u8; 4],
    pub loop_filter_sharpness: u8,
    pub loop_filter_delta_enabled: bool,

    // CDEF
    pub cdef_damping_minus_3: u8,
    pub cdef_bits: u8,

    // Loop restoration
    pub lr_type: [u8; 3],

    // Tile info
    pub tile_cols: u16,
    pub tile_rows: u16,

    // Reference frame mapping (VBI slot → ref name)
    pub ref_frame_idx: [u8; 7],
    /// referenceNameSlotIndices for VkVideoDecodeAV1PictureInfoKHR
    pub reference_name_slot_indices: [i32; 7],
    /// Order hints for all 8 VBI slots
    pub order_hints: [u8; 8],
    /// Frame types for all 8 VBI slots (for DpbSlotInfo)
    pub vbi_frame_types: [u8; 8],

    pub pts: Option<u64>,
}

/// Compile a temporal unit into decoder instructions using the reference context.
pub fn compile_temporal_unit(
    tu: &TemporalUnit,
    seq: &SequenceHeader,
    ref_ctx: &mut AV1ReferenceContext,
) -> Vec<AV1DecoderInstruction> {
    let mut instructions = Vec::new();

    // Emit sequence header instruction if present
    if let Some(new_seq) = &tu.sequence_header {
        instructions.push(AV1DecoderInstruction::SequenceHeader(new_seq.clone()));
    }

    // Emit decode instruction for the frame
    let fh = match &tu.frame_header {
        Some(fh) => fh,
        None => return instructions,
    };

    let is_key_frame = fh.frame_type == FrameType::KeyFrame;

    // Build reference name → DPB slot mapping
    let mut reference_name_slot_indices = [-1i32; 7];
    if !fh.is_intra_frame {
        for i in 0..7 {
            let vbi_slot = fh.ref_frame_idx[i] as usize;
            if ref_ctx.get_slot(vbi_slot).is_some() {
                reference_name_slot_indices[i] = vbi_slot as i32;
            }
        }
    }

    let order_hints = ref_ctx.order_hints();
    let vbi_frame_types: [u8; 8] = std::array::from_fn(|i| ref_ctx.frame_type(i));

    // The bitstream to upload: the Frame OBU (with OBU header)
    let bitstream = tu.data[tu.frame_obu_offset..tu.frame_obu_offset + (tu.frame_obu_data_offset - tu.frame_obu_offset) + tu.frame_obu_data_size].to_vec();
    let frame_header_offset = tu.frame_obu_data_offset - tu.frame_obu_offset;
    let tile_data_offset = frame_header_offset + tu.frame_header_bytes;
    let tile_data_size = tu.frame_obu_data_size - tu.frame_header_bytes;

    let info = AV1DecodeInfo {
        bitstream,
        frame_obu_offset: 0,
        frame_header_offset,
        tile_data_offset,
        tile_data_size,
        frame_type: fh.frame_type,
        show_frame: fh.show_frame,
        order_hint: fh.order_hint,
        primary_ref_frame: fh.primary_ref_frame,
        refresh_frame_flags: fh.refresh_frame_flags,
        current_frame_id: fh.current_frame_id,
        error_resilient_mode: fh.error_resilient_mode,
        disable_cdf_update: fh.disable_cdf_update,
        allow_screen_content_tools: fh.allow_screen_content_tools,
        force_integer_mv: fh.force_integer_mv,
        frame_size_override_flag: fh.frame_size_override_flag,
        allow_intrabc: fh.allow_intrabc,
        use_superres: fh.use_superres,
        coded_denom: fh.coded_denom,
        is_intra_frame: fh.is_intra_frame,
        base_q_idx: fh.base_q_idx,
        delta_q_y_dc: fh.delta_q_y_dc,
        delta_q_u_dc: fh.delta_q_u_dc,
        delta_q_u_ac: fh.delta_q_u_ac,
        delta_q_v_dc: fh.delta_q_v_dc,
        delta_q_v_ac: fh.delta_q_v_ac,
        loop_filter_level: fh.loop_filter_level,
        loop_filter_sharpness: fh.loop_filter_sharpness,
        loop_filter_delta_enabled: fh.loop_filter_delta_enabled,
        cdef_damping_minus_3: fh.cdef_damping_minus_3,
        cdef_bits: fh.cdef_bits,
        lr_type: fh.lr_type,
        tile_cols: fh.tile_cols,
        tile_rows: fh.tile_rows,
        ref_frame_idx: fh.ref_frame_idx,
        reference_name_slot_indices,
        order_hints,
        vbi_frame_types,
        pts: tu.pts,
    };

    // Update reference context and get assigned ID + dropped refs
    let (reference_id, dropped) = ref_ctx.put_frame(fh);

    instructions.push(AV1DecoderInstruction::Decode {
        info,
        reference_id,
        is_key_frame,
    });

    if !dropped.is_empty() {
        instructions.push(AV1DecoderInstruction::Drop {
            reference_ids: dropped,
        });
    }

    instructions
}
