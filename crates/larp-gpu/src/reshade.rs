//! ReShade beside the layer instead of between it and the card.
//!
//! As `dxgi.dll`, ReShade wraps the factory, the device, the queues and the swap chain, and with them all
//! that Streamline's frame generation does. Here it is `ReShade64.dll` beside the program: it is loaded
//! with its graphics hooks off (`RESHADE_DISABLE_GRAPHICS_HOOK`, its own switch) and given the swap chain
//! by its interface for programs (`ReShadeCreateEffectRuntime`), so all it does is draw its window and its
//! effects into the finished picture, once for each frame of the title, right before the present.
//!
//! What needs the hooks does not work this way: add-ons that watch the title's draws, and effects that read
//! the depth. The settings add-on (`addon/`) does not, and is loaded here.
//!
//! Not drawn where larp's own frame generation presents (`crate::dlssfg`). `LARP_RESHADE=0` leaves it out.

use std::ffi::{CString, c_char, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_LIST_TYPE_DIRECT, ID3D12CommandQueue, ID3D12Device};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain3;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::core::{GUID, Interface, PCSTR, PCWSTR};

const LIBRARY: &str = "ReShade64.dll";
const ADDON: &str = "larp-settings.addon64";
/// `reshade::api::device_api::d3d12`.
const D3D12: u32 = 0xc000;
/// Where ReShade looks for a swap chain's color space (`GUID_SwapChainColorSpace`); its own hook sets it.
const COLOR_SPACE: GUID = GUID::from_u128(0x018b57e4_1493_4953_adf2_de6d99cc05e5);

type Create = unsafe extern "system" fn(u32, *mut c_void, *mut c_void, *mut c_void, *const c_char, *mut *mut c_void) -> bool;
type Act = unsafe extern "system" fn(*mut c_void);

struct Api {
    create: Create,
    destroy: Act,
    present: Act,
    config: CString,
}

/// ReShade's runtime over a swap chain.
struct Shown {
    runtime: *mut c_void,
    swap_chain: IDXGISwapChain3,
    queue: ID3D12CommandQueue,
    hdr: bool,
}
// SAFETY: used under the lock alone.
unsafe impl Send for Shown {}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static ATTACHED: AtomicBool = AtomicBool::new(false);

fn shown() -> std::sync::MutexGuard<'static, Option<Shown>> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

fn export(module: HMODULE, name: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    // SAFETY: a loaded module and a NUL-terminated name.
    unsafe { GetProcAddress(module, PCSTR(name.as_ptr().cast())) }
}

/// What ReShade calls itself, "6.7.3" (`extern const char *ReShadeVersion`).
fn version(module: HMODULE) -> String {
    let Some(at) = export(module, c"ReShadeVersion") else { return String::new() };
    // SAFETY: an exported pointer to a constant string.
    unsafe {
        let text = *(at as *const *const c_char);
        if text.is_null() { String::new() } else { std::ffi::CStr::from_ptr(text).to_string_lossy().into_owned() }
    }
}

/// 6.9.0 and 6.9.1 give a runtime made by a program no input ("Fix effect runtimes created through the API
/// not receiving any input", 2026-12-20).
fn deaf(version: &str) -> bool {
    ["6.9.0", "6.9.1"].iter().any(|v| version == *v || version.starts_with(&format!("{v}.")))
}

/// Whether ReShade already stands in for one of Windows' graphics libraries.
fn in_between() -> Option<&'static str> {
    ["dxgi.dll", "d3d12.dll"].into_iter().find(|name| {
        // SAFETY: a NUL-terminated name.
        let module = unsafe { GetModuleHandleW(PCWSTR(wide(name.as_ref()).as_ptr())) };
        module.is_ok_and(|m| export(m, c"ReShadeVersion").is_some())
    })
}

fn wanted() -> bool {
    let off = |var: &str, value: &[&str]| std::env::var(var).is_ok_and(|v| value.contains(&v.trim().to_ascii_lowercase().as_str()));
    !off("LARP_RESHADE", &["0", "off", "false"]) && !off("LARP_NO_MODS", &["1"])
}

fn load(folder: &Path) -> Option<Api> {
    let library = folder.join(LIBRARY);
    if let Some(name) = in_between() {
        tracing::warn!(as_ = name, "ReShade: it stands between the program and the card, which costs frames; as {LIBRARY} it would not");
        return None;
    }
    if !wanted() || !library.is_file() {
        return None;
    }
    let switches = ["RESHADE_DISABLE_GRAPHICS_HOOK", "RESHADE_DISABLE_LOADING_CHECK"];
    // SAFETY: Windows' own calls, which take their own lock.
    switches.iter().for_each(|v| unsafe { std::env::set_var(v, "1") });
    // SAFETY: a NUL-terminated path of a library the user put there.
    let module = unsafe { LoadLibraryW(PCWSTR(wide(library.as_os_str()).as_ptr())) };
    // SAFETY: as above. ReShade has read them.
    switches.iter().for_each(|v| unsafe { std::env::remove_var(v) });
    let module = module.inspect_err(|e| tracing::warn!(error = %e, "ReShade: {LIBRARY} did not load")).ok()?;
    let (create, destroy, present) = (
        export(module, c"ReShadeCreateEffectRuntime"), export(module, c"ReShadeDestroyEffectRuntime"),
        export(module, c"ReShadeUpdateAndPresentEffectRuntime"),
    );
    let (Some(create), Some(destroy), Some(present)) = (create, destroy, present) else {
        tracing::warn!("ReShade: this build of it has no interface for programs (it takes the one with full add-on support)");
        return None;
    };
    let version = version(module);
    if deaf(&version) {
        tracing::warn!(version, "ReShade: this version gets no keys and no mouse this way (a fault of its own, mended after 6.9.1); 6.7.3 and 6.8 do");
    }
    let addon = folder.join(ADDON);
    if addon.is_file() {
        // SAFETY: as above; it registers itself with the ReShade it finds.
        let loaded = unsafe { LoadLibraryW(PCWSTR(wide(addon.as_os_str()).as_ptr())) };
        if let Err(e) = loaded {
            tracing::warn!(error = %e, "ReShade: {ADDON} did not load");
        }
    }
    tracing::info!(version, "ReShade: loaded beside the program, without its graphics hooks");
    // SAFETY: the signatures of ReShade's `reshade.hpp`.
    unsafe {
        Some(Api {
            create: std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(create),
            destroy: std::mem::transmute::<unsafe extern "system" fn() -> isize, Act>(destroy),
            present: std::mem::transmute::<unsafe extern "system" fn() -> isize, Act>(present),
            config: CString::new(folder.join("ReShade.ini").to_string_lossy().into_owned()).ok()?,
        })
    }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| std::env::current_exe().ok().and_then(|exe| load(exe.parent()?))).as_ref()
}

fn make(api: &Api, swap_chain: &IDXGISwapChain3, queue: &ID3D12CommandQueue) -> Option<Shown> {
    let hdr = crate::hdr::hdr_active();
    let space = if hdr { DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 } else { DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 };
    let mut runtime = std::ptr::null_mut();
    // SAFETY: live objects; ReShade compares the device with the one the swap chain names, which this is.
    let made = unsafe {
        if queue.GetDesc().Type != D3D12_COMMAND_LIST_TYPE_DIRECT {
            return None;
        }
        let device: ID3D12Device = swap_chain.GetDevice().ok()?;
        let _ = swap_chain.SetPrivateData(&COLOR_SPACE, size_of_val(&space) as u32, (&raw const space).cast());
        (api.create)(D3D12, device.as_raw(), queue.as_raw(), swap_chain.as_raw(), api.config.as_ptr(), &mut runtime)
    };
    if !made || runtime.is_null() {
        tracing::warn!("ReShade: it does not take the swap chain; see ReShade.log");
        return None;
    }
    tracing::info!(hdr, "ReShade: draws into the finished picture");
    Some(Shown { runtime, swap_chain: swap_chain.clone(), queue: queue.clone(), hdr })
}

/// Gives ReShade a swap chain just made or resized, with the queue its buffers are written on.
pub fn attach(swap_chain: &IDXGISwapChain3, queue: &ID3D12CommandQueue) {
    let Some(api) = api() else { return };
    detach();
    let made = make(api, swap_chain, queue);
    ATTACHED.store(made.is_some(), Ordering::Release);
    *shown() = made;
}

/// Takes the swap chain back, before its buffers are made again or it goes. ReShade waits for its own work.
/// The queue it had, to [`attach`] with again.
pub fn detach() -> Option<ID3D12CommandQueue> {
    let gone = shown().take()?;
    ATTACHED.store(false, Ordering::Release);
    if let Some(api) = api() {
        // SAFETY: made by `create`, and no longer reachable.
        unsafe { (api.destroy)(gone.runtime) };
    }
    Some(gone.queue)
}

/// Lets ReShade draw into the back buffer about to be shown, which is in its present state with all of the
/// layer's work on it submitted. One load where there is no ReShade.
#[inline]
pub fn before_present() {
    if ATTACHED.load(Ordering::Acquire) {
        draw();
    }
}

#[cold]
#[inline(never)]
fn draw() {
    let Some(api) = api() else { return };
    let mut now = shown();
    if now.as_ref().is_some_and(|s| s.hdr != crate::hdr::hdr_active()) {
        // The color space is ReShade's from the start on: it is made again for another.
        let was = now.take().expect("looked at above");
        // SAFETY: made by `create`, and no longer reachable.
        unsafe { (api.destroy)(was.runtime) };
        *now = make(api, &was.swap_chain, &was.queue);
        ATTACHED.store(now.is_some(), Ordering::Release);
    }
    if let Some(s) = now.as_ref() {
        // SAFETY: a live runtime, used by one thread at a time.
        unsafe { (api.present)(s.runtime) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_without_it_loads_nothing() {
        let empty = std::env::temp_dir().join(format!("larp-no-reshade-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        assert!(load(&empty).is_none());
        let _ = std::fs::remove_dir(&empty);
        assert!(!ATTACHED.load(Ordering::Acquire));
        before_present();
        assert!(detach().is_none());
    }

    #[test]
    fn the_versions_without_input() {
        assert!(deaf("6.9.0") && deaf("6.9.1") && deaf("6.9.1.2251"));
        assert!(!deaf("6.7.3") && !deaf("6.8.0") && !deaf("6.9.2") && !deaf("6.9.10") && !deaf(""));
    }

    #[test]
    fn windows_own_libraries_are_not_taken_for_it() {
        assert_eq!(in_between(), None);
    }
}
