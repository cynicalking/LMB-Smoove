//! How many pixel programs of the title sample a texture behind a branch that splits the four pixels of a quad, and
//! what keeping them together makes of those (`LARP_QUAD_BRANCHES`): counts, sizes, and whether the card takes them.
//!
//! `LARP_PS_FOLDER=<folder of the title's .dxbc files> cargo test -p larp-shader --features host --test quad_branches_corpus -- --ignored --nocapture`

#![cfg(all(windows, feature = "host"))]

use larp_shader::emit;

#[test]
#[ignore = "needs the title's programs (LARP_PS_FOLDER)"]
fn programs_whose_quads_are_kept_together() {
    let folder = std::env::var("LARP_PS_FOLDER").expect("LARP_PS_FOLDER");
    emit::set_host_max_wave(32);
    let files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((0usize, 0usize, 0u32, Vec::new()));
    let bytes_made = std::sync::atomic::AtomicUsize::new(0);
    let refused = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let host = emit::host::Host::new().expect("a card");
                while let Some(file) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let bytes = std::fs::read(file).unwrap();
                    emit::quad_branches_taken();
                    let made = emit::translate(&bytes);
                    let taken = emit::quad_branches_taken();
                    if let Ok(shader) = &made {
                        bytes_made.fetch_add(shader.dxil.len(), std::sync::atomic::Ordering::Relaxed);
                        if let Err(e) = emit::host::stub_vs(shader).and_then(|vs| host.pipeline(&vs, shader).map(drop)) {
                            refused.lock().unwrap().push(format!("{} (together {taken}): {}", file.file_stem().unwrap().to_string_lossy(), e.to_string().chars().take(90).collect::<String>()));
                        }
                    }
                    let mut found = found.lock().unwrap();
                    found.0 += 1;
                    if made.is_ok() && taken > 0 {
                        found.1 += 1;
                        found.2 += taken;
                        found.3.push((taken, file.file_stem().unwrap().to_string_lossy().into_owned(), made.unwrap().dxil.len()));
                    }
                }
            });
        }
    });
    let (programs, together, branches, mut which) = found.into_inner().unwrap();
    which.sort_by(|a, b| b.cmp(a));
    let refused = refused.into_inner().unwrap();
    println!("bytes of all {}, refused by the card {}: {:?}", bytes_made.into_inner(), refused.len(), &refused[..refused.len().min(4)]);
    println!("programs {programs}, with quads kept together {together}, branches {branches}; most: {:?}", &which[..which.len().min(8)]);
}
