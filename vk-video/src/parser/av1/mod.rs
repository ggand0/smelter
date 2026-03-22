//! AV1 bitstream parser for Vulkan Video decode.
//!
//! Parses AV1 OBU (Open Bitstream Unit) data into decode instructions
//! that the Vulkan decoder can execute.

pub mod obu;
pub mod decoder_instructions;
pub mod reference_manager;

use obu::{FrameHeader, ObuType, ParsedObu, SequenceHeader};

/// A parsed AV1 temporal unit (one frame's worth of OBUs).
#[derive(Debug)]
pub struct TemporalUnit {
    pub sequence_header: Option<SequenceHeader>,
    pub frame_header: Option<FrameHeader>,
    pub frame_header_bytes: usize,
    /// The complete OBU data for this frame (for upload to GPU).
    pub data: Vec<u8>,
    /// Byte offset of the Frame OBU within `data`.
    pub frame_obu_offset: usize,
    /// Byte offset of the Frame OBU payload (past OBU header) within `data`.
    pub frame_obu_data_offset: usize,
    /// Size of the Frame OBU payload.
    pub frame_obu_data_size: usize,
    pub pts: Option<u64>,
}

/// Parse a packet of AV1 OBU data into a TemporalUnit.
pub fn parse_packet(
    data: &[u8],
    seq: &SequenceHeader,
    pts: Option<u64>,
) -> Result<TemporalUnit, obu::ParseError> {
    let obus = obu::parse_obu_headers(data)?;

    let mut tu = TemporalUnit {
        sequence_header: None,
        frame_header: None,
        frame_header_bytes: 0,
        data: data.to_vec(),
        frame_obu_offset: 0,
        frame_obu_data_offset: 0,
        frame_obu_data_size: 0,
        pts,
    };

    for obu_info in &obus {
        match obu_info.obu_type {
            ObuType::SequenceHeader => {
                let payload = &data[obu_info.data_offset..obu_info.data_offset + obu_info.data_size];
                tu.sequence_header = Some(obu::parse_sequence_header(payload)?);
            }
            ObuType::Frame | ObuType::FrameHeader => {
                let payload = &data[obu_info.data_offset..obu_info.data_offset + obu_info.data_size];
                let (fh, header_bytes) = obu::parse_frame_header(payload, seq)?;
                tu.frame_header = Some(fh);
                tu.frame_header_bytes = header_bytes;
                tu.frame_obu_offset = obu_info.offset;
                tu.frame_obu_data_offset = obu_info.data_offset;
                tu.frame_obu_data_size = obu_info.data_size;
            }
            _ => {}
        }
    }

    Ok(tu)
}
