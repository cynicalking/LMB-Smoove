//! Textures of the title's copied by programs that take them the way the title's own pass has just taken them.
//!
//! A copy by the card's copy engine has to say in which layout it takes the texture from. Some of what the water pass
//! hands over comes from another list, and while the water pass is written down that list may not exist yet, so nobody can
//! say (`fixed`). A program needs no such word: the pass right in front of it in this list read, or wrote, the same
//! texture as a shader does, so it can be read so once more. And it takes a depth buffer, which cannot be copied whole
//! into a plain texture.
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::HostList;

use super::super::energy::{ComputePass, GUIDES_READ, OutputState, ReadView, WriteView, cached_pass, groups, texture_desc};

const READ_ROOT: &str = "RootConstants(num32BitConstants=2, b0), DescriptorTable(SRV(t0, numDescriptors=1), UAV(u0, numDescriptors=1))";
const READ: &str = r#"
cbuffer Constants : register(b0) { uint2 size; };
Texture2D<float4> from : register(t0);
RWTexture2D<float4> to : register(u0);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) { if (all(id.xy < size)) to[id.xy] = from[id.xy]; }
"#;
const WRITTEN_ROOT: &str = "RootConstants(num32BitConstants=2, b0), DescriptorTable(UAV(u0, numDescriptors=2))";
const WRITTEN: &str = r#"
cbuffer Constants : register(b0) { uint2 size; };
RWTexture2D<float2> from : register(u0);
RWTexture2D<float2> to : register(u1);
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) { if (all(id.xy < size)) to[id.xy] = from[id.xy]; }
"#;
static READ_PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();
static WRITTEN_PASS: OnceLock<Result<ComputePass, &'static str>> = OnceLock::new();

pub(crate) fn prepare() -> Result<(), &'static str> {
    cached_pass(&READ_PASS, READ_ROOT, "", READ).and_then(|_| cached_pass(&WRITTEN_PASS, WRITTEN_ROOT, "", WRITTEN)).map(|_| ())
}

/// `from`, which the pass before read, into `to` of the typed `format`, left in its read state. The title's compute state
/// has to be set again after either of the two.
pub(crate) fn read(list: &HostList, from: &ID3D12Resource, to: &ID3D12Resource, extent: [u32; 2], format: DXGI_FORMAT) -> Result<(), &'static str> {
    let view = match texture_desc(from, extent)?.Format {
        DXGI_FORMAT_R32G8X24_TYPELESS => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        _ => format,
    };
    let write = [WriteView::texture(to, extent, format)?];
    crate::barriers::flush(list);
    cached_pass(&READ_PASS, READ_ROOT, "", READ)?
        .plan([ReadView::texture(from, view)], write, extent, groups(extent, 8), OutputState::Read)?
        .record(list);
    Ok(())
}

/// `from`, which the pass before wrote, two numbers a place, into `to`.
pub(crate) fn written(list: &HostList, from: &ID3D12Resource, to: &ID3D12Resource, extent: [u32; 2], format: DXGI_FORMAT) -> Result<(), &'static str> {
    let writes = [WriteView::texture(from, extent, format)?, WriteView::texture(to, extent, format)?];
    crate::barriers::flush(list);
    let pass = cached_pass(&WRITTEN_PASS, WRITTEN_ROOT, "", WRITTEN)?.plan([], writes, extent, groups(extent, 8), OutputState::Uav)?;
    let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    // SAFETY: an open list; `to` is ours and in its read state between passes.
    unsafe { list.list.ResourceBarrier(&[crate::host::transition(to, GUIDES_READ, uav)]) };
    pass.record(list);
    // SAFETY: as above.
    unsafe { list.list.ResourceBarrier(&[crate::host::transition(to, uav, GUIDES_READ)]) };
    Ok(())
}
