//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs`. Only a Windows target has D3D12.
//!
//! Compiles the RenoDX mod's shaders (`shaders/renodx`) for `src/renodx.rs`, which holds them: with
//! the dxc `DXC_RENODX` names, else `DXC`, else the newest of the Windows Kits or the one on the path.
//! They need dxc 1.8 or newer (1.6 crashes on them).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Descriptors of the two view heaps a program is compiled for (`larp_shader::emit::view_heap_limit`).
const HEAPS: [u32; 2] = [1_000_000, 1 << 21];

fn dxc(from: &Path, args: &[&str], tool: &Path) -> Result<(), String> {
    let run = Command::new(tool)
        .current_dir(from)
        .args(["-nologo", "-E", "main", "-HV", "2021", "-enable-16bit-types"])
        .args(args)
        .output()
        .map_err(|e| format!("{} did not start: {e}", tool.display()))?;
    if run.status.success() {
        return Ok(());
    }
    Err(format!("{} {}:\n{}", tool.display(), args.join(" "), String::from_utf8_lossy(&run.stderr)))
}

/// The compilers to try, best first.
fn compilers() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> =
        ["DXC_RENODX", "DXC"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    let mut kits: Vec<PathBuf> = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin")
        .into_iter()
        .flatten()
        .flatten()
        .map(|v| v.path().join("x64").join("dxc.exe"))
        .filter(|p| p.is_file())
        .collect();
    kits.sort();
    found.extend(kits.into_iter().rev());
    found.push("dxc".into());
    found
}

fn renodx(out: &Path) {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let from = manifest.join("../../shaders/renodx");
    for name in ["DXC_RENODX", "DXC"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed={}", from.display());
    let list = std::fs::read_to_string(from.join("programs.txt")).expect("shaders/renodx/programs.txt");
    let programs: Vec<[&str; 3]> = list
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split_whitespace().collect::<Vec<_>>().try_into().expect("a program's hash, stage and file"))
        .collect();
    let target = |file: &str| file.rsplit('.').nth(1).expect("a name with its target").to_owned();
    // One of the programs old compilers crash on.
    let probe = programs.iter().find(|p| p[2].contains("PS_BlitHDRPaperwhiteCalibration")).expect("the probe");
    let probed = out.join("probe.dxil");
    let mut why = Vec::new();
    let tool = compilers()
        .into_iter()
        .find(|tool| {
            dxc(&from, &["-T", &target(probe[2]), "-O3", probe[2], "-Fo", probed.to_str().unwrap()], tool)
                .map_err(|e| why.push(e))
                .is_ok()
        })
        .unwrap_or_else(|| {
            panic!(
                "no shader compiler here compiles the RenoDX mod: name dxc 1.8 or newer in DXC_RENODX \
                 (github.com/microsoft/DirectXShaderCompiler)\n{}",
                why.join("\n")
            )
        });
    let wide = out.join("wide");
    copy_for_wide_heap(&from.join("src"), &wide);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, usize::from).min(12);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some([hash, _, file]) = programs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let target = target(file);
                    let code = |heap: u32| out.join(format!("{hash}.{heap}.dxil")).to_str().unwrap().to_owned();
                    let flags = ["-T", &target, "-O3", "-Qstrip_debug", "-Qstrip_reflect"];
                    let copied = Path::new(file).with_file_name(format!("{hash}.hlsl"));
                    let copied = copied.strip_prefix("src").unwrap().to_str().unwrap().to_owned();
                    let done = std::fs::copy(from.join(file), wide.join(&copied))
                        .map_err(|e| format!("{copied}: {e}"))
                        .and_then(|_| dxc(&from, &[&flags[..], &[file, "-Fo", &code(HEAPS[0])]].concat(), &tool))
                        .and_then(|()| dxc(&wide, &[&flags[..], &[&copied, "-Fo", &code(HEAPS[1])]].concat(), &tool));
                    if let Err(e) = done {
                        panic!("the RenoDX mod: {e}");
                    }
                }
            });
        }
    });
    let mut table = String::from("static PROGRAMS: &[Program] = &[\n");
    for [hash, stage, file] in &programs {
        let name = file.rsplit('/').next().unwrap().split('.').next().unwrap();
        let bytes = |heap: u32| format!("include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{hash}.{heap}.dxil\"))");
        table += &format!(
            "    Program {{ hash: {hash:?}, stage: {stage:?}, name: {name:?}, code: {}, wide: {} }},\n",
            bytes(HEAPS[0]),
            bytes(HEAPS[1])
        );
    }
    std::fs::write(out.join("renodx.rs"), table + "];\n").unwrap();
}

/// The mod's includes under `from`, copied to `to` with the view heap's size, and the slot of the
/// title's memory in it, of the larger heap.
fn copy_for_wide_heap(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_for_wide_heap(&path, &to);
        } else if path.file_name().is_some_and(|n| n == "common.hlsli") {
            let mut source = std::fs::read_to_string(&path).unwrap();
            for (name, [narrow, wide]) in [("HEAP_SIZE", HEAPS), ("FALLBACK_BUFFER_INDEX", HEAPS.map(memory_slot))] {
                let line = |value| format!("static const uint {name} = {value}u;");
                let found = source.matches(&line(narrow)).count();
                assert_eq!(found, 1, "{}: one line \"{}\"", path.display(), line(narrow));
                source = source.replace(&line(narrow), &line(wide));
            }
            std::fs::write(&to, source).unwrap();
        } else if path.extension().is_some_and(|e| e == "hlsli" || e == "hlsl" || e == "h") {
            std::fs::copy(&path, &to).unwrap();
        }
    }
}

/// The slot of the title's memory in a view heap (`larp_shader::emit::heap_view_slot`).
fn memory_slot(heap: u32) -> u32 {
    heap - 1 - 1 - (1 << 17) - (1 << 18) + 1
}

fn main() {
    println!("cargo:rerun-if-changed=d3d12ma");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    renodx(&PathBuf::from(std::env::var_os("OUT_DIR").unwrap()));
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKVersion,DATA");
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKPath,DATA");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .define("_DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR", None)
        .include("d3d12ma")
        .file("d3d12ma/D3D12MemAlloc.cpp")
        .file("d3d12ma/shim.cpp")
        .warnings(false)
        .compile("larp_d3d12ma");
    cc::Build::new()
        .file("d3d12ma/seh_guard.c")
        .warnings(false)
        .compile("larp_seh_guard");
}
