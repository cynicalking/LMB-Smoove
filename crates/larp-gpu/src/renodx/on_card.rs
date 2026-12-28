//! The mod's programs beside the title's own translated ones, run on the card with the same inputs: with
//! the mod's neutral settings ("Vanilla") the pictures must be the same.
//!
//! Wants the title's programs as `<hash>.dxbc` in `LARP_RENODX_PROGRAMS`, a DXC in `DXC_RENODX`, and
//! `LARP_HDR=1`:
//! `cargo test -p larp-gpu --lib renodx::on_card -- --ignored --nocapture --test-threads=1`

use std::mem::ManuallyDrop;
use std::path::PathBuf;

use larp_shader::emit::host::Host;
use larp_shader::emit::{self, HostShader, SLOT_SHIFTS, SLOT_TABLES, USER_ZERO};
use larp_shader::{HwStage, RootType};
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::{DWORDS, Field, PHOTOPIC_DRT, PSYCHOV, VANILLA, neutral};

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32G32B32A32_FLOAT;
/// The first slots of the frame's table (root parameter 0) and of the pass's (1), and the bytes by which
/// a parameter buffer's view begins before it: the layer packs them into the table's word for its own
/// programs, and gives them in `t253` to the others (`draw.rs` `pack_table_word`).
const FRAME: u32 = 4096;
const PASS: u32 = 8192;
const SHIFT: usize = 8;
const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;

type Rgba = [f32; 4];

#[derive(Clone)]
enum Data {
    /// Words from the start of the view, or from [`SHIFT`] on.
    Buffer(Vec<u32>),
    Params(Vec<u32>),
    /// Dimensions (1, 2, 3, or 4 for an array of 2D), the size, and the texels.
    Texture(u32, [u32; 3], Vec<Rgba>),
    /// The table written, and the thread groups for it.
    Output([u32; 3], [u32; 3]),
}

struct Bench {
    host: Host,
    queue: ID3D12CommandQueue,
    vs: Vec<u8>,
}

fn dxc(source: &str, target: &str, name: &str) -> Vec<u8> {
    let compiler = std::env::var("DXC_RENODX").expect("DXC_RENODX names a dxc.exe");
    let dir = std::env::temp_dir().join(format!("renodx-on-card-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (from, to) = (dir.join(format!("{name}.hlsl")), dir.join(format!("{name}.dxil")));
    std::fs::write(&from, source).unwrap();
    let out = std::process::Command::new(compiler)
        .args(["-nologo", "-T", target, "-E", "main", "-Fo"]).arg(&to).arg(&from).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let code = std::fs::read(&to).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    code
}

/// The program as the layer translates it, and with the mod's in its place.
fn pair(name: &str) -> (HostShader, HostShader) {
    let p = super::all().iter().find(|p| p.name.starts_with(&format!("{name}."))||p.name == name)
        .unwrap_or_else(|| panic!("no program {name}"));
    let dir = PathBuf::from(std::env::var("LARP_RENODX_PROGRAMS").expect("LARP_RENODX_PROGRAMS names a folder"));
    let bytes = std::fs::read(dir.join(format!("{}.dxbc", p.hash))).unwrap();
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || {
        emit::set_host_max_wave(32);
        emit::set_host_native_16bit(true);
        emit::set_host_nvidia(true);
        emit::set_host_nvidia_windows(true);
        emit::set_view_heap_limit(999_999);
        emit::set_view_title_limit(1_000_000 - (2 + (1 << 17) + (1 << 18)));
        // Without the flat tables and the fixed views, both read the slot table.
        let native = emit::with_flat_table_uldc(false, || {
            emit::with_promo_cbv_uldc(false, || emit::with_static_view_promo(false, || emit::translate(&bytes)))
        }).unwrap();
        let mut ours = native.clone();
        assert!(super::wanted(), "LARP_HDR=1 is needed");
        crate::shader_replace::open().unwrap();
        assert!(crate::shader_replace::apply(p.hash, p.stage, &mut ours).is_some(), "{} is refused", p.name);
        assert_ne!(native.dxil, ours.dxil);
        (native, ours)
    }).unwrap().join().unwrap()
}

impl Bench {
    fn new() -> Self {
        let host = Host::new().unwrap();
        // SAFETY: a plain queue of the live device.
        let queue = unsafe {
            host.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                ..Default::default()
            })
        }.unwrap();
        Self { host, queue, vs: Vec::new() }
    }

    fn resource(&self, heap: D3D12_HEAP_TYPE, desc: D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let heap = D3D12_HEAP_PROPERTIES { Type: heap, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default() };
        let mut made = None;
        // SAFETY: the descriptions are live and the output pointer valid.
        unsafe { self.host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
        made.unwrap()
    }

    fn buffer(&self, bytes: usize, heap: D3D12_HEAP_TYPE) -> ID3D12Resource {
        let state = if heap == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
        self.resource(heap, D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes as u64, Height: 1, DepthOrArraySize: 1, MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        }, state)
    }

    fn upload(&self, words: &[u32]) -> ID3D12Resource {
        let made = self.buffer((4 * words.len()).next_multiple_of(256), D3D12_HEAP_TYPE_UPLOAD);
        // SAFETY: an upload buffer of at least these words, not yet used by the card.
        unsafe {
            let mut at = std::ptr::null_mut();
            made.Map(0, None, Some(&mut at)).unwrap();
            std::ptr::copy_nonoverlapping(words.as_ptr(), at.cast::<u32>(), words.len());
            made.Unmap(0, None);
        }
        made
    }

    /// Runs `shader` with `table` (slot, what it holds) and gives the output's texels.
    fn run(&self, shader: &HostShader, tables: [u32; 2], table: &[(u32, Data)], constants: &[u32; DWORDS]) -> Vec<Rgba> {
        let d = &self.host.device;
        let compute = shader.stage == HwStage::Cs;
        let mut keep: Vec<ID3D12Resource> = Vec::new();
        let mut slots = vec![0u32; 1 << 13];
        let mut shifts = vec![0u32; 1024];
        let packed = !shader.root_srvs.contains(&SLOT_SHIFTS);
        // SAFETY: every resource, view and pipeline stays live until the fence is reached.
        unsafe {
            let heap: ID3D12DescriptorHeap = d.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 1_000_000,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, ..Default::default()
            }).unwrap();
            let step = d.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
            let place = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
            let allocator: ID3D12CommandAllocator = d.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = d.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            let texture = |dims: u32, size: [u32; 3], flags| D3D12_RESOURCE_DESC {
                Dimension: match dims { 1 => D3D12_RESOURCE_DIMENSION_TEXTURE1D, 3 => D3D12_RESOURCE_DIMENSION_TEXTURE3D, _ => D3D12_RESOURCE_DIMENSION_TEXTURE2D },
                Width: u64::from(size[0]), Height: size[1], DepthOrArraySize: size[2] as u16, MipLevels: 1,
                Format: FORMAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Flags: flags, ..Default::default()
            };
            let side = |resource: &ID3D12Resource, at: Result<D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u32>| D3D12_TEXTURE_COPY_LOCATION {
                pResource: ManuallyDrop::new(Some(resource.clone())),
                Type: if at.is_ok() { D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT } else { D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX },
                Anonymous: match at {
                    Ok(f) => D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: f },
                    Err(i) => D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: i },
                },
            };
            let mut output = None;
            for (i, (slot, data)) in table.iter().enumerate() {
                let index = i + 1;
                let shift = if matches!(data, Data::Params(_)) { SHIFT } else { 0 };
                slots[(slot >> 5) as usize] = index as u32 | if packed { (shift as u32 >> 2) << 29 } else { 0 };
                shifts[index] = shift as u32;
                match data {
                    Data::Buffer(words) | Data::Params(words) => {
                        let mut all = vec![0u32; shift / 4];
                        all.extend(words);
                        all.resize(all.len().next_multiple_of(64) + 256, 0);
                        let made = self.upload(&all);
                        d.CreateShaderResourceView(&made, Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                            Format: DXGI_FORMAT_R32_TYPELESS, ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D12_BUFFER_SRV {
                                NumElements: all.len() as u32, Flags: D3D12_BUFFER_SRV_FLAG_RAW, ..Default::default() } },
                        }), place(index));
                        keep.push(made);
                    }
                    Data::Texture(dims, size, texels) => {
                        assert_eq!(texels.len(), size.iter().product::<u32>() as usize);
                        let desc = texture(*dims, *size, D3D12_RESOURCE_FLAG_NONE);
                        let made = self.resource(D3D12_HEAP_TYPE_DEFAULT, desc, D3D12_RESOURCE_STATE_COPY_DEST);
                        let (parts, rows, depth) = if *dims == 4 { (size[2], size[1], 1) } else { (1, size[1], size[2]) };
                        let pitch = (16 * size[0]).next_multiple_of(256);
                        let part = (pitch * rows * depth).next_multiple_of(512);
                        let mut words = vec![0u32; (part * parts / 4) as usize];
                        for (n, t) in texels.iter().enumerate() {
                            let (x, y, z) = (n as u32 % size[0], n as u32 / size[0] % size[1], n as u32 / size[0] / size[1]);
                            let at = if *dims == 4 { z * part + y * pitch } else { (z * rows + y) * pitch } + 16 * x;
                            words[(at / 4) as usize..][..4].copy_from_slice(&t.map(f32::to_bits));
                        }
                        let from = self.upload(&words);
                        for p in 0..parts {
                            let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                Offset: u64::from(p * part),
                                Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: FORMAT, Width: size[0], Height: rows, Depth: depth, RowPitch: pitch },
                            };
                            list.CopyTextureRegion(&side(&made, Err(p)), 0, 0, 0, &side(&from, Ok(footprint)), None);
                        }
                        barrier(&list, &made, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE);
                        let mut view = D3D12_SHADER_RESOURCE_VIEW_DESC { Format: FORMAT, Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, ..Default::default() };
                        match dims {
                            1 => { view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE1D; view.Anonymous.Texture1D = D3D12_TEX1D_SRV { MipLevels: 1, ..Default::default() }; }
                            2 => { view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D; view.Anonymous.Texture2D = D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() }; }
                            3 => { view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE3D; view.Anonymous.Texture3D = D3D12_TEX3D_SRV { MipLevels: 1, ..Default::default() }; }
                            _ => { view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2DARRAY; view.Anonymous.Texture2DArray = D3D12_TEX2D_ARRAY_SRV { MipLevels: 1, ArraySize: size[2], ..Default::default() }; }
                        }
                        d.CreateShaderResourceView(&made, Some(&view), place(index));
                        keep.extend([made, from]);
                    }
                    Data::Output(size, groups) => {
                        let made = self.resource(D3D12_HEAP_TYPE_DEFAULT, texture(3, *size, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS), D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                        let mut view = D3D12_UNORDERED_ACCESS_VIEW_DESC { Format: FORMAT, ViewDimension: D3D12_UAV_DIMENSION_TEXTURE3D, ..Default::default() };
                        view.Anonymous.Texture3D = D3D12_TEX3D_UAV { WSize: size[2], ..Default::default() };
                        d.CreateUnorderedAccessView(&made, None, Some(&view), place(index));
                        output = Some((made, *size, *groups));
                    }
                }
            }
            let mut words = vec![0u32; shader.user_data_dwords() as usize];
            for u in &shader.user_data {
                words[u.index as usize] = match u.root {
                    RootType::Table => tables[usize::from(u.slot)],
                    RootType::Other(USER_ZERO) => 0,
                    _ => panic!("user data {u:?}"),
                };
            }
            assert!(shader.root_cbvs.is_empty() && shader.root_uavs.is_empty() && shader.promo_cbvs.is_empty() && shader.flat_tables.is_empty() && shader.static_views.is_empty(), "{:?} {:?} {:?} {:?}", shader.root_cbvs, shader.root_uavs, shader.promo_cbvs, shader.flat_tables);
            let (slot_table, shift_table, own) = (self.upload(&slots), self.upload(&shifts), self.upload(constants));
            let visible = if compute { D3D12_SHADER_VISIBILITY_ALL } else { D3D12_SHADER_VISIBILITY_PIXEL };
            let root = self.host.root_signature_for(&[(shader, visible)]).unwrap();
            let mut srvs = shader.root_srvs.clone();
            srvs.sort_unstable();
            srvs.dedup();
            let views: Vec<_> = srvs.iter().map(|&r| match r {
                SLOT_TABLES => slot_table.GetGPUVirtualAddress(),
                SLOT_SHIFTS => shift_table.GetGPUVirtualAddress(),
                _ => panic!("root view t{r}"),
            }).collect();
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            // The program's own constants follow the root views, where it has them.
            let bound = emit::host::own_cbvs(&shader.dxil);
            // (the layer's own has its vignette switch there, here left at the title's)
            let switch = self.upload(&crate::vignette::constants());
            let own = match bound[..] {
                [] => None,
                [super::REGISTER] => Some(own.GetGPUVirtualAddress()),
                [crate::vignette::REGISTER] => Some(switch.GetGPUVirtualAddress()),
                _ => panic!("{bound:?}"),
            };
            // (kept until the card is done)
            let (_pso, _target, from, size) = if compute {
                let pso = self.host.compute_pipeline_with(&root, &shader.dxil).unwrap();
                list.SetPipelineState(&pso);
                list.SetComputeRootSignature(&root);
                list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
                for (i, at) in views.iter().enumerate() { list.SetComputeRootShaderResourceView(1 + i as u32, *at); }
                if let Some(at) = own { list.SetComputeRootConstantBufferView(1 + views.len() as u32, at); }
                let (made, size, groups) = output.expect("an output");
                list.Dispatch(groups[0], groups[1], groups[2]);
                barrier(&list, &made, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE);
                (pso, None, made, size)
            } else {
                let pso = self.host.pipeline_with(&root, &self.vs, &shader.dxil).unwrap();
                let target = self.resource(D3D12_HEAP_TYPE_DEFAULT, texture(2, [WIDTH, HEIGHT, 1], D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET), D3D12_RESOURCE_STATE_RENDER_TARGET);
                let rtvs: ID3D12DescriptorHeap = d.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() }).unwrap();
                let rtv = rtvs.GetCPUDescriptorHandleForHeapStart();
                d.CreateRenderTargetView(&target, None, rtv);
                list.SetPipelineState(&pso);
                list.SetGraphicsRootSignature(&root);
                list.SetGraphicsRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
                for (i, at) in views.iter().enumerate() { list.SetGraphicsRootShaderResourceView(1 + i as u32, *at); }
                if let Some(at) = own { list.SetGraphicsRootConstantBufferView(1 + views.len() as u32, at); }
                list.OMSetRenderTargets(1, Some(&rtv), false, None);
                list.RSSetViewports(&[D3D12_VIEWPORT { Width: WIDTH as f32, Height: HEIGHT as f32, MaxDepth: 1.0, ..Default::default() }]);
                list.RSSetScissorRects(&[windows::Win32::Foundation::RECT { right: WIDTH as i32, bottom: HEIGHT as i32, ..Default::default() }]);
                list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                list.DrawInstanced(3, 1, 0, 0);
                barrier(&list, &target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE);
                (pso, Some(rtvs), target, [WIDTH, HEIGHT, 1])
            };
            let pitch = (16 * size[0]).next_multiple_of(256);
            let bytes = (pitch * size[1] * size[2]) as usize;
            let back = self.buffer(bytes, D3D12_HEAP_TYPE_READBACK);
            let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: 0, Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: FORMAT, Width: size[0], Height: size[1], Depth: size[2], RowPitch: pitch } };
            list.CopyTextureRegion(&side(&back, Ok(footprint)), 0, 0, 0, &side(&from, Err(0)), None);
            list.Close().unwrap();
            let fence: ID3D12Fence = d.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            self.queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            self.queue.Signal(&fence, 1).unwrap();
            // (a null event waits here)
            fence.SetEventOnCompletion(1, Default::default()).unwrap();
            d.GetDeviceRemovedReason().unwrap();
            let mut at = std::ptr::null_mut();
            back.Map(0, None, Some(&mut at)).unwrap();
            let all = std::slice::from_raw_parts(at.cast::<f32>(), bytes / 4);
            let mut texels = Vec::with_capacity(size.iter().product::<u32>() as usize);
            for row in 0..(size[1] * size[2]) as usize {
                let row = &all[row * pitch as usize / 4..][..4 * size[0] as usize];
                texels.extend(row.chunks_exact(4).map(|t| [t[0], t[1], t[2], t[3]]));
            }
            back.Unmap(0, None);
            texels
        }
    }
}

unsafe fn barrier(list: &ID3D12GraphicsCommandList, resource: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
            // SAFETY: borrowed for the call; the caller keeps the resource.
            pResource: unsafe { std::mem::transmute_copy(resource) },
            Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, StateBefore: before, StateAfter: after,
        }) },
        ..Default::default()
    };
    // SAFETY: the caller's, for a live resource in the given state.
    unsafe { list.ResourceBarrier(&[barrier]) };
}

/// Prints and checks how far two pictures are apart; `floor` is a difference nobody sees.
fn same(name: &str, a: &[Rgba], b: &[Rgba], floor: f32) {
    assert_eq!(a.len(), b.len());
    let (mut worst, mut at, mut apart, mut sum) = (0.0f32, 0, 0usize, 0.0f64);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    let broken = |t: &[Rgba]| t.iter().enumerate().filter(|(_, t)| !t.iter().all(|v| v.is_finite())).map(|(i, _)| i).collect::<Vec<_>>();
    let (left, right) = (broken(a), broken(b));
    if !left.is_empty() || !right.is_empty() {
        println!("{name}: not a number: the title's {} (from {:?}), the mod's {} (from {:?}) of {}", left.len(), &left[..left.len().min(6)], right.len(), &right[..right.len().min(6)], a.len());
    }
    assert!(right.is_empty(), "{name}: the mod's has pixels that are not numbers");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        for k in 0..4 {
            if !x[k].is_finite() { continue; }
            let e = (x[k] - y[k]).abs() / (x[k].abs().max(y[k].abs()) + floor);
            if k < 3 { low = low.min(x[k]); high = high.max(x[k]); sum += f64::from(x[k]); }
            if e > 0.002 { apart += 1; }
            if e > worst { worst = e; at = i; }
        }
    }
    println!("{name:<52} values {low:.4} to {high:.4}, mean {:.4}; largest difference {:.5} %, {apart} of {} past 0.2 %{}",
        sum / (3 * a.len()) as f64, 100.0 * worst, 4 * a.len(),
        if worst > 0.002 { format!(" (at {at}: {:?} {:?})", a[at], b[at]) } else { String::new() });
    assert!(high - low > 1e-3, "{name} drew nothing");
    assert!((apart as f64) < 0.0005 * (4 * a.len()) as f64, "{name} differs");
}

fn put(words: &mut Vec<u32>, at: usize, values: &[f32]) {
    if words.len() < at / 4 + values.len() { words.resize(at / 4 + values.len(), 0); }
    for (i, v) in values.iter().enumerate() { words[at / 4 + i] = v.to_bits(); }
}

/// The title's tone mapping parameters in HDR: the ACES 1.1 single-stage curve from `black` to `peak`.
fn tone_map_params(black: f32, peak: f32) -> Vec<u32> {
    let mut p = vec![0; 96];
    let l = f32::log10;
    let mix = |x: f32, a: [f32; 2], b: [f32; 2]| a[1] + ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) * (b[1] - a[1]);
    let min_x = 0.18 * f32::exp2(mix(l(black), [l(0.0001), -15.0], [l(0.02), -6.5]));
    let max_x = 0.18 * f32::exp2(mix(l(peak), [l(48.0), 6.5], [l(10_000.0), 15.0]));
    let (mid_x, mid_y, slope) = (0.18f32, 4.8f32, 1.55f32);
    let step = (l(mid_x) - l(min_x)) / 3.0;
    let line = |k: f32| slope * (l(mid_x) + k) + l(mid_y) - slope * l(mid_x);
    let bend = mix((min_x / 0.18).log2(), [-15.0, 0.18], [-6.5, 0.35]);
    let low = [l(black), l(black), l(black) + bend * (l(mid_y) - l(black)), line(-0.5 * step), line(0.5 * step), line(0.5 * step)];
    let step = (l(max_x) - l(mid_x)) / 3.0;
    let bend = mix((max_x / 0.18).log2(), [6.5, 0.89], [18.0, 0.90]);
    let high = [line(-0.5 * step), line(0.5 * step), l(mid_y) + bend * (l(peak) - l(mid_y)), l(peak), l(peak), l(peak)];
    // Scene 0.18 comes out at 35 nits: the curve's input points move.
    let shift = f32::exp2(-2.0);
    put(&mut p, 112, &[min_x * shift, black, 0.0, mid_x * shift, mid_y, slope, max_x * shift, peak, 0.0]);
    put(&mut p, 148, &low);
    put(&mut p, 172, &high);
    display(&mut p, 196, black, peak);
    put(&mut p, 276, &[1.0]);
    p[280 / 4] = 1;
    put(&mut p, 284, &[0.0, 0.9811]);
    p[300 / 4] = 4; // linear
    p[304 / 4] = 1;
    put(&mut p, 308, &[0.93]);
    put(&mut p, 320, &[1.0, 1.0]);
    put(&mut p, 332, &[0.2, 0.1, 0.5, -5.0, -2.0, 1.0, 4.0, 35.0, 0.2]);
    p
}

/// The display's block: XYZ to BT.2020 and back, and its range.
fn display(p: &mut Vec<u32>, at: usize, black: f32, peak: f32) {
    put(p, at, &[1.7166512, -0.35567078, -0.25336629, -0.66668433, 1.6164813, 0.015768547, 0.017639857, -0.042770613, 0.94210315]);
    put(p, at + 36, &[0.6369580, 0.1446169, 0.1688810, 0.2627002, 0.6779981, 0.0593017, 0.0, 0.0280727, 1.0609851]);
    put(p, at + 72, &[black, peak]);
}

/// The description of the tone mapping table: its size, and ACES's gamut compression.
fn table_of(size: f32) -> Vec<u32> {
    let mut p = Vec::new();
    put(&mut p, 0, &[1.0 / (size - 1.0), 0.0, 1.0, 0.0, 1.147, 1.264, 1.312, 0.815, 0.803, 0.880, 1.2]);
    p.resize(64, 0);
    p
}

fn bake(bench: &Bench, shader: &HostShader, constants: &[u32; DWORDS]) -> Vec<Rgba> {
    bench.run(shader, [FRAME, PASS], &[
        (PASS, Data::Params(tone_map_params(0.04, 1000.0))),
        (PASS + 32, Data::Output([64; 3], [4, 4, 64])),
        (PASS + 64, Data::Buffer(table_of(64.0))),
    ], constants)
}

fn full_screen(outputs: &str, values: &str) -> Vec<u8> {
    let source = format!("struct O {{ precise noperspective float4 p : SV_Position; {outputs} }};
O main(uint i : SV_VertexID) {{ O o; float2 uv = float2((i << 1) & 2, i & 2); o.p = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1); {values} return o; }}");
    dxc(&source, "vs_6_6", "full-screen")
}

/// An even noise from 0 to 1.
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x.wrapping_mul(0xC2B2_AE35) >> 8) as f32 / 16_777_216.0
}

fn texture(dims: u32, size: [u32; 3], texel: impl Fn([f32; 3], u32) -> Rgba) -> Data {
    let mut texels = Vec::new();
    for z in 0..size[2] { for y in 0..size[1] { for x in 0..size[0] {
        let at = |v: u32, n: u32| (v as f32 + 0.5) / n as f32;
        texels.push(texel([at(x, size[0]), at(y, size[1]), at(z, size[2])], texels.len() as u32));
    } } }
    Data::Texture(dims, size, texels)
}

/// A frame in nits, linear AP1: hues across, black to past the peak downwards.
fn frame(peak: f32) -> Data {
    texture(2, [WIDTH, HEIGHT, 1], |[u, v, _], _| {
        let nits = peak * f32::exp2(-16.0 * (1.0 - v) + 1.0);
        let hue = |k: f32| 0.55 + 0.45 * (6.283 * (u + k)).cos();
        [nits * hue(0.0), nits * hue(0.33), nits * hue(0.67), u]
    })
}

fn blue_noise() -> Data {
    texture(4, [64, 64, 32], |_, n| [noise(n), noise(n + 7), 0.0, 1.0])
}

fn hdr_buffer(black: f32, peak: f32, white: f32, ratio: f32) -> Vec<u32> {
    let mut p = vec![0; 64];
    put(&mut p, 80, &[white, peak]);
    put(&mut p, 92, &[0.9, 0.5]);
    put(&mut p, 104, &[white, 0.6]);
    put(&mut p, 120, &[black]);
    put(&mut p, 140, &[1.0]);
    put(&mut p, 148, &[ratio]);
    p
}

fn dither(on: u32) -> Vec<u32> {
    let mut p = vec![0; 64];
    p[8..12].copy_from_slice(&[on, 1, 1, (0.5f32 / 1023.0).to_bits()]);
    put(&mut p, 48, &[1.0]);
    p[92 / 4] = 5;
    p
}

fn output_inputs(frame: Data) -> Vec<(u32, Data)> {
    let mut show = vec![0; 64];
    display(&mut show, 0, 0.04, 1000.0);
    put(&mut show, 80, &[2.4, 0.055]);
    show[88 / 4] = 3; // PQ
    show[92 / 4] = 1;
    vec![
        (FRAME, Data::Params(show)),
        (FRAME + 32, blue_noise()),
        (FRAME + 64, frame),
        (FRAME + 96, Data::Buffer(hdr_buffer(0.04, 1000.0, 420.0, 1.15))),
        (FRAME + 128, Data::Buffer(dither(1))),
    ]
}

/// The composite's inputs, every effect on, with the given tone mapping table.
fn composite_inputs(tone_map: Vec<Rgba>) -> Vec<(u32, Data)> {
    let mut p = vec![0; 512];
    put(&mut p, 0, &[0.0, 0.0, 0.1, 0.0002]);
    put(&mut p, 64, &[0.6, 0.004]);
    put(&mut p, 80, &[0.25, 0.4]);
    put(&mut p, 96, &[0.13, 0.41, 0.08, 3.0]);
    put(&mut p, 112, &[1.7, 0.0, 0.01, 640.0]);
    put(&mut p, 128, &[0.05, 1.0]);
    p[136 / 4] = 1;
    p[140 / 4] = 1;
    p[144 / 4] = 1;
    put(&mut p, 148, &[1000.0]);
    p[152 / 4] = 1;
    put(&mut p, 384, &[0.5 / 1023.0; 3]);
    // The vignettes: center and axes, the color and strength, the rotation, and the edge.
    let ellipse = |p: &mut Vec<u32>, at: usize| {
        put(p, at, &[0.5, 0.5, 1.3, 1.5]);
        put(p, at + 32, &[0.995, 0.0998, -0.0998, 0.995]);
    };
    ellipse(&mut p, 528);
    put(&mut p, 544, &[0.02, 0.01, 0.03, 0.7]);
    put(&mut p, 576, &[0.05, 0.0, 35.0, 1.1]);
    put(&mut p, 592, &[0.5, 0.5, 1.2, 1.4]);
    put(&mut p, 608, &[0.7, 0.8, 1.1, 0.6]);
    put(&mut p, 624, &[1.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0, 1.0]);
    // The gradients' points, from 592 + 64.
    put(&mut p, 656, &[
        1.1, 1.0, 0.9, 0.05, 1.0, 1.0, 1.0, 0.5, 0.9, 0.95, 1.05, 0.05, 1.3, 1.2, 0.1, 0.1, 0.1, 1.05, 1.0, 0.95,
        0.02, 1.0, 1.0, 1.0, 0.5, 0.95, 1.0, 1.05, 0.03, 1.1, 1.2, 0.1, 0.1, 0.1, 0.2, 0.3, 0.05,
    ]);
    p[960 / 4] = 1;
    put(&mut p, 964, &[0.8, 0.75, 1.1, 0.3]);
    put(&mut p, 1104, &[0.4, 0.6, 1.0, 0.7, 0.8, 0.05]);
    put(&mut p, 1152, &[0.02, 0.03, 0.9, 0.15, 0.8, 1.2, 1.1, 0.9]);
    p[1280 / 4] = 1;
    put(&mut p, 1284, &[0.24, 0.01]);
    p[1300 / 4] = 1;
    put(&mut p, 1308, &[1.08, 0.18]);
    p[1316 / 4] = 1;
    put(&mut p, 1320, &[64.0]);
    put(&mut p, 1328, &[0.0, 4.0, 0.001, 3.9, 1.0, 0.9]);
    let mut blends = vec![0; 64];
    blends[0] = 1;
    put(&mut blends, 4, &[0.8]);
    for i in 0..8 { put(&mut blends, 16 + 20 * i, &[1.0 + i as f32, 0.02, 60.0, 0.01, 0.1]); }
    let grade = |lift: f32| texture(3, [33; 3], move |[r, g, b], _| {
        let f = |v: f32| (v * 33.0 - 0.5) / 32.0;
        [f(r).powf(lift), f(g), f(b).powf(1.0 / lift) * 0.98 + 0.01, 1.0]
    });
    let small = |k: u32| texture(2, [64, 36, 1], move |_, n| [noise(n + k), noise(n + k + 9), noise(n + k + 31), noise(n + k + 77)]);
    let scene = texture(2, [WIDTH, HEIGHT, 1], |[u, v, _], n| {
        let light = f32::exp2(14.0 * v - 8.0) * (0.8 + 0.4 * noise(n));
        let hue = |k: f32| 0.55 + 0.45 * (6.283 * (u + k)).cos();
        [light * hue(0.0), light * hue(0.33), light * hue(0.67), 1.0]
    });
    let mut flags = vec![0; 64];
    put(&mut flags, 44, &[12.92, 1.0 / 2.4, 1.055, 0.055]);
    flags[3] = 1;
    let mut jitter = vec![0; 64];
    put(&mut jitter, 64, &[1.0, 1.7]);
    let mut frame_params = vec![0; 512];
    frame_params[1520 / 4] = 11;
    let mut table = vec![
        (FRAME + 128, Data::Params(vec![0.9f32.to_bits(), 0, 0, 0])),
        (FRAME + 192, Data::Params(frame_params)),
        (FRAME + 672, blue_noise()),
        (PASS + 96, Data::Params(blends)),
        (PASS + 128, texture(2, [8, 1, 1], |_, n| if n == 4 { [0.0, 0.002, 40.0, 0.0] } else { [0.4, 0.5, 0.6, 1.0] })),
        (PASS + 160, texture(1, [256, 1, 1], |[u, ..], _| [0.0, 0.0, 0.0, u * u])),
        (PASS + 192, grade(1.1)),
        (PASS + 224, small(400)),
        (PASS + 320, small(100)),
        (PASS + 352, small(200)),
        (PASS + 416, small(300)),
        (PASS + 576, grade(1.03)),
        (PASS + 608, small(500)),
        (PASS + 704, texture(1, [256, 1, 1], |[u, ..], _| { let x = (u - 0.01) / 0.24; [x * (1.0 - 0.006 * x), 0.0, 0.0, 1.0] })),
        (PASS + 768, grade(0.95)),
        (PASS + 928, texture(2, [40, 23, 1], |[_, v, _], _| [14.0 * v - 8.5, 0.0, 0.0, 1.0])),
        (PASS + 992, Data::Texture(3, [64; 3], tone_map)),
        (PASS + 1024, texture(2, [WIDTH, HEIGHT, 1], |[u, ..], _| [1.0 - 0.02 * u, 0.0, 0.0, 1.0])),
        (PASS + 1056, small(600)),
        (PASS + 1120, small(700)),
        (PASS + 1152, small(800)),
        (PASS + 1184, texture(3, [16, 9, 32], |[u, v, w], _| { let n = if u + v > 1.6 { 0.0 } else { 40.0 * w }; [n * (12.0 * v - 7.0), n, 0.0, 1.0] })),
        (PASS + 1216, scene),
        (PASS + 1248, small(900)),
        (PASS + 1280, Data::Buffer(flags)),
        (PASS + 1312, Data::Buffer(jitter)),
        (PASS + 1344, Data::Buffer(p)),
    ];
    for (i, slot) in [640, 512, 1088, 384, 864, 480].into_iter().enumerate() {
        table.push((PASS + slot, grade(0.9 + 0.04 * i as f32)));
    }
    table
}

/// The grading parameters: 16 layers, and both gradings by tonal range.
fn grading() -> Vec<u32> {
    let mut p = vec![0; 700];
    for i in 0..16 {
        let (k, at) = (i as f32, 16 * i);
        put(&mut p, at, &[0.04 + 0.002 * k]);
        put(&mut p, 272 + at, &[0.002 * k, 0.001, -0.001 * k]);
        put(&mut p, 528 + at, &[1.0 + 0.01 * k, 1.02, 0.98]);
        put(&mut p, 784 + at, &[1.0, 0.98, 0.95 + 0.01 * k, 0.4]);
        put(&mut p, 1040 + at, &[0.9, 0.95, 1.0 + 0.01 * k, 0.2]);
        put(&mut p, 1296 + at, &[0.95 + 0.01 * k]);
        put(&mut p, 1552 + at, &[0.9 + 0.02 * k]);
        put(&mut p, 2448 + at, &[32.0 / 33.0, 0.5 / 33.0]);
    }
    put(&mut p, 256, &[0.3]);
    put(&mut p, 1824, &[1.0 / 32.0]);
    p[1828 / 4] = 33;
    p[1832 / 4] = 1;
    p[1836 / 4] = 1;
    for (at, pivot, gain, bounds) in [(1840, 0.18, [1.02, 0.99, 1.01, 1.05], [0.1, 0.5, 8.0]), (2144, 0.42, [0.02, -0.01, 0.01, 0.05], [0.3, 0.6, 1.0])] {
        for r in 0..3 {
            let k = r as f32;
            put(&mut p, at + 96 * r, &[
                0.001 * k, 0.0, 0.001, 0.0005, 1.0, 1.02, 0.98, 1.0 + 0.03 * k, gain[0], gain[1], gain[2], gain[3],
                1.0, 1.05, 0.95, 1.0 + 0.02 * k, 1.0, 1.01, 1.02, 1.0 + 0.04 * k, pivot,
            ]);
        }
        put(&mut p, at + 288, &bounds);
    }
    p
}

fn white_balance() -> Vec<u32> {
    let mut p = vec![0; 64];
    p[0] = 1;
    put(&mut p, 4, &[5600.0, 0.1, 6500.0]);
    put(&mut p, 20, &[0.3, 0.2, 3000.0, 9000.0, 6100.0, 0.25]);
    put(&mut p, 44, &[5000.0, 6500.0, 0.05, 6500.0, 6400.0, 0.0, 7500.0, 6500.0, -0.05]);
    put(&mut p, 80, &[0.05, 0.2, 0.8, 4.0]);
    p[96 / 4] = 1;
    put(&mut p, 112, &[0.4, 0.8, 0.02]);
    p
}

const MAPPERS: [&str; 2] = ["CS_BakeACESWithGamutCompressTonemapOnlyLUT_QuasiLogShaper", "CS_BakeCESTonemapOnlyLUT_QuasiLogShaper"];

#[test]
#[ignore = "wants the title's programs (LARP_RENODX_PROGRAMS), DXC_RENODX, LARP_HDR=1 and a D3D12 device"]
fn vanilla_is_the_titles_own_picture() {
    let mut bench = Bench::new();
    let vanilla = neutral();
    let mut tone_map = Vec::new();
    for name in MAPPERS {
        let (native, ours) = pair(name);
        let title = bake(&bench, &native, &vanilla);
        same(name, &title, &bake(&bench, &ours, &vanilla), 0.01);
        if tone_map.is_empty() { tone_map = title; }
    }
    bench.vs = full_screen("float4 c : COLOR; float2 t : TEXCOORD;", "o.c = 1; o.t = uv;");
    let (native, ours) = pair("PS_BlitHDRACES");
    let inputs = output_inputs(frame(1000.0));
    same("PS_BlitHDRACES", &bench.run(&native, [FRAME, PASS], &inputs, &vanilla), &bench.run(&ours, [FRAME, PASS], &inputs, &vanilla), 0.01);
    let layers: Vec<(u32, Data)> = (0..16u32).map(|i| (PASS + 32 * i, texture(3, [33; 3], move |[r, g, b], _| {
        let f = |v: f32| (v * 33.0 - 0.5) / 32.0;
        [f(r).powf(0.92 + 0.01 * i as f32), f(g), f(b) * 0.97 + 0.01, 1.0]
    }))).collect();
    let table = Data::Output([33; 3], [5, 5, 33]);
    let mut tables = vec![(
        "CS_LUT3DBakeColorGradingAdjustments",
        vec![
            (PASS, texture(2, [2, 2, 1], |_, n| [5800.0 + 100.0 * n as f32, 0.1, 0.0, 0.0])),
            (PASS + 32, table.clone()),
            (PASS + 64, Data::Buffer(white_balance())),
            (PASS + 96, Data::Buffer(grading())),
        ],
    )];
    for name in ["CS_LUT3DBlend4", "CS_LUT3DBlend4WithBaseLayer", "CS_LUT3DBlend8", "CS_LUT3DBlend8WithBaseLayer", "CS_LUT3DBlend16", "CS_LUT3DBlend16WithBaseLayer"] {
        let mut inputs = layers.clone();
        inputs.extend([(PASS + 512, table.clone()), (PASS + 544, Data::Buffer(grading()))]);
        tables.push((name, inputs));
    }
    for name in ["CS_LUT3DBlend4WithTonalAdjustments", "CS_LUT3DBlend8WithTonalAdjustments", "CS_LUT3DBlend16WithTonalAdjustments"] {
        tables.push((name, vec![(PASS, table.clone()), (PASS + 32, Data::Buffer(grading()))]));
    }
    for (name, inputs) in tables {
        let (native, ours) = pair(name);
        same(name, &bench.run(&native, [FRAME, PASS], &inputs, &vanilla), &bench.run(&ours, [FRAME, PASS], &inputs, &vanilla), 0.01);
    }
    let (native, ours) = pair("PS_BlitUISDRToBackbuffer");
    let inputs = vec![
        (FRAME, blue_noise()),
        (FRAME + 32, texture(2, [WIDTH, HEIGHT, 1], |[u, v, _], n| [u, v, noise(n), u])),
        (FRAME + 64, Data::Buffer(hdr_buffer(0.04, 1000.0, 420.0, 1.15))),
        (FRAME + 96, Data::Buffer(dither(1))),
    ];
    same("PS_BlitUISDRToBackbuffer", &bench.run(&native, [FRAME, PASS], &inputs, &vanilla), &bench.run(&ours, [FRAME, PASS], &inputs, &vanilla), 0.01);
    bench.vs = full_screen("float4 t : TEXCOORD; float e : TEXCOORD1;", "o.t = float4(uv, 1.3, 0); o.e = log2(1.3);");
    let inputs = composite_inputs(tone_map);
    for name in ["PS_Composite", "PS_CompositeNoise", "PS_CompositeNMB", "PS_CompositeNMBNoise", "PS_CompositeMaskedLUTs", "PS_CompositeNMBMaskedLUTs"] {
        let (native, ours) = pair(name);
        same(name, &bench.run(&native, [FRAME, PASS], &inputs, &vanilla), &bench.run(&ours, [FRAME, PASS], &inputs, &vanilla), 0.05);
    }
    let of = |slot: u32| inputs.iter().find(|(s, _)| *s == PASS + slot).unwrap().1.clone();
    let late = vec![(PASS, of(160)), (PASS + 64, frame(1000.0)), (PASS + 128, of(1344))];
    let (native, ours) = pair("PS_LateComposite");
    same("PS_LateComposite", &bench.run(&native, [FRAME, PASS], &late, &vanilla), &bench.run(&ours, [FRAME, PASS], &late, &vanilla), 0.05);
    // The exposure grid's parameters: the composite's, from its bloom weights and its vignette on.
    let Data::Buffer(post) = of(1344) else { unreachable!() };
    let mut p = post[20..24].to_vec();
    p.extend(&post[148..204]);
    p.resize(60, 0);
    put(&mut p, 240, &[1.0 / WIDTH as f32, 1.0 / HEIGHT as f32]);
    p.extend([WIDTH, HEIGHT]);
    let size = [WIDTH.div_ceil(64), HEIGHT.div_ceil(64), 32];
    let grid = vec![
        (FRAME + 128, Data::Params(vec![0.9f32.to_bits(), 0, 0, 0])),
        (PASS, of(128)), (PASS + 32, of(1216)), (PASS + 64, of(1152)),
        (PASS + 96, Data::Output(size, [size[0], size[1], 1])), (PASS + 128, Data::Buffer(p)),
    ];
    let (native, ours) = pair("CS_ComputeLuminanceBilateralGrid");
    // (sums of a tile's 4096 pixels, each rounded to 1/512 on its own)
    same("CS_ComputeLuminanceBilateralGrid", &bench.run(&native, [FRAME, PASS], &grid, &vanilla), &bench.run(&ours, [FRAME, PASS], &grid, &vanilla), 4.0);
}

/// One texel of the bloom that is no number, and one without end: the pixels they reach go without bloom, as
/// with LMB's guard of the title's composite, and every other pixel is as it was.
#[test]
#[ignore = "wants the title's programs (LARP_RENODX_PROGRAMS), DXC_RENODX, LARP_HDR=1 and a D3D12 device"]
fn a_broken_texel_of_the_bloom_costs_only_its_bloom() {
    let mut bench = Bench::new();
    let mut constants = neutral();
    let tone_map = bake(&bench, &pair(MAPPERS[0]).1, &constants);
    bench.vs = full_screen("float4 t : TEXCOORD; float e : TEXCOORD1;", "o.t = float4(uv, 1.3, 0); o.e = log2(1.3);");
    let inputs = composite_inputs(tone_map);
    let with = |bloom: fn(u32) -> Option<f32>| {
        let mut inputs = inputs.clone();
        let slot = inputs.iter_mut().find(|(s, _)| *s == PASS + 1152).unwrap();
        slot.1 = texture(2, [64, 36, 1], move |_, n| [800, 809, 831, 877].map(|k| bloom(n).unwrap_or(noise(n + k))));
        inputs
    };
    let (clean, none) = (with(|_| None), with(|_| Some(0.0)));
    let broken = with(|n| match n { 1000 => Some(f32::NAN), 1500 => Some(f32::INFINITY), _ => None });
    for mapper in [VANILLA, PHOTOPIC_DRT] {
        constants[Field::ToneMapper as usize] = mapper.to_bits();
        for name in ["PS_Composite", "PS_CompositeNoise", "PS_CompositeNMB", "PS_CompositeNMBNoise", "PS_CompositeMaskedLUTs", "PS_CompositeNMBMaskedLUTs"] {
            let (_, ours) = pair(name);
            let [clean, none, broken] = [&clean, &none, &broken].map(|i| bench.run(&ours, [FRAME, PASS], i, &constants));
            let near = |a: &Rgba, b: &Rgba| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 0.002 * a.abs().max(b.abs()) + 0.05);
            let mut without = 0;
            for (i, pixel) in broken.iter().enumerate() {
                if near(pixel, &clean[i]) { continue; }
                assert!(near(pixel, &none[i]), "{name}, tone mapper {mapper}, pixel {i}: {pixel:?}, not {:?} or {:?}", clean[i], none[i]);
                without += 1;
            }
            assert!(without > 0 && without < broken.len() / 50, "{name}: {without} pixels");
            println!("{name:<28} tone mapper {mapper}: {without} of {} pixels without bloom, none broken", broken.len());
        }
    }
}

/// The grain moves the luminance both ways and evenly, most in dark parts, none above Game Brightness; another seed
/// gives another grain, none of it reaches Vanilla, and at 0 the picture is the one without it.
#[test]
#[ignore = "wants the title's programs (LARP_RENODX_PROGRAMS), DXC_RENODX, LARP_HDR=1 and a D3D12 device"]
fn the_film_grain_is_renodx_s_and_stays_out_of_vanilla() {
    let mut bench = Bench::new();
    let (_, baker) = pair(MAPPERS[0]);
    bench.vs = full_screen("float4 t : TEXCOORD; float e : TEXCOORD1;", "o.t = float4(uv, 1.3, 0); o.e = log2(1.3);");
    for (mapper, seen) in [(PHOTOPIC_DRT, true), (PSYCHOV, true), (VANILLA, false)] {
        let mut constants = neutral();
        constants[Field::ToneMapper as usize] = mapper.to_bits();
        constants[Field::PeakNits as usize] = 800.0f32.to_bits();
        let inputs = composite_inputs(bake(&bench, &baker, &constants));
        for name in ["PS_Composite", "PS_CompositeNMB", "PS_CompositeNoise"] {
            let (_, ours) = pair(name);
            let run = |strength: f32, seed: f32| {
                let mut c = constants;
                c[Field::FilmGrain as usize] = (strength * 0.02).to_bits();
                c[super::FILM_GRAIN_SEED] = seed.to_bits();
                bench.run(&ours, [FRAME, PASS], &inputs, &c)
            };
            let (plain, same_plain) = (run(0.0, 0.0), run(0.0, 0.7));
            assert_eq!(plain, same_plain, "{name}: a seed alone changes the picture");
            let (one, other) = (run(50.0, 0.3), run(50.0, 0.7));
            if !seen {
                assert_eq!(plain, one, "{name}: grain on Vanilla");
                continue;
            }
            assert_ne!(one, other, "{name}: the grain stands still");
            assert!(one.iter().flatten().all(|v| v.is_finite()), "{name}");
            let y = |c: &Rgba| 0.272_228_72 * c[0] + 0.674_081_77 * c[1] + 0.053_689_517 * c[2];
            let part = |low: f32, high: f32| {
                let r: Vec<f32> = plain.iter().zip(&one).filter(|(p, _)| y(p) > low * 203.0 && y(p) <= high * 203.0)
                    .map(|(p, g)| y(g) / y(p) - 1.0).collect();
                let mean = r.iter().sum::<f32>() / r.len().max(1) as f32;
                (r.len(), mean, r.iter().fold(0.0f32, |m, v| m.max(v.abs())))
            };
            let (dark, middle, bright) = (part(0.005, 0.05), part(0.1, 0.3), part(1.2, 1e9));
            println!("{name:<20} mapper {mapper}: (pixels, mean, most) dark {dark:?} middle {middle:?} bright {bright:?}");
            // 0.03 * 1.667 * 10^(0.88 - 0.736 * 3 y): 0.38 at black, 0.23 at y 0.1, nothing past y 1.
            for (n, mean, most) in [dark, middle] {
                assert!(n < 200 || (mean.abs() < 0.03 && most > 0.05 && most < 0.40), "{name}: {n} {mean} {most}");
            }
            assert!(bright.0 == 0 || bright.2 < 0.002, "{name}: {bright:?}");
        }
    }
}

#[test]
#[ignore = "wants the title's programs (LARP_RENODX_PROGRAMS), DXC_RENODX, LARP_HDR=1 and a D3D12 device"]
fn each_tone_mapper_reaches_the_display_as_set() {
    let mut bench = Bench::new();
    let (_, baker) = pair(MAPPERS[0]);
    let (_, output) = pair("PS_BlitHDRACES");
    bench.vs = full_screen("float4 c : COLOR; float2 t : TEXCOORD;", "o.c = 1; o.t = uv;");
    let gray = |t: &[Rgba], i: usize| t[i * (1 + 64 + 64 * 64)];
    println!("gray through the table and the output pass, in nits (peak 800, game 203):");
    for (name, mapper) in [("vanilla", VANILLA), ("vanilla+", 1.0), ("PhotopicDRT", PHOTOPIC_DRT), ("PsychoV-37", PSYCHOV), ("SDR", 4.0)] {
        let mut constants = neutral();
        constants[Field::ToneMapper as usize] = mapper.to_bits();
        constants[Field::PeakNits as usize] = 800.0f32.to_bits();
        let table = bake(&bench, &baker, &constants);
        assert!(table.iter().flatten().all(|v| v.is_finite()), "{name}");
        let ramp: Vec<Rgba> = (0..64).map(|i| gray(&table, i)).collect();
        assert!(ramp.windows(2).all(|w| w[1][1] >= w[0][1] - 1e-3), "{name} is not even: {ramp:?}");
        let row = ramp.clone();
        let shown = bench.run(&output, [FRAME, PASS], &{
            let mut inputs = output_inputs(texture(2, [64, 1, 1], move |_, n| row[n as usize]));
            inputs[4].1 = Data::Buffer(dither(0));
            inputs
        }, &constants);
        let nits = |v: f32| { let p = v.max(0.0).powf(1.0 / 78.84375); 10_000.0 * ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.159301758) };
        let at = |i: usize| nits(shown[(i as f32 * WIDTH as f32 / 64.0) as usize + 1][1]);
        println!("  {name:<12} black {:.4}, scene 0.18 {:.1}, 1.0 {:.1}, 4.0 {:.1}, brightest {:.1}", at(0), at(27), at(38), at(47), at(63));
        if mapper != VANILLA {
            assert!(at(63) <= 800.0 * 1.01, "{name} goes past the peak: {}", at(63));
        }
    }
}
