//! AV1 Vulkan Video decoder.
//!
//! Follows the same Vulkan command patterns as vk-video's H.264 decoder
//! (VulkanDecoder) but uses AV1-specific structures and profiles.

// TODO: This module needs access to vk-video's internal types:
// - DecodingDevice (with AV1 queue support)
// - VideoSession, VideoSessionParameters
// - DecodingImages (DPB allocation)
// - CommandBufferPool, Tracker
// - DecodeInputBuffer
//
// The H.264 VulkanDecoder uses these types which are currently
// H.264-specific. To implement AV1, we need to either:
// 1. Generalize these types to be codec-agnostic
// 2. Create AV1-specific versions
//
// The most impactful change is in the adapter/device layer:
// - adapter.rs: discover AV1 decode capability (VK_KHR_video_decode_av1)
// - device.rs: create device with AV1 extensions, track AV1 decode queues
// - DecodingDevice: add av1_decode_queues alongside h264_decode_queues
//
// For now, this file documents the required changes. The actual
// implementation requires modifying several vk-video internal files.

use ash::vk;

/// Steps to enable AV1 decode in vk-video:
///
/// 1. adapter.rs:
///    - Add VK_KHR_VIDEO_DECODE_AV1_NAME to extension check
///    - Query AV1 decode profile capabilities
///    - Find queue supporting DECODE_AV1 codec operation
///
/// 2. device.rs:
///    - Enable VK_KHR_video_decode_av1 device extension
///    - Create AV1 decode queues (same family as H.264 on most GPUs)
///    - Add av1_decode_queues to DecodingDevice
///
/// 3. wrappers/parameter_sets.rs:
///    - Add AV1 sequence header → StdVideoAV1SequenceHeader conversion
///    - Add AV1 profile info (AV1DecodeProfileInfo)
///
/// 4. vulkan_decoder/session_resources.rs:
///    - Support AV1 profile for VideoSession creation
///    - AV1 sequence header as session parameters
///
/// 5. vulkan_decoder.rs:
///    - Add AV1 instruction processing alongside H.264
///    - Build StdVideoDecodeAV1PictureInfo with sub-structures
///    - Build VkVideoDecodeAV1PictureInfoKHR with tile_offsets
///    - Build VkVideoDecodeAV1DpbSlotInfoKHR for reference slots
