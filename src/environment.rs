/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The core of the emulator: management of state, execution, threading.
//!
//! Unlike its siblings, this module should be considered private and only used
//! via the re-exports one level up.

pub mod mutex;
mod nullable_box;

use crate::abi::{CallFromHost, GuestFunction};
use crate::audio::openal::OpenALManager;
use crate::cpu::Cpu;
use crate::libc::semaphore::sem_t;
use crate::mem::{GuestUSize, MutPtr, MutVoidPtr};
use crate::{
    abi, bundle, cpu, dyld, frameworks, fs, gdb, image, libc, mach_o, mem, objc, options, stack,
    window,
};
use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::TcpListener;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use crate::libc::pthread::cond::pthread_cond_t;
use crate::libc::stdio::FILE;
use crate::window::DeviceFamily;
use corosensei::{Coroutine, Yielder};
pub use mutex::{MutexId, MutexType, PTHREAD_MUTEX_DEFAULT};
use nullable_box::NullableBox;

/// Index into the [Vec] of threads. Thread 0 is always the main thread.
pub type ThreadId = usize;

pub type HostContext = Coroutine<Environment, Environment, Environment>;

/// Bookkeeping for a thread.
pub struct Thread {
    /// The current running state of the thread. See [ThreadState].
    pub state: ThreadState,
    /// If this is not [ThreadBlock::NotBlocked], the thread is not executing
    /// until a certain condition is fufilled.
    pub blocked_by: ThreadBlock,
    /// Container for thread local state of various child modules
    pub framework_state: frameworks::ThreadLocalState,
    /// After a secondary thread finishes, this is set to the returned value.
    return_value: Option<MutVoidPtr>,
    /// Context object containing the CPU state for this thread.
    ///
    /// There should always be `(threads.len() - 1)` contexts in existence.
    /// When a thread is currently executing, its state is stored directly in
    /// the CPU, rather than in a context object. In that case, this field is
    /// None. See also: [std::mem::take] and [cpu::Cpu::swap_context].
    pub guest_context: Option<Box<cpu::CpuContext>>,
    /// The coroutine associated with this thread.
    ///
    /// In more typical rust, this is equivalent to to a [std::future::Future].
    /// Like a [std::future::Future], it holds the call stack so the inner
    /// function can (cooperatively) suspend execution and be resumed at a
    /// later time. Unlike a [std::future::Future], the call stack is actually
    /// stored as a stack, and not as an anonymous, compiler generated,
    /// (typically heap allocated) object.
    host_context: Option<HostContext>,
    /// Address range of this thread's stack, used to check if addresses are in
    /// range while producing a stack trace.
    pub stack: Option<std::ops::RangeInclusive<u32>>,
}

impl Thread {
    fn is_blocked(&self) -> bool {
        !matches!(self.blocked_by, ThreadBlock::NotBlocked)
    }
    pub fn is_alive(&self) -> bool {
        !matches!(self.state, ThreadState::Dead)
    }
    pub fn is_running(&self) -> bool {
        matches!(self.state, ThreadState::Running | ThreadState::Stepping)
    }
}

impl std::fmt::Debug for Thread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Thread {{ state: {:?}, blocked_by: {:?}, return_value: {:?} }}",
            self.state, self.blocked_by, self.return_value
        )
    }
}

/// The struct containing the entire emulator state. Methods are provided for
/// execution and management of threads.
pub struct Environment {
    /// Reference point for various timing functions.
    pub startup_time: Instant,
    /// What the user passes to the app, without the path of the app
    pub app_args: Vec<String>,
    pub bundle: NullableBox<bundle::Bundle>,
    pub fs: NullableBox<fs::Fs>,
    /// The window is only absent when running in headless mode.
    pub window: Option<Box<window::Window>>,
    pub openal_manager: NullableBox<OpenALManager>,
    pub mem: NullableBox<mem::Mem>,
    /// Loaded binaries. Index `0` is always the app binary, other entries are
    /// dynamic libraries.
    pub bins: Vec<mach_o::MachO>,
    /// Where the last one of [Self::bins] ends
    code_end: u32,
    native_code: crate::native_code::NativeCode,
    pub objc: NullableBox<objc::ObjC>,
    pub dyld: NullableBox<dyld::Dyld>,
    pub cpu: NullableBox<cpu::Cpu>,
    pub current_thread: ThreadId,
    pub threads: Vec<Thread>,
    pub libc_state: NullableBox<libc::State>,
    pub framework_state: NullableBox<frameworks::State>,
    pub mutex_state: NullableBox<mutex::MutexState>,
    pub options: NullableBox<options::Options>,
    gdb_server: Option<Box<gdb::GdbServer>>,
    pub env_vars: HashMap<Vec<u8>, MutPtr<u8>>,
    /// Set to [true] when created using [Environment::new_without_app].
    pub dump_file: Option<std::fs::File>,
    yielder: *const Yielder<Environment, Environment>,
    // The amount of ticks to run for Some(value), or single-stepping for None.
    // Sadly, setting ticks to 1 does not step properly, so Option is required.
    remaining_ticks: Option<u64>,
    panic_cell: Rc<Cell<Option<Environment>>>,
    /// The code of the app has just crashed, and the current panic is about
    /// that.
    app_crashed: bool,
}

/// What to do next when executing this thread.
enum ThreadNextAction {
    /// Continue CPU emulation.
    Continue,
    /// Return to host.
    ReturnToHost,
    /// Debug the current CPU error.
    DebugCpuError(cpu::CpuError),
}

/// If/what a thread is blocked by.
#[derive(Debug, Clone, PartialEq)]
pub enum ThreadBlock {
    // Default state. (thread is not blocked)
    NotBlocked,
    // Thread is sleeping. (until Instant)
    Sleeping(Instant),
    // Thread is waiting for a mutex to unlock.
    Mutex(MutexId),
    // Thread is waiting on a semaphore.
    Semaphore(MutPtr<sem_t>),
    // Thread is waiting on a condition variable
    Condition(MutPtr<pthread_cond_t>, Option<Duration>),
    // Thread is waiting for another thread to finish (joining).
    Joining(ThreadId, MutPtr<MutVoidPtr>),
    // Thread has hit a cpu error, and is waiting to be debugged.
    WaitingForDebugger(Option<cpu::CpuError>),
    // Thread is suspended. We keep a suspend count and a previous thread state
    // (boxed to avoid cyclic dependency), which would be restored upon
    // resuming.
    Suspended(usize, Box<ThreadBlock>),
    // Thread is waiting on a FILE object lock.
    FileObjectLock(MutPtr<FILE>),
}

impl std::fmt::Display for ThreadBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThreadBlock::NotBlocked => write!(f, "Running"),
            ThreadBlock::Sleeping(wake_time) => {
                let remaining = wake_time.checked_duration_since(Instant::now());
                match remaining {
                    Some(dur) => write!(f, "Sleeping for {:.3}s", dur.as_secs_f32()),
                    None => write!(f, "Waking"),
                }
            }
            ThreadBlock::Mutex(ptr) => write!(f, "Blocked on mutex {ptr:?}"),
            ThreadBlock::Semaphore(ptr) => write!(f, "Blocked on semaphore {ptr:?}"),
            ThreadBlock::Condition(ptr, _) => write!(f, "Blocked on condition {ptr:?}"),
            // tid adds 1 to match gdb's thread numbers
            ThreadBlock::Joining(tid, _) => write!(f, "Joining on thread {}", tid + 1),
            ThreadBlock::Suspended(count, old) => {
                write!(f, "Suspended (count {}, previously {})", count, old)
            }
            ThreadBlock::FileObjectLock(ptr) => write!(f, "Waiting for file to unlock {ptr:?}"),
            // Unlikely to be seen
            ThreadBlock::WaitingForDebugger(_) => write!(f, "Waiting for debugger"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThreadState {
    /// The thread is currently running (but may be blocked by a [ThreadBlock])
    Running,
    /// The thread is being stepped by the gdb server.
    Stepping,
    /// The thread is paused by the gdb server, typically because another
    /// thread is stepping and client has asked for other threads not to run.
    Paused,
    /// The thread has died.
    Dead,
}

struct BinaryDependencyNode {
    name: String,
    dependencies: Vec<String>,
}

/// Topologically sorts the binary dylibs using Kahn's algorithm
/// and returns the sorted list of indices
fn generate_binary_load_order(graph: &[BinaryDependencyNode]) -> Result<Vec<usize>, String> {
    let node_to_index: HashMap<_, _> = graph
        .iter()
        .enumerate()
        .map(|(idx, node)| (node.name.as_str(), idx))
        .collect();

    let mut node_dependents = HashMap::new();
    let mut node_in_degrees: HashMap<_, _> = node_to_index.values().map(|&idx| (idx, 0)).collect();

    for node in graph {
        let &bin_index = node_to_index
            .get(node.name.as_str())
            .ok_or_else(|| format!("Failed to find {:?} name mapping", node.name))?;

        // Bin names dont include prefix while dynamic lib paths do
        for dependency in node
            .dependencies
            .iter()
            .map(|path| path.strip_prefix("/usr/lib/").unwrap_or(path.as_str()))
        {
            // Ignore dependencies that are not included in packaged dylibs
            let Some(&dylib_index) = node_to_index.get(dependency) else {
                continue;
            };
            node_dependents
                .entry(dylib_index)
                .or_insert_with(Vec::new)
                .push(bin_index);

            node_in_degrees
                .entry(bin_index)
                .and_modify(|in_degree| *in_degree += 1);
        }
    }

    let mut leaf_nodes: VecDeque<_> = node_in_degrees
        .iter()
        .filter(|(_, &in_degree)| in_degree == 0)
        .map(|(&node, _)| node)
        .collect();

    let mut sorted_indices = Vec::new();

    while let Some(node) = leaf_nodes.pop_front() {
        sorted_indices.push(node);

        let Some(dependents) = node_dependents.get(&node) else {
            continue;
        };

        for &dependant in dependents {
            let Some(in_degree) = node_in_degrees.get_mut(&dependant) else {
                continue;
            };
            *in_degree -= 1;

            if *in_degree == 0 {
                leaf_nodes.push_back(dependant);
            }
        }
    }

    if let Some((&index, _)) = node_in_degrees.iter().find(|(_, &in_degree)| in_degree > 0) {
        return Err(format!(
            "Failed to sort nodes, cycle with {:?}",
            graph.get(index).unwrap().name
        ));
    }
    log!(
        "Found sorted order {:?}",
        sorted_indices
            .iter()
            .map(|&index| graph.get(index).unwrap().name.as_str())
            .collect::<Vec<_>>()
    );

    Ok(sorted_indices)
}

/// Enforces the one (real) Environment limit. See
/// [Environment::with_yielder] for why this is needed.
static ENVIRONMENT_INSTANCE_EXISTS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Some code accesses thread-specific data without asking the system where it
/// is. This is enough for all slots.
const THREAD_BLOCK_SIZE: GuestUSize = 1024 * 8;

/// Some libraries of iOS are open source, so there can be a real copy of them.
/// Returns where it is among those.
fn open_source_library(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let is_system = path.starts_with("/usr/lib/");
    let file = match name {
        "libz.dylib" | "libz.1.dylib" if is_system => "libz.1.dylib".to_string(),
        _ if is_system && name.starts_with("libz.1.") => "libz.1.dylib".to_string(),
        _ if is_system && name.starts_with("libbz2.") => "libbz2.1.0.dylib".to_string(),
        "libsqlite3.dylib" | "libsqlite3.0.dylib" if is_system => "libsqlite3.dylib".to_string(),
        "libxml2.dylib" | "libxml2.2.dylib" if is_system => "libxml2.2.dylib".to_string(),
        "libc++.1.dylib" | "libc++abi.dylib" | "libunwind.dylib" => "libc++.1.dylib".to_string(),
        // Not a library that the open-source Swift has, just enough for apps
        // that use it for launching.
        "SwiftUI" if path.starts_with("/System/") => "swift/libswiftSwiftUI.dylib".to_string(),
        _ if name.starts_with("libswift") => format!("swift/{name}"),
        _ => return None,
    };
    let path = format!("{}/{file}", crate::paths::LIBRARIES_64_DIR);
    crate::paths::ResourceFile::open(&path).ok().map(|_| path)
}

fn read_resource(path: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let mut file = crate::paths::ResourceFile::open(path).ok()?;
    file.get().read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Load a 64-bit app and all the libraries that come with it.
fn load_64bit_app(
    bundle: &bundle::Bundle,
    fs: &fs::Fs,
    mem: &mut mem::Mem,
    executable_bytes: &[u8],
    ignored_libraries: &[String],
) -> Result<(mach_o::MachO, Vec<mach_o::MachO>), String> {
    // Apple's page size for 64-bit apps
    const PAGE_SIZE_64: u32 = 16 * 1024;
    // Leaving some space for a null segment, so that null pointers can be
    // detected.
    let mut next_addr = PAGE_SIZE_64 * 4;
    mem.set_null_segment_size(next_addr);

    let executable_path = bundle.executable_path();
    let executable_dir = executable_path.parent().unwrap().as_str().to_string();
    let mut load = |bytes: &[u8], path: &str| {
        let name = path.rsplit('/').next().unwrap();
        let mut res = crate::mach_o64::load(bytes, mem, name.to_string(), next_addr)?;
        res.info64.as_mut().unwrap().path = path.to_string();
        next_addr = res.last_segment_end.next_multiple_of(PAGE_SIZE_64) + PAGE_SIZE_64;
        Ok::<_, &'static str>(res)
    };
    let executable = load(executable_bytes, executable_path.as_str())
        .map_err(|e| format!("Could not load executable: {e}"))?;
    let support = load(crate::modern::support::LIBRARY, "/usr/lib/libipain.dylib")
        .map_err(|e| format!("Could not load support library: {e}"))?;

    // Apps can load their own libraries later. Finding a place for them in
    // memory at that point would be difficult, so this is done right away, but
    // their code only runs once the app asks for them.
    let mut embedded = Vec::new();
    let frameworks = format!("{executable_dir}/Frameworks");
    if let Ok(names) = fs.enumerate(fs::GuestPath::new(&frameworks)) {
        for name in names {
            let path = match name.strip_suffix(".framework") {
                Some(library) => format!("{frameworks}/{name}/{library}"),
                None if name.ends_with(".dylib") => format!("{frameworks}/{name}"),
                None => continue,
            };
            if fs.is_file(fs::GuestPath::new(&path)) {
                embedded.push(path);
            }
        }
    }
    embedded.sort();

    let mut dylibs: Vec<mach_o::MachO> = Vec::new();
    // Exceptions need this one, also those of apps that don't use C++. On iOS,
    // the Objective-C runtime depends on it.
    let mut queue: Vec<String> = vec!["/usr/lib/libc++.1.dylib".to_string()];
    queue.extend(executable.dynamic_libraries.iter().cloned());
    let mut seen = HashSet::new();
    let mut deferred = false;
    loop {
        let Some(path) = queue.pop().or_else(|| {
            deferred = true;
            embedded.pop()
        }) else {
            break;
        };
        let file_name = path.rsplit('/').next().unwrap();
        if ignored_libraries.iter().any(|ignored| ignored == file_name) {
            if seen.insert(path.clone()) {
                log!("Leaving out library {:?}, see --ignore-library.", path);
            }
            continue;
        }
        let relative = ["@rpath/", "@executable_path/", "@loader_path/"]
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix));
        let candidates = relative.map_or(vec![path.clone()], |path| {
            vec![
                format!("{executable_dir}/Frameworks/{path}"),
                format!("{executable_dir}/{path}"),
            ]
        });
        let found = candidates
            .into_iter()
            .find(|path| fs.is_file(fs::GuestPath::new(path)));
        // The same library can be in the app too, and there must only be one.
        let open_source = open_source_library(&path);
        if !seen.insert(
            open_source
                .clone()
                .or(found.clone())
                .unwrap_or(path.clone()),
        ) {
            continue;
        }
        let (found, bytes) = if let Some(bytes) = open_source.and_then(|p| read_resource(&p)) {
            (path.clone(), bytes)
        } else if crate::dyld::DYLIB_LIST
            .iter()
            .any(|d| d.path == path || d.aliases.contains(&path.as_str()))
        {
            continue;
        } else if let Some(found) = found {
            let Ok(bytes) = fs.read(fs::GuestPath::new(&found)) else {
                log!("Warning: could not read library {:?}", found);
                continue;
            };
            (found, bytes)
        } else {
            log!("Warning: app depends on missing library {:?}", path);
            continue;
        };
        // The app might not need everything in it. If it does, that will be
        // clear later.
        let mut dylib = match load(&bytes, &found) {
            Ok(dylib) => dylib,
            Err(e) => {
                log!("Warning: could not load library {:?}: {}", path, e);
                continue;
            }
        };
        dylib.info64.as_mut().unwrap().deferred = deferred;
        queue.extend(dylib.dynamic_libraries.iter().cloned());
        dylibs.push(dylib);
    }
    dylibs.push(support);
    Ok((executable, dylibs))
}

impl Environment {
    /// Loads the binary and sets up the emulator.
    pub fn new(
        bundle: bundle::Bundle,
        fs: fs::Fs,
        mut options: options::Options,
        app_args: Vec<String>,
    ) -> Result<Environment, String> {
        let startup_time = Instant::now();

        // Enforces the one (real) Environment limit. See `with_yielder` for
        // why this is needed.
        if ENVIRONMENT_INSTANCE_EXISTS.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err("Only one (real) Environment can exist at a time!".to_string());
        }

        // Certain apps need to launch in a non-portrait orientation, and this
        // should be handled before creating the window because handling of
        // window rotation after-the-fact is somewhat glitchy.
        // This also ensures the splash screen is correctly oriented.
        if options.initial_orientation == window::DeviceOrientation::Portrait {
            // Modern apps usually support every orientation. Start upright then.
            let orientations = bundle.supported_interface_orientations();
            let prefers_portrait = orientations.contains(&"UIInterfaceOrientationPortrait")
                && crate::modern::minimum_ios_version(&bundle) >= 5;
            if let Some(&non_portrait_orientation) = orientations
                .iter()
                .find(|&&o| o != "UIInterfaceOrientationPortrait" && !prefers_portrait)
            {
                // TODO: Overwriting the options might not be ideal; do we need
                //       to distinguish this kind of orientation change from
                //       others?
                options.initial_orientation = match non_portrait_orientation {
                    // UIInterfaceOrientation values are flipped relative to
                    // (UI)DeviceOrientation values (content has to rotate in
                    // the opposite direction to how the device rotates).
                    "UIInterfaceOrientationPortraitUpsideDown" => {
                        window::DeviceOrientation::PortraitUpsideDown
                    }
                    "UIInterfaceOrientationLandscapeLeft" => {
                        window::DeviceOrientation::LandscapeRight
                    }
                    "UIInterfaceOrientationLandscapeRight" => {
                        window::DeviceOrientation::LandscapeLeft
                    }
                    // This appears to be an older way set the orientation.
                    // From testing, it seems to correspond to left.
                    "UIInterfaceOrientationLandscape" => window::DeviceOrientation::LandscapeLeft,
                    other => unimplemented!("Unsupported startup orientation: {:?}", other),
                };
                log!("App needs non-portrait user interface orientation {:?}, applying device orientation {:?}.", non_portrait_orientation, options.initial_orientation);
            }
        }

        let device_family_override = options.device_family;
        let device_family_array = bundle.device_family_array();
        let device_family = match device_family_array.len() {
            // iPhone only or iPad only
            1 => {
                let only_supported = device_family_array[0];
                if let Some(dfo) = device_family_override {
                    if dfo != only_supported {
                        log!("Warning: User-defined {:?} device family override is not supported by the app! ignoring", dfo);
                    }
                }
                only_supported
            }
            // iPhone and iPad
            2 => {
                if let Some(dfo) = device_family_override {
                    dfo
                } else {
                    assert!(device_family_array.contains(&DeviceFamily::iPhone));
                    DeviceFamily::iPhone
                }
            }
            // The list is empty, or something is wrong with it
            _ => device_family_override.unwrap_or(DeviceFamily::iPhone),
        };
        // "iPhone" really means any iPhone. Newer apps expect bigger screens.
        let device_family = match (
            device_family,
            crate::modern::minimum_ios_version(&bundle),
        ) {
            // The oldest version that apps for the iPhone 8 usually support
            (DeviceFamily::iPhone, 9..) => DeviceFamily::iPhone8,
            (DeviceFamily::iPhone, 7..) => DeviceFamily::iPhone5,
            _ => device_family,
        };
        log!("{:?} device family is chosen.", device_family);
        options.device_family = Some(device_family);

        let window = if options.headless {
            None
        } else {
            let icon = bundle.load_icon(&fs);
            if let Err(ref e) = icon {
                log!("Warning: {}", e);
            }

            let launch_image_path = bundle.launch_image_path();
            let launch_image = if fs.is_file(&launch_image_path) {
                let res = fs
                    .read(launch_image_path)
                    .map_err(|_| "Could not read launch image file".to_string())
                    .and_then(|bytes| {
                        image::Image::from_bytes(&bytes)
                            .map_err(|e| format!("Could not parse launch image: {e}"))
                    });
                if let Err(ref e) = res {
                    log!("Warning: {}", e);
                };
                res.ok()
            } else {
                None
            };

            Some(Box::new(window::Window::new(
                bundle.display_name(),
                icon.ok(),
                launch_image,
                &options,
            )))
        };
        if let Some(window) = &window {
            (options.scale_hack, options.native_scale) = window.scale();
        }

        let mut mem = mem::Mem::new();

        let is_spore = bundle.bundle_identifier().starts_with("com.ea.spore");
        let is_critter_crunch = bundle
            .bundle_identifier()
            .starts_with("com.capybaragames.CritterCrunch")
            || bundle
                .bundle_identifier()
                .starts_with("com.go.starwave.CritterCrunch");
        // We always reset this flag depending on which game is launched.
        mem.zero_memory_on_free = !is_spore && !is_critter_crunch;
        if is_spore {
            log!("Applying game-specific hack for Spore Origins: zeroing memory on alloc instead of free.");
        }
        if is_critter_crunch {
            // Without this hack, every time a critter 'explodes',
            // the game crashes with a null page access error.
            log!("Applying game-specific hack for Critter Crunch: zeroing memory on alloc instead of free.");
        }
        let executable_bytes = fs
            .read(bundle.executable_path())
            .map_err(|_| "Could not read executable file".to_string())?;
        let architectures = crate::mach_o64::architectures(&executable_bytes);
        // If there are both, use the one with better support for that version of
        // iOS.
        let minimum_os: u32 = bundle
            .minimum_os_version()
            .and_then(|version| version.split('.').next()?.parse().ok())
            .unwrap_or(0);
        let prefer_64bit = options.prefer_64bit.unwrap_or(minimum_os >= 5);
        let use_64bit = architectures.arm64 && (!architectures.arm32 || prefer_64bit);
        crate::abi64::set_64bit(use_64bit);
        let (executable, mut dylibs) = if use_64bit {
            load_64bit_app(
                &bundle,
                &fs,
                &mut mem,
                &executable_bytes,
                &options.ignored_libraries,
            )?
        } else {
        let executable = mach_o::MachO::load_from_file(
            bundle.executable_path(),
            &fs,
            &mut mem,
            /* slide: */ 0,
        )
        .map_err(|e| format!("Could not load executable: {e}"))?;

        let mut dylibs = Vec::new();
        for dylib in &executable.dynamic_libraries {
            // There are some Free Software libraries bundled with touchHLE and
            // exposed via the guest file system (see Fs::new()).
            let dylib_path = fs::GuestPath::new(dylib);
            if fs.is_file(dylib_path) {
                // We use hardcoded slide values for libgcc and libstdc++
                // based on base addresses of those dylibs prior to iOS 3.1
                // TODO: implement some kind of ASLR instead of hardcoding
                assert!(dylib_path.as_str().starts_with("/usr/lib/"));
                let name = dylib_path.file_name().unwrap();
                let dylib_slide = match name {
                    "libstdc++.6.dylib" | "libstdc++.6.0.9.dylib" => 0x3748a000,
                    "libgcc_s.1.dylib" => 0x30000000,
                    "libz.1.dylib" | "libz.1.2.3.dylib" | "libz.dylib" | "libz.1.1.3.dylib" => {
                        // We build `libz` from sources with our OSS toolchain,
                        // the base address is already set and sliding is not
                        // needed.
                        0
                    }
                    "libsqlite3.dylib" | "libsqlite3.0.dylib" => {
                        // We build `libsqlite3` from sources with our OSS
                        // toolchain, the base address is already set and
                        // sliding is not needed.
                        0
                    }
                    "libxml2.2.dylib" | "libxml2.dylib" | "libxml2.2.7.8.dylib" => {
                        // We build `libxml2` from sources with our OSS
                        // toolchain, the base address is already set and
                        // sliding is not needed.
                        0
                    }
                    _ => unimplemented!("Unknown binary slide for {}", name),
                };
                let dylib = mach_o::MachO::load_from_file(
                    fs::GuestPath::new(dylib),
                    &fs,
                    &mut mem,
                    dylib_slide,
                )
                .map_err(|e| format!("Could not load bundled dylib: {e}"))?;
                dylibs.push(dylib);
            // Otherwise, look for it in our host implementations.
            } else if !crate::dyld::DYLIB_LIST
                .iter()
                .any(|d| d.path == dylib || d.aliases.contains(&dylib.as_str()))
            {
                log!(
                    "Warning: app binary depends on unimplemented or missing dylib \"{}\"",
                    dylib
                );
            }
        }
        (executable, dylibs)
        };
        dylibs.retain(|dylib| dylib.name != executable.name);

        let entry_point_addr = executable
            .entry_point_pc
            .ok_or_else(|| {
                "Mach-O file does not specify an entry point PC, perhaps it is not an executable?"
                    .to_string()
            })
            .unwrap();
        let entry_point_addr = abi::GuestFunction::from_addr_with_thumb_bit(entry_point_addr);

        log_dbg!("Address of start function: {:?}", entry_point_addr);

        let mut bins = dylibs;
        bins.insert(0, executable);

        let mut objc = objc::ObjC::new();

        let mut dyld = dyld::Dyld::new();
        dyld.do_initial_linking(&bins, &mut mem, &mut objc);

        let cpu = cpu::Cpu::new(match options.direct_memory_access {
            true => Some(&mut mem),
            false => None,
        });

        let main_thread_init_routine = Coroutine::new(move |yielder, mut env: Environment| {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                env.with_yielder(yielder, move |env| {
                    echo!("CPU emulation begins now.");
                    // Some apps use the stack inside the static initializer.
                    // While properly behaving apps should be fine, some app
                    // will try to poke the top of the stack, so we'll give
                    // it some room.
                    env.cpu.regs_mut()[Cpu::SP] = 0xFFFFF000;

                    if !crate::abi64::is_64bit() {
                        env.run_all_load_methods();
                    }

                    // Static initializers for libraries must be run before
                    // the initializer in the app binary.
                    if crate::abi64::is_64bit() {
                        let block = env.mem.calloc(THREAD_BLOCK_SIZE);
                        env.cpu.set_thread_block(block.to_bits());
                        crate::modern::constants::register_constant_objects(env);
                    }

                    let mut order = env.get_sorted_bin_indices().unwrap();
                    // Everything else in 64-bit apps relies on these two.
                    order.sort_by_key(|&i| match env.bins[i].name.as_str() {
                        "libipain.dylib" => 0,
                        "libc++.1.dylib" => 1,
                        _ => 2,
                    });
                    for bin_idx in order {
                        env.run_load_methods(bin_idx);
                        env.run_static_initializers(bin_idx);
                    }

                    {
                        let bin_path = env.bundle.executable_path();

                        let envp_list: Vec<String> = env
                            .env_vars
                            .clone()
                            .iter_mut()
                            .map(|tuple| {
                                [
                                    std::str::from_utf8(tuple.0).unwrap(),
                                    "=",
                                    env.mem.cstr_at_utf8(*tuple.1).unwrap(),
                                ]
                                .concat()
                            })
                            .collect();
                        let envp_ref_list: Vec<&str> =
                            envp_list.iter().map(|keyvalue| keyvalue.as_str()).collect();

                        let bin_path_apple_key = format!("executable_path={}", bin_path.as_str());

                        let args = env.app_args.clone();
                        let argv = Vec::from_iter(
                            std::iter::once(bin_path.as_str())
                                .chain(args.iter().map(|s| s.as_str())),
                        );
                        let envp = envp_ref_list.as_slice();
                        let apple = &[bin_path_apple_key.as_str()];
                        stack::prep_stack_for_start(&mut env.mem, &mut env.cpu, &argv, envp, apple);
                    }

                    if crate::abi64::is_64bit() {
                        // Unlike on 32-bit iOS, it's up to the dynamic linker
                        // to call `exit`.
                        type MainArgs = (i32, mem::ConstVoidPtr, mem::ConstVoidPtr, mem::ConstVoidPtr);
                        let args: MainArgs = stack::main_arguments_64(env);
                        let status: i32 = entry_point_addr.call_from_host(env, args);
                        crate::libc::stdlib::exit(env, status);
                    }

                    // Manually call here, since running call_from_host pushes
                    // a stack frame and disrupts abi for _start.
                    env.cpu
                        .branch_with_link(entry_point_addr, env.dyld.thread_exit_routine());
                    env.run_call();

                    panic!("Main function exited unexpectedly!");
                })
            }));
            if let Err(e) = res {
                let panic_cell = env.panic_cell.clone();
                panic_cell.set(Some(env));
                std::panic::resume_unwind(e);
            }
            env
        });
        let main_thread = Thread {
            state: ThreadState::Running,
            blocked_by: ThreadBlock::NotBlocked,
            return_value: None,
            guest_context: None,
            host_context: Some(main_thread_init_routine),
            stack: Some(mem::Mem::MAIN_THREAD_STACK_LOW_END..=0u32.wrapping_sub(1)),
            framework_state: Default::default(),
        };

        let mut native_code = Default::default();
        for bin in &bins {
            if let Some(info) = &bin.info64 {
                crate::native_code::install(&mut native_code, &mut mem, &info.function_starts);
            }
        }

        let mut env = Environment {
            startup_time,
            app_args,
            bundle: NullableBox::new(bundle),
            fs: NullableBox::new(fs),
            window,
            openal_manager: NullableBox::new(OpenALManager::new()?),
            mem: NullableBox::new(mem),
            code_end: bins.iter().map(|bin| bin.last_segment_end).max().unwrap_or(0),
            native_code,
            bins,
            objc: NullableBox::new(objc),
            dyld: NullableBox::new(dyld),
            cpu: NullableBox::new(cpu),
            current_thread: 0,
            threads: vec![main_thread],
            libc_state: Default::default(),
            mutex_state: Default::default(),
            framework_state: Default::default(),
            options: NullableBox::new(options),
            gdb_server: None,
            env_vars: Default::default(),
            dump_file: None,
            yielder: std::ptr::null(),
            remaining_ticks: None,
            panic_cell: Rc::new(Cell::new(None)),
            app_crashed: false,
        };

        if env.options.dumping_options.any() {
            env.dump_file =
                Some(std::fs::File::create(&env.options.dumping_file).map_err(|e| e.to_string())?);
        }

        env.set_up_initial_env_vars();
        dyld::Dyld::do_late_linking(&mut env);

        env.cpu.set_cpsr(cpu::Cpu::CPSR_USER_MODE);

        if let Some(addrs) = env.options.gdb_listen_addrs.take() {
            let listener = TcpListener::bind(addrs.as_slice())
                .map_err(|e| format!("Could not bind to {addrs:?}: {e}"))?;
            echo!(
                "Waiting for debugger connection on {}...",
                addrs
                    .into_iter()
                    .map(|a| format!("{a}"))
                    .collect::<Vec<String>>()
                    .join(", ")
            );
            let (client, client_addr) = listener
                .accept()
                .map_err(|e| format!("Could not accept connection: {e}"))?;
            echo!("Debugger client connected on {}.", client_addr);
            env.gdb_server = Some(Box::new(gdb::GdbServer::new(client)));
        }

        if env.options.dumping_options.linking_info {
            let file = env.dump_file.as_mut().unwrap();
            env.objc.dump_classes(file).unwrap();
            env.dyld.dump_lazy_symbols(&env.bins, file).unwrap();
            env.objc
                .dump_selectors(&env.bins[0], &env.mem, file)
                .unwrap();
        }

        env.cpu.branch(entry_point_addr);
        Ok(env)
    }

    /// Call the `+load` methods of a library in a 64-bit app. This happens when
    /// everything that it depends on has been initialized.
    fn run_load_methods(&mut self, bin_idx: usize) {
        let bin = &self.bins[bin_idx];
        let Some(info) = &bin.info64 else {
            return;
        };
        if info.deferred {
            return;
        }
        let range = info.load_addr..bin.last_segment_end;
        let (mut methods, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.objc.load_methods)
            .into_iter()
            .partition(|method| range.contains(&method.function.addr_without_thumb_bit()));
        self.objc.load_methods = others;
        // Superclasses come first, and categories last.
        methods.sort_by_key(|method| {
            let mut depth = 0;
            let mut class = method.class;
            while !method.is_category
                && class != objc::nil
                && !self.objc.is_unimplemented_class(class)
                && !self.objc.is_fake_class(class)
            {
                class = self.objc.get_superclass(class);
                depth += 1;
            }
            (method.is_category, depth)
        });
        let load_sel = self
            .objc
            .register_host_selector("load".to_string(), &mut self.mem);
        for method in methods {
            () = method
                .function
                .call_from_host(self, (method.class, load_sel));
        }
    }

    fn run_all_load_methods(&mut self) {
        // Call `+load` method on classes where it's defined.
        // TODO: `+load` methods from our image should take priority
        // over frameworks ones.
        // TODO: a category `+load` method should be called after
        // the class's own +load method.
        // Note: `+load` is sent without triggering `+initialize`,
        // matching the runtime's guarantee that `+load` runs first.
        let mut to_be_loaded = Vec::new();
        let mut processed = HashSet::new();
        let load_sel: objc::SEL = self
            .objc
            .register_host_selector("load".to_string(), &mut self.mem);
        for (class_name, &class) in self.objc.all_classes() {
            if processed.contains(&class) {
                continue;
            }
            if self.objc.is_unimplemented_class(class) || self.objc.is_fake_class(class) {
                continue;
            }
            if self.bins.iter().any(|bin| {
                bin.info64.as_ref().is_some_and(|info| {
                    info.deferred
                        && (info.load_addr..bin.last_segment_end)
                            .contains(&class.to_bits())
                })
            }) {
                continue;
            }
            if self
                .objc
                .object_has_uninherited_method(&self.mem, class, load_sel)
            {
                log_dbg!("Calling +load on inheritance chain of {} class", class_name);
                let mut inherited = Vec::new();
                let mut curr_class = class;
                while curr_class != objc::nil
                    && !self.objc.is_unimplemented_class(curr_class)
                    && !self.objc.is_fake_class(curr_class)
                {
                    if !processed.contains(&curr_class)
                        && self.objc.object_has_uninherited_method(
                            &self.mem, curr_class, load_sel,
                        )
                    {
                        inherited.push(curr_class);
                        processed.insert(curr_class);
                    }
                    curr_class = self.objc.get_superclass(curr_class);
                }
                to_be_loaded.extend(inherited.into_iter().rev());
            }
        }
        for &class in &to_be_loaded {
            () = objc::msg_send_no_initialize(self, (class, load_sel));
        }
    }

    fn run_static_initializers(&mut self, bin_idx: usize) {
        let Some(bin) = self.bins.get(bin_idx) else {
            return;
        };
        if let Some(info64) = &bin.info64 {
            if info64.deferred {
                return;
            }
            for addr in info64.initializers.clone() {
                let func = GuestFunction::from_addr_with_thumb_bit(addr);
                () = func.call_from_host(self, ());
            }
        }
        let bin = &self.bins[bin_idx];
        let Some(section) = bin.get_section(mach_o::SectionType::ModInitFuncPointers) else {
            return;
        };
        log_dbg!("Calling static initializers for {:?}", bin.name);
        let entry_size = crate::abi64::ptr_size();
        assert!(section.size % entry_size == 0);
        let base: mem::ConstPtr<abi::GuestFunction> = mem::Ptr::from_bits(section.addr);
        let count = section.size / entry_size;
        for i in 0..count {
            let func = self.mem.read(base + i);
            log_dbg!(
                "Calling static initializer at {:?} from {:?}",
                func,
                (base + i)
            );
            () = func.call_from_host(self, ());
        }
        log_dbg!("Static initialization done");
    }

    /// Start using a library that's part of a 64-bit app. Returns its address.
    pub fn load_embedded_library(&mut self, path: &str) -> Option<u32> {
        // There may be relative parts in the path, so only compare the end.
        let name = path.rsplit('/').next().unwrap();
        let idx = self.bins.iter().position(|bin| {
            bin.info64
                .as_ref()
                .is_some_and(|info| info.path == path || info.path.rsplit('/').next() == Some(name))
        })?;
        let info = self.bins[idx].info64.as_mut().unwrap();
        let load_addr = info.load_addr;
        if !std::mem::take(&mut info.deferred) {
            return Some(load_addr);
        }
        log!("App loads its library {:?}.", self.bins[idx].name);
        for path in self.bins[idx].dynamic_libraries.clone() {
            self.load_embedded_library(&path);
        }
        self.run_load_methods(idx);
        self.run_static_initializers(idx);
        Some(load_addr)
    }

    /// Create a new Environment to swap with.
    ///
    /// SAFETY: You must *NEVER, IN ANY CIRCUMSTANCE* dereference any fields or
    /// call any methods on the environment. This means that you must *NEVER,
    /// IN ANY CIRCUMSTANCE* leak this to safe code. You *MUST* make sure this
    /// includes panic safety - do not allow a panic to accidentally smuggle
    /// out this environment to safe code!
    ///
    /// Admittedly, even if this is leaked, it's very unlikely it would lead to
    /// any real problems, just a null pointer deref.
    unsafe fn new_fake() -> Self {
        Self {
            app_args: Vec::new(),
            startup_time: Instant::now(),
            bundle: NullableBox::null(),
            fs: NullableBox::null(),
            window: None,
            openal_manager: NullableBox::null(),
            mem: NullableBox::null(),
            bins: Vec::new(),
            code_end: 0,
            native_code: Default::default(),
            objc: NullableBox::null(),
            dyld: NullableBox::null(),
            cpu: NullableBox::null(),
            current_thread: 0,
            threads: Vec::new(),
            libc_state: NullableBox::null(),
            framework_state: NullableBox::null(),
            mutex_state: NullableBox::null(),
            options: NullableBox::null(),
            gdb_server: None,
            env_vars: HashMap::new(),
            dump_file: None,
            yielder: std::ptr::null(),
            remaining_ticks: None,
            panic_cell: Rc::new(Cell::new(None)),
            app_crashed: false,
        }
    }

    /// Add a [corosensei::Yielder] so that it can be used by the passed
    /// Environment in the passed function. This exists to avoid
    /// reannotating all code with an additional lifetime on every use of
    /// Environment.
    ///
    /// The design _would_ be unsound if it wasn't for the one real
    /// Environment limit.
    ///
    /// Theoretically (even if this is extremely unlikely), this could
    /// happen:
    ///      - New thread(coroutine) is created and calls [Self::with_yielder]
    ///      - Coroutine swaps the provided env with another env.
    ///      - Coroutine moves the env to the executor.
    ///      - Coroutine ends (and ends the yielder).
    ///      - Executor uses yielder - oh no, UAF!
    ///  (While this is pretty theoretical, prudent readers will in fact
    ///  notice this is the exact same way we share Environments across
    ///  threads anyways! - just with [Self::new_fake] instead of a "real"
    ///  Environment.)
    ///
    ///  There is however, (seemingly) no way to (safely) move out behind a
    ///  &mut T without another T to replace it - so it is safe as long there
    ///  is only ever one Environment exposed to safe code (this is part of
    ///  the [Self::new_fake] safety requirements).
    pub fn with_yielder<F, T>(&mut self, yielder: &Yielder<Environment, Environment>, block: F) -> T
    where
        F: FnOnce(&mut Environment) -> T + 'static,
        T: 'static,
    {
        assert!(self.yielder.is_null());
        self.yielder = yielder;
        // We need to ensure panic safety here, so make sure to reset the
        // yielder if the inner function panics.
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| block(self)));
        self.yielder = std::ptr::null();
        match res {
            Ok(ret) => ret,
            Err(e) => {
                std::panic::resume_unwind(e);
            }
        }
    }

    /// Get a shared reference to the window. Panics if touchHLE is running in
    /// headless mode.
    pub fn window(&self) -> &window::Window {
        self.window.as_ref().expect(
            "Tried to do something that needs a window, but iPain is running in headless mode!",
        )
    }

    /// Get a mutable reference to the window. Panics if touchHLE is running
    /// in headless mode.
    pub fn window_mut(&mut self) -> &mut window::Window {
        self.window.as_mut().expect(
            "Tried to do something that needs a window, but iPain is running in headless mode!",
        )
    }

    pub fn stack_for_longjmp(&self, mut lr: u32, fp: u32) -> Vec<u32> {
        let stack_range = self.threads[self.current_thread].stack.clone().unwrap();
        let mut frames = Vec::new();
        let mut fp: mem::ConstPtr<u8> = mem::Ptr::from_bits(fp);
        let return_to_host_routine_addr = self.dyld.return_to_host_routine().addr_with_thumb_bit();
        while stack_range.contains(&fp.to_bits()) && lr != return_to_host_routine_addr {
            frames.push(lr);
            lr = self.mem.read((fp + crate::abi64::ptr_size()).cast());
            fp = self.mem.read(fp.cast());
        }
        frames
    }

    fn dump_all_regs(&self) {
        echo_no_panic!(
            "Dumping registers for current thread (#{})",
            self.current_thread
        );
        self.cpu.dump_regs();
        for (tid, thread) in self.threads.iter().enumerate() {
            if thread.is_alive() && tid != self.current_thread {
                echo_no_panic!(
                    "Dumping registers for thread #{} (blocked by {:?})",
                    tid,
                    thread.blocked_by
                );
                let Some(ctx) = thread.guest_context.as_ref() else {
                    echo_no_panic!("Could not get registers for thread {}!", tid);
                    return;
                };
                cpu::Cpu::echo_regs(&ctx.regs);
            }
        }
    }

    fn stack_trace_current(&self) {
        if self.current_thread == 0 {
            echo_no_panic!("Attempting to produce stack trace for main thread:");
        } else {
            echo_no_panic!(
                "Attempting to produce stack trace for thread {}:",
                self.current_thread
            );
        }
        self.stack_trace_for_thread(self.current_thread);
    }

    fn stack_trace_all(&self) {
        echo_no_panic!(
            "Attempting to produce stack trace for current thread (#{}):",
            self.current_thread
        );
        self.stack_trace_for_thread(self.current_thread);
        for tid in 0..self.threads.len() {
            if self.threads[tid].is_alive() && tid != self.current_thread {
                echo_no_panic!("Attempting to produce stack trace for thread #{}:", tid);
                self.stack_trace_for_thread(tid);
            }
        }
    }

    fn stack_trace_for_thread(&self, tid: usize) {
        if tid >= self.threads.len() {
            echo_no_panic!(
                "Thread {} is too large ({} threads exist)!",
                tid,
                self.threads.len()
            );
        }
        let Some(stack_range) = self.threads[tid].stack.clone() else {
            echo_no_panic!("Failed to get stack trace!");
            return;
        };
        let (regs, cpsr) = if self.current_thread == tid {
            // Current thread is not stored in context since it is used by cpu,
            // get it from cpu.
            (*self.cpu.regs(), self.cpu.cpsr())
        } else {
            let Some(ctx) = self.threads[tid].guest_context.as_ref() else {
                echo_no_panic!("Failed to get registers for thread {}!", tid);
                return;
            };
            (ctx.regs, ctx.cpsr)
        };
        let pc_nothumb = regs[cpu::Cpu::PC];
        let thumb = (cpsr & cpu::Cpu::CPSR_THUMB) == cpu::Cpu::CPSR_THUMB;
        let pc = GuestFunction::from_addr_and_thumb_flag(pc_nothumb, thumb);
        echo_no_panic!(" 0. {:#x} (PC)", pc.addr_with_thumb_bit());
        let mut lr = regs[cpu::Cpu::LR];
        let return_to_host_routine_addr = self.dyld.return_to_host_routine().addr_with_thumb_bit();
        let thread_exit_routine_addr = self.dyld.thread_exit_routine().addr_with_thumb_bit();
        if lr == return_to_host_routine_addr {
            echo_no_panic!(" 1. [host function] (LR)");
        } else if lr == thread_exit_routine_addr {
            echo_no_panic!(" 1. [thread exit] (LR)");
            return;
        } else {
            echo_no_panic!(" 1. {:#x} (LR)", lr);
        }
        let mut i = 2;
        let mut fp: mem::ConstPtr<u8> = mem::Ptr::from_bits(regs[abi::FRAME_POINTER]);
        loop {
            if !stack_range.contains(&fp.to_bits()) {
                echo_no_panic!("Next FP ({:?}) is outside the stack.", fp);
                break;
            }
            lr = self.mem.read((fp + crate::abi64::ptr_size()).cast());
            fp = self.mem.read(fp.cast());
            if lr == return_to_host_routine_addr {
                echo_no_panic!("{:2}. [host function]", i);
            } else if lr == thread_exit_routine_addr {
                echo_no_panic!("{:2}. [thread exit]", i);
                return;
            } else {
                echo_no_panic!("{:2}. {:#x}", i, lr);
            }
            i += 1;
        }
    }

    /// Create a new thread and return its ID. The `start_routine` and
    /// `user_data` arguments have the same meaning as the last two arguments to
    /// `pthread_create`.
    pub fn new_thread(
        &mut self,
        start_routine: abi::GuestFunction,
        user_data: mem::MutVoidPtr,
        stack_size: GuestUSize,
    ) -> ThreadId {
        let stack_alloc = self.mem.alloc(stack_size);
        // 64-bit code requires the stack pointer to be a multiple of 16.
        let stack_high_addr = (stack_alloc.to_bits() + stack_size) & !15;
        assert!(stack_high_addr.is_multiple_of(4));

        let thread_routine = Coroutine::new(move |yielder, mut env: Environment| {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                env.with_yielder(yielder, move |env| {
                    let regs = env.cpu.regs_mut();
                    regs[cpu::Cpu::LR] = env.dyld.thread_exit_routine().addr_with_thumb_bit();
                    regs[cpu::Cpu::SP] = stack_high_addr;
                    regs[0] = user_data.to_bits();

                    env.cpu.set_cpsr(
                        cpu::Cpu::CPSR_USER_MODE
                            | ((start_routine.is_thumb() as u32) * cpu::Cpu::CPSR_THUMB),
                    );
                    let return_value: mem::MutVoidPtr =
                        start_routine.call_from_host(env, (user_data,));
                    let curr_thread = &mut env.threads[env.current_thread];
                    curr_thread.return_value = Some(return_value);
                    curr_thread.state = ThreadState::Dead;
                });
            }));
            if let Err(e) = res {
                let panic_cell = env.panic_cell.clone();
                panic_cell.set(Some(env));
                std::panic::resume_unwind(e);
            }
            env
        });

        let mut guest_context = cpu::CpuContext::new();
        if crate::abi64::is_64bit() {
            guest_context.tpidrro = crate::abi64::guest_address(self.mem.calloc(THREAD_BLOCK_SIZE).to_bits());
        }
        self.threads.push(Thread {
            state: ThreadState::Running,
            blocked_by: ThreadBlock::NotBlocked,
            return_value: None,
            guest_context: Some(Box::new(guest_context)),
            host_context: Some(thread_routine),
            stack: Some(stack_alloc.to_bits()..=(stack_high_addr - 1)),
            framework_state: Default::default(),
        });

        let new_thread_id = self.threads.len() - 1;

        log_dbg!("Created new thread {} with stack {:#x}–{:#x}, will execute function {:?} with data {:?}", new_thread_id, stack_alloc.to_bits(), (stack_high_addr - 1), start_routine, user_data);

        new_thread_id
    }

    #[allow(unused)]
    pub fn get_tl_framework_state(&mut self) -> &mut frameworks::ThreadLocalState {
        &mut self.threads[self.current_thread].framework_state
    }

    /// Put the current thread to sleep for some duration, running other threads
    /// in the meantime as appropriate. Functions that call sleep right before
    /// they return back to the main run loop ([Environment::run]) should set
    /// `tail_call`.
    pub fn sleep(&mut self, duration: Duration) {
        log_dbg!(
            "Thread {} is going to sleep for {:?}.",
            self.current_thread,
            duration
        );
        let until = Instant::now().checked_add(duration).unwrap();
        self.yield_thread(ThreadBlock::Sleeping(until));
    }

    pub fn suspend_thread(&mut self, thread: ThreadId) {
        match &mut self.threads[thread].blocked_by {
            ThreadBlock::Suspended(count, _) => {
                *count += 1;
            }
            _ => {
                let previous_thread_state = std::mem::replace(
                    &mut self.threads[thread].blocked_by,
                    ThreadBlock::NotBlocked,
                );
                log_dbg!("Suspend thread {} from {:?}", thread, previous_thread_state);
                self.threads[thread].blocked_by =
                    ThreadBlock::Suspended(1, Box::new(previous_thread_state));
            }
        }
    }

    pub fn resume_thread(&mut self, thread: ThreadId) {
        let old = std::mem::replace(
            &mut self.threads[thread].blocked_by,
            ThreadBlock::NotBlocked,
        );
        match old {
            ThreadBlock::Suspended(count, previous_thread_state) => {
                assert!(count > 0);
                if count > 1 {
                    self.threads[thread].blocked_by =
                        ThreadBlock::Suspended(count - 1, previous_thread_state);
                } else {
                    log_dbg!("Resume thread {} to {:?}", thread, previous_thread_state);
                    self.threads[thread].blocked_by = *previous_thread_state;
                }
            }
            _ => unreachable!(),
        }
    }

    /// Block the current thread until the given mutex unlocks.
    ///
    /// Other threads also blocking on this mutex may get access first.
    /// Like all other thread blocking functions, this will suspend
    /// execution of the current host thread.
    pub fn block_on_mutex(&mut self, mutex_id: MutexId) {
        log_dbg!(
            "Thread {} blocking on mutex #{}.",
            self.current_thread,
            mutex_id
        );
        self.yield_thread(ThreadBlock::Mutex(mutex_id));
    }

    /// Locks a semaphore (decrements value of a semaphore and blocks
    /// if necessary).
    ///
    /// Like all other thread blocking functions, this will suspend
    /// execution of the current host thread (if the semaphore is
    /// currently at 0).
    pub fn sem_decrement(&mut self, sem: MutPtr<sem_t>, wait_on_lock: bool) -> bool {
        let host_sem_rc: &mut _ = self
            .libc_state
            .semaphore
            .open_semaphores
            .get_mut(&sem)
            .unwrap();
        let mut host_sem = (*host_sem_rc).borrow_mut();

        if host_sem.value > 0 {
            log_dbg!(
                "sem_decrement: semaphore {:?} is now {}",
                sem,
                host_sem.value
            );
            host_sem.value -= 1;
            return true;
        }

        if !wait_on_lock {
            log_dbg!(
                "sem_decrement: semaphore {:?} attempted decrement without waiting, failed",
                sem,
            );
            return false;
        }
        log_dbg!(
            "Thread {} is blocking on semaphore {:?}",
            self.current_thread,
            sem
        );
        host_sem.waiting.insert(self.current_thread);
        std::mem::drop(host_sem);
        // The scheduler will decrement the semaphore value when it unblocks.
        self.yield_thread(ThreadBlock::Semaphore(sem));

        true
    }

    /// Unlock a semaphore (increments value of a semaphore).
    pub fn sem_increment(&mut self, sem: MutPtr<sem_t>) {
        let host_sem_rc: &mut _ = self
            .libc_state
            .semaphore
            .open_semaphores
            .get_mut(&sem)
            .unwrap();
        let mut host_sem = (*host_sem_rc).borrow_mut();

        host_sem.value += 1;
        log_dbg!(
            "sem_increment: semaphore {:?} is now {}",
            sem,
            host_sem.value
        );
    }

    /// Blocks the current thread until the thread given finishes, writing its
    /// return value to ptr (if non-null).
    ///
    /// Note that there are no protections against joining with a detached
    /// thread, joining a thread with itself, or deadlocking joins. Callers
    /// should ensure these do not occur!
    ///
    /// Like all other thread blocking functions, this will suspend
    /// execution of the current host thread.
    pub fn join_with_thread(&mut self, joinee_thread: ThreadId, ptr: MutPtr<MutVoidPtr>) {
        log_dbg!(
            "Thread {} waiting for thread {} to finish.",
            self.current_thread,
            joinee_thread
        );
        self.yield_thread(ThreadBlock::Joining(joinee_thread, ptr));
    }
    /// Run the emulator. This is the main loop and won't return until app exit.
    /// Only `main.rs` should call this.
    pub fn run(mut self) {
        let mut curr_host_context = self.threads[0].host_context.take().unwrap();
        let panic_cell = self.panic_cell.clone();
        if let Some(mut gdb_server) = self.gdb_server.take() {
            gdb_server.wait_for_debugger(None, &mut self);
            self.gdb_server = Some(gdb_server);
        }
        loop {
            if self.threads[self.current_thread].state == ThreadState::Stepping {
                self.remaining_ticks = None;
            } else {
                // 100,000 ticks is an arbitrary number. It needs to be
                // reasonably large so we aren't jumping in and out of dynarmic
                // or trying to poll for events too often. At the same time,
                // very large values are bad for responsiveness.
                self.remaining_ticks = Some(100_000);
            }
            let mut kill_current_thread = false;

            if let Some(w) = self.window.as_mut() {
                w.on_main_stack = false;
            }
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                curr_host_context.resume(self)
            }));
            self = match res {
                Ok(ret) => match ret {
                    corosensei::CoroutineResult::Yield(env) => env,
                    corosensei::CoroutineResult::Return(env) => {
                        kill_current_thread = true;
                        env
                    }
                },
                Err(e) => {
                    let Some(mut env) = panic_cell.take() else {
                        log_no_panic!("Did not recieve env from coroutine unwind, must abort!");
                        std::process::exit(-1)
                    };
                    if let Some(window) = env.window.as_mut() {
                        window.on_main_stack = true;
                    };

                    echo!("Register state immediately after panic:");
                    env.dump_all_regs();
                    env.stack_trace_all();

                    if env.options.popup_errors {
                        let error_string = if let Some(s) = e.downcast_ref::<&str>() {
                            s
                        } else if let Some(s) = e.downcast_ref::<String>() {
                            s
                        } else {
                            "(non-string payload)"
                        };
                        window::show_error_messagebox(env.window.as_deref(), error_string);
                    }
                    // Put the host context back before resuming, the env will
                    // clean it up on drop.
                    let Some(thread) = env.threads.get_mut(env.current_thread) else {
                        log_no_panic!("Bad current_thread, must abort!");
                        std::process::exit(-1)
                    };
                    thread.host_context = Some(curr_host_context);
                    std::panic::resume_unwind(e);
                }
            };

            let mut old_context = if kill_current_thread {
                log_dbg!("Killing thread {}", self.current_thread);
                panic_cell.set(Some(self));
                std::mem::drop(curr_host_context);
                let Some(env) = panic_cell.take() else {
                    log_no_panic!("Did not get env back from coroutine after drop, must abort!");
                    std::process::exit(-1);
                };
                self = env;
                let stack = self.threads[self.current_thread].stack.take().unwrap();
                let stack: mem::MutVoidPtr = mem::Ptr::from_bits(*stack.start());
                log_dbg!("Freeing thread {} stack {:?}", self.current_thread, stack);
                self.mem.free(stack);
                None
            } else {
                Some(curr_host_context)
            };

            if let Some(w) = self.window.as_mut() {
                w.on_main_stack = true;
            }

            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // To maintain responsiveness when moving the window and so on,
                // we need to poll for events occasionally, even if the app
                // isn't actively processing them.
                // Polling for events can be quite expensive, so we shouldn't do
                // this until after we've done some amount of work on the guest
                // thread, lest every single callback call pay this cost.
                if let Some(ref mut window) = self.window {
                    window.poll_for_events(&self.options);
                }
                let curr_thread_block = self.threads[self.current_thread].blocked_by.clone();
                if matches!(
                    self.threads[self.current_thread].state,
                    ThreadState::Stepping
                ) || matches!(curr_thread_block, ThreadBlock::WaitingForDebugger(_))
                {
                    let reason = if let ThreadBlock::WaitingForDebugger(reason) = curr_thread_block
                    {
                        self.threads[self.current_thread].blocked_by = ThreadBlock::NotBlocked;
                        reason.clone()
                    } else {
                        None
                    };
                    let mut gdb_server = self.gdb_server.take().unwrap();
                    gdb_server.wait_for_debugger(reason.clone(), &mut self);
                    self.gdb_server = Some(gdb_server);
                }

                let next_thread = self.schedule_next_thread();
                if next_thread != self.current_thread {
                    self.switch_thread(&mut old_context, next_thread);
                }
                assert!(old_context.is_some());
            }));
            match res {
                Ok(_) => {}
                Err(e) => {
                    if let Some(window) = self.window.as_mut() {
                        window.on_main_stack = true;
                    };
                    if self.options.popup_errors {
                        let error_string = if let Some(s) = e.downcast_ref::<&str>() {
                            s
                        } else if let Some(s) = e.downcast_ref::<String>() {
                            s
                        } else {
                            "(non-string payload)"
                        };
                        window::show_error_messagebox(self.window.as_deref(), error_string);
                    }
                    echo!("Register state immediately after panic:");
                    self.dump_all_regs();
                    self.stack_trace_all();

                    // Clean up the used host context. The ones inside the env
                    // are cleaned up by the drop handler.
                    let panic_cell = self.panic_cell.clone();
                    if let Some(ctx) = old_context {
                        panic_cell.set(Some(self));
                        std::mem::drop(ctx);
                        self = panic_cell.take().unwrap_or_else(|| {
                            log_no_panic!(
                            "Did not recieve env from coroutine unwind during drop, must abort!"
                            );
                            std::process::exit(-1)
                        });
                        std::mem::drop(self);
                    };
                    std::panic::resume_unwind(e);
                }
            }
            curr_host_context = old_context.unwrap();
        }
    }

    /// Run the emulator until the app returns control to the host. This is for
    /// host-to-guest function calls (see [abi::CallFromHost::call_from_host]).
    ///
    /// Note that this might execute code from other threads while waiting for
    /// the app to return control on the original thread!
    pub fn run_call(&mut self) {
        let old_thread = self.current_thread;
        if crate::abi64::is_64bit() && self.is_in_tweak(self.cpu.regs()[cpu::Cpu::PC]) {
            self.run_tweak();
        } else {
            self.run_inner();
        }
        assert!(self.current_thread == old_thread);
    }

    /// Like [Self::run_inner], but for code of a tweak. If that crashes, only
    /// the call to it is given up, and the result is 0. The app itself doesn't
    /// depend on it, and can go on.
    fn run_tweak(&mut self) {
        // The caller takes care of the other registers that have to be kept.
        let mut preserved_x = [0; 12];
        preserved_x.copy_from_slice(&self.cpu.x()[19..]);
        let mut preserved_v = [0; 16];
        preserved_v.copy_from_slice(&self.cpu.v()[16..32]);
        let start = self.cpu.regs()[cpu::Cpu::PC];
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run_inner()));
        let Err(e) = res else {
            return;
        };
        // It could also be an error in the emulator, or a thread that ends.
        if !std::mem::take(&mut self.app_crashed) {
            std::panic::resume_unwind(e);
        }
        let name = self.library_at(start).unwrap_or("a tweak");
        log!(
            "Warning: {name} has been added to this app, and it crashed. The app continues \
             without what it was doing."
        );
        self.stack_trace_current();
        self.cpu.x_mut()[19..].copy_from_slice(&preserved_x);
        self.cpu.v_mut()[16..32].copy_from_slice(&preserved_v);
        self.cpu.clear_return_value();
    }

    /// Switch the current thread, putting the old host context (if it exists)
    /// back into its thread, and the new host context where the old one was.
    ///
    /// This also internally switches the currently used guest context.
    fn switch_thread(&mut self, old_context: &mut Option<HostContext>, new_thread: ThreadId) {
        assert!(new_thread != self.current_thread);
        assert!(self.threads[new_thread].is_running());

        log_dbg!(
            "Switching thread: {} => {}",
            self.current_thread,
            new_thread
        );

        let mut guest_ctx = self.threads[new_thread].guest_context.take().unwrap();
        self.cpu.swap_context(&mut guest_ctx);
        assert!(self.threads[self.current_thread].guest_context.is_none());
        assert!(old_context.is_some() || !self.threads[self.current_thread].is_alive());
        self.threads[self.current_thread].guest_context = Some(guest_ctx);

        let new_host_ctx = self.threads[new_thread].host_context.take().unwrap();
        self.threads[self.current_thread].host_context = old_context.take();
        *old_context = Some(new_host_ctx);
        self.current_thread = new_thread;
    }

    #[cold]
    /// Let the debugger handle a CPU error, or panic if there's no debugger
    /// connected. Returns [true] if the CPU should step and then resume
    /// debugging, or [false] if it should resume normal execution.
    fn debug_cpu_error(&mut self, error: cpu::CpuError) {
        if matches!(error, cpu::CpuError::UndefinedInstruction)
            || matches!(error, cpu::CpuError::Breakpoint)
        {
            // Rewind the PC so that it's at the instruction where the error
            // occurred, rather than the next instruction. This is necessary for
            // GDB to detect its software breakpoints. For some reason this
            // isn't correct for memory errors however.
            let instruction_len = if (self.cpu.cpsr() & cpu::Cpu::CPSR_THUMB) != 0 {
                2
            } else {
                4
            };
            self.cpu.regs_mut()[cpu::Cpu::PC] -= instruction_len;
        }

        if self.gdb_server.is_none() {
            self.app_crashed = true;
            let pc = self.cpu.regs()[cpu::Cpu::PC];
            if crate::abi64::is_64bit() && pc < 0x1000 {
                let caller = self.library_at(self.cpu.regs()[cpu::Cpu::LR]);
                let caller = caller.unwrap_or("The app");
                match self.missing_function_name() {
                    Some(name) => panic!("{caller} called {name}, which iPain doesn't have"),
                    None => {
                        let how = self.describe_null_call();
                        panic!("{caller} called a function that doesn't exist ({how})")
                    }
                }
            }
            match self.library_at(pc) {
                Some(name) => panic!("The app crashed in {name} ({error:?})"),
                None => panic!("The app crashed ({error:?})"),
            }
        }

        echo!("Debuggable error during CPU execution: {:?}.", error);
        self.enter_debugger(Some(error))
    }

    /// Find a function in the libraries of a 64-bit app.
    pub fn guest_symbol(&self, symbol: &str) -> Option<GuestFunction> {
        self.bins
            .iter()
            .find_map(|bin| bin.exported_symbols.get(symbol))
            .map(|&addr| GuestFunction::from_addr_with_thumb_bit(addr))
    }

    /// For the log, if [Self::missing_function_name] doesn't know: the call and
    /// the code it goes to.
    fn describe_null_call(&self) -> String {
        let words = |address: u32, count: u32| -> String {
            (0..count)
                .map(|i| {
                    let at = mem::Ptr::from_bits(address.wrapping_add(i * 4));
                    match self.mem.get_bytes_fallible(at, 4) {
                        Some(bytes) => {
                            format!("{:08x} ", u32::from_le_bytes(bytes.try_into().unwrap()))
                        }
                        None => "? ".to_string(),
                    }
                })
                .collect()
        };
        let caller = self.cpu.regs()[cpu::Cpu::LR].wrapping_sub(4);
        let call = words(caller, 1);
        let target = match u32::from_str_radix(call.trim(), 16) {
            Ok(call) if call >> 26 == 0b100101 => {
                words(caller.wrapping_add_signed((call << 6) as i32 >> 4), 6)
            }
            _ => String::new(),
        };
        format!("{call}at {caller:#x}: {target}").trim_end().to_string()
    }

    /// If the app tried to call a function that doesn't exist, find out which
    /// one it was. The code in the app looks like this:
    ///
    /// ```text
    /// caller: bl stub
    /// stub:   adrp x16, page; ldr x16, [x16, offset]; br x16
    /// ```
    fn missing_function_name(&self) -> Option<&str> {
        let read = |address: u32| -> Option<u32> {
            let bytes = self
                .mem
                .get_bytes_fallible(mem::Ptr::from_bits(address), 4)?;
            Some(u32::from_le_bytes(bytes.try_into().unwrap()))
        };
        let caller = self.cpu.regs()[cpu::Cpu::LR].checked_sub(4)?;
        let call = read(caller)?;
        if call >> 26 != 0b100101 {
            return None;
        }
        let stub = caller.wrapping_add_signed((call << 6) as i32 >> 4);
        let (page, load) = (read(stub)?, read(stub + 4)?);
        if page >> 31 != 1 || (page >> 24) & 0x1f != 0b10000 || load >> 22 != 0b1111100101 {
            return None;
        }
        let pages = (((page >> 5) & 0x7ffff) << 2) | ((page >> 29) & 3);
        let pages = (pages << 11) as i32 >> 11;
        let pointer = (stub & !0xfff)
            .wrapping_add_signed(pages << 12)
            .wrapping_add(((load >> 10) & 0xfff) * 8);
        self.bins
            .iter()
            .filter_map(|bin| bin.info64.as_ref())
            .flat_map(|info| &info.binds)
            .find(|bind| bind.addr == pointer)
            .map(|bind| bind.symbol.strip_prefix('_').unwrap_or(&bind.symbol))
    }

    /// Whether an address is in the memory of any 64-bit executable or library.
    fn is_in_library(&self, address: u32) -> bool {
        // They are loaded one after another, and everything else that has code
        // usually comes later. This happens for every call to the emulator, so
        // it's worth it to be quick.
        address < self.code_end
            && self.bins.iter().any(|bin| {
                bin.info64.as_ref().is_some_and(|info| {
                    (info.load_addr..bin.last_segment_end).contains(&address)
                })
            })
    }

    /// Whether an address is in a library that isn't part of the original app,
    /// but that somebody has added to change how it works. Those are nearly
    /// always made with CydiaSubstrate.
    fn is_in_tweak(&self, address: u32) -> bool {
        self.bins.iter().skip(1).any(|bin| {
            bin.info64.as_ref().is_some_and(|info| {
                (info.load_addr..bin.last_segment_end).contains(&address)
                    && !info.path.ends_with("/CydiaSubstrate")
            }) && bin
                .dynamic_libraries
                .iter()
                .any(|path| path.ends_with("/CydiaSubstrate"))
        })
    }

    /// The name of the executable or library that an address belongs to.
    fn library_at(&self, address: u32) -> Option<&str> {
        self.bins
            .iter()
            .filter(|bin| address < bin.last_segment_end)
            .min_by_key(|bin| bin.last_segment_end)
            .map(|bin| bin.name.as_str())
    }

    /// Used to check whether a debugger is connected, and therefore whether
    /// [Environment::enter_debugger] will do something.
    pub fn is_debugging_enabled(&self) -> bool {
        self.gdb_server.is_some()
    }

    /// Suspend execution and hand control to the connected debugger.
    /// You should precede this call with a log message that explains why the
    /// debugger is being invoked. The return value is the same as
    /// [gdb::GdbServer::wait_for_debugger]'s.
    ///
    /// Note that this also yields the thread - take care!
    pub fn enter_debugger(&mut self, reason: Option<cpu::CpuError>) {
        // GDB doesn't seem to manage to produce a useful stack trace, so
        // let's print our own.
        self.stack_trace_current();

        self.yield_thread(ThreadBlock::WaitingForDebugger(reason));
    }

    /// Call a function of the emulator that the app wants to use. If something
    /// goes wrong in it, like something not being implemented, 64-bit apps get
    /// 0 as the result instead of being stopped. Usually that's something they
    /// can live with.
    #[inline(always)]
    fn call_host_function(&mut self, f: crate::dyld::HostFunction, svc_pc: u32) {
        if !crate::abi64::is_64bit() {
            return f.call_from_guest(self);
        }
        let mut preserved = [0; 12];
        preserved.copy_from_slice(&self.cpu.x()[19..]);
        let stack_pointer = self.cpu.regs()[cpu::Cpu::SP];
        let thread = self.current_thread;
        let res =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f.call_from_guest(self)));
        let Err(e) = res else {
            return;
        };
        if self.current_thread != thread || !crate::modern::is_tolerable_panic() {
            std::panic::resume_unwind(e);
        }
        self.cpu.x_mut()[19..].copy_from_slice(&preserved);
        self.cpu.regs_mut()[cpu::Cpu::SP] = stack_pointer;
        self.cpu.regs_mut()[cpu::Cpu::PC] = svc_pc + 4;
        self.cpu.clear_return_value();
    }

    #[inline(always)]
    /// Respond to the new CPU state (do nothing, execute an SVC or enter
    /// debugging) and decide what to do next.
    fn handle_cpu_state(&mut self, state: cpu::CpuState) -> ThreadNextAction {
        match state {
            cpu::CpuState::Normal => ThreadNextAction::Continue,
            cpu::CpuState::Svc(svc) => {
                // The program counter is pointing at the
                // instruction after the SVC, but we want the
                // address of the SVC itself.
                let svc_pc = self.cpu.regs()[cpu::Cpu::PC] - 4;
                // Ours are never in the app or a library, so this is the app's
                // own. Its number says nothing then, and could be one of ours.
                if crate::abi64::is_64bit() && self.is_in_library(svc_pc) {
                    crate::libc::syscall::handle_syscall(self);
                    return ThreadNextAction::Continue;
                }
                match svc {
                    dyld::Dyld::SVC_RETURN_TO_HOST => {
                        assert!(
                            svc_pc == self.dyld.return_to_host_routine().addr_without_thumb_bit()
                        );
                        // Normal return from host-to-guest call.
                        ThreadNextAction::ReturnToHost
                    }
                    dyld::Dyld::SVC_LAZY_LINK
                    | dyld::Dyld::SVC_LAZY_LINK_RET_FLAG
                    | dyld::Dyld::SVC_LINKED_FUNCTIONS_BASE.. => {
                        if let Some(f) = self.dyld.get_svc_handler(
                            &self.bins,
                            &mut self.mem,
                            &mut self.cpu,
                            svc_pc,
                            svc,
                        ) {
                            self.call_host_function(f, svc_pc);
                            if let Some(len) = self.options.zero_stack_after_guest_to_host_call {
                                log_once!("Applying zeroing of stack after guest to host call.");
                                let start = self.cpu.regs()[cpu::Cpu::SP] - len;
                                self.mem
                                    .bytes_at_mut(mem::Ptr::from_bits(start), len)
                                    .fill(0);
                            }
                            // On entry_size 4 return here since there's
                            // no space to add a ret after the svc call
                            if svc & dyld::Dyld::SVC_LAZY_LINK_RET_FLAG != 0 {
                                let lr = self.cpu.regs()[cpu::Cpu::LR];
                                self.cpu.branch(GuestFunction::from_addr_with_thumb_bit(lr));
                            }
                            ThreadNextAction::Continue
                        } else {
                            self.cpu.regs_mut()[cpu::Cpu::PC] = svc_pc;
                            ThreadNextAction::Continue
                        }
                    }
                    dyld::Dyld::SVC_THREAD_EXIT => {
                        unimplemented!("TODO: implement exit routines for threads!")
                    }
                }
            }
            cpu::CpuState::Error(e) => ThreadNextAction::DebugCpuError(e),
        }
    }

    fn run_inner(&mut self) {
        let initial_thread = self.current_thread;
        assert!(self.threads[initial_thread].is_running());
        assert!(self.threads[initial_thread].guest_context.is_none());

        loop {
            while self
                .remaining_ticks
                .is_none_or(|remaining_ticks| remaining_ticks > 0)
            {
                let fast_calls = crate::abi64::is_64bit().then(|| {
                    crate::fast_calls::Context::new(
                        self.dyld.fast_call_kinds(),
                        self.code_end,
                        &mut self.mem,
                        self.current_thread,
                        self.libc_state
                            .pthread
                            .thread
                            .object_of(self.current_thread),
                        &mut self.objc,
                        &self.native_code,
                        &mut self.mutex_state,
                    )
                });
                let state = self.cpu.run_or_step(
                    &mut self.mem,
                    fast_calls.as_ref(),
                    self.remaining_ticks.as_mut(),
                );

                match self.handle_cpu_state(state) {
                    ThreadNextAction::Continue => {
                        if self.remaining_ticks.is_none() {
                            break;
                        }
                    }
                    ThreadNextAction::ReturnToHost => return,
                    ThreadNextAction::DebugCpuError(e) => {
                        self.debug_cpu_error(e);
                    }
                }
            }
            self.yield_thread(ThreadBlock::NotBlocked);
        }
    }

    /// Yield the current thread, suspending execution and handing control back
    /// to the executor ([Self::run]), waiting until the current `thread_block`
    /// condition is met.
    pub fn yield_thread(&mut self, thread_block: ThreadBlock) {
        assert!(!self.threads[self.current_thread].is_blocked());
        log_dbg!(
            "Thread {} yielding on {:?}",
            self.current_thread,
            thread_block
        );
        unsafe {
            self.threads[self.current_thread].blocked_by = thread_block;
            let yielder = self.yielder.as_ref().unwrap();
            self.yielder = std::ptr::null();
            let panic_cell = self.panic_cell.clone();
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let env = std::mem::replace(self, Self::new_fake());
                yielder.suspend(env)
            }));
            match res {
                Ok(env) => {
                    let _ = std::mem::replace(self, env);
                    self.yielder = yielder;
                }
                Err(payload) => {
                    let Some(env) = panic_cell.take() else {
                        log_no_panic!("Did not recieve env for coroutine unwind, must abort!");
                        std::process::exit(-1)
                    };
                    let _ = std::mem::replace(self, env);
                    self.yielder = yielder;
                    std::panic::resume_unwind(payload);
                }
            }
        }
        assert!(!self.threads[self.current_thread].is_blocked());
    }

    /// Find the next thread to execute, and set it up to be switched to.
    ///
    /// This also handles all the required bookkeeping (unlocking mutexes,
    /// decrementing semaphores, setting the thread to be unblocked, etc.).
    /// It is not required that the thread is switched to immediately.
    fn schedule_next_thread(&mut self) -> ThreadId {
        // GDB can allow schedule_next_thread to be called twice in a row -
        // we make sure that this works by immediately fufilling conditions
        // (relocking mutexes, decrementing semaphores, etc.)!
        loop {
            // Try to find a new thread to execute, starting with the thread
            // following the one currently executing.
            let mut next_awakening: Option<Instant> = None;
            for i in 0..self.threads.len() {
                let thread_id = (self.current_thread + 1 + i) % self.threads.len();
                let candidate = &mut self.threads[thread_id];

                if !candidate.is_running() {
                    continue;
                }
                match candidate.blocked_by {
                    ThreadBlock::Sleeping(sleeping_until) => {
                        if sleeping_until <= Instant::now() {
                            log_dbg!("Thread {} finished sleeping.", thread_id);
                            candidate.blocked_by = ThreadBlock::NotBlocked;
                            return thread_id;
                        } else {
                            next_awakening = match next_awakening {
                                None => Some(sleeping_until),
                                Some(other) => Some(other.min(sleeping_until)),
                            };
                        }
                    }
                    ThreadBlock::Mutex(mutex_id) => {
                        if !self.mutex_state.mutex_is_locked(mutex_id) {
                            log_dbg!("Thread {} was unblocked due to mutex #{} unlocking, relocking mutex.", thread_id, mutex_id);
                            self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                            self.relock_unblocked_mutex_for_thread(thread_id, mutex_id);
                            return thread_id;
                        }
                    }
                    ThreadBlock::Semaphore(sem) => {
                        let host_sem_rc: &mut _ = self
                            .libc_state
                            .semaphore
                            .open_semaphores
                            .get_mut(&sem)
                            .unwrap();
                        let mut host_sem = (*host_sem_rc).borrow_mut();

                        if host_sem.value > 0 {
                            log_dbg!(
                                "Thread {} has awaken on semaphore {:?} with value {}",
                                thread_id,
                                sem,
                                host_sem.value
                            );
                            host_sem.value -= 1;
                            host_sem.waiting.remove(&self.current_thread);
                            self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                            return thread_id;
                        }
                    }
                    ThreadBlock::Condition(cond, deadline) => {
                        let host_cond = self
                            .libc_state
                            .pthread
                            .cond
                            .condition_variables
                            .get_mut(&cond)
                            .unwrap();
                        let mutex = host_cond.curr_mutex.unwrap();
                        if host_cond
                            .waking
                            .front()
                            .is_some_and(|waking_thread| *waking_thread == thread_id)
                            && !self.mutex_state.mutex_is_locked(mutex)
                        {
                            log_dbg!("Thread {} is unblocking on cond var {:?}.", thread_id, cond);
                            host_cond.waking.pop_front();
                            self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                            self.relock_unblocked_mutex_for_thread(thread_id, mutex);
                            return thread_id;
                        } else if let Some(deadline) = deadline {
                            let time = SystemTime::now()
                                .duration_since(SystemTime::UNIX_EPOCH)
                                .unwrap();
                            // It needs the mutex to continue, even now.
                            if deadline <= time && !self.mutex_state.mutex_is_locked(mutex) {
                                log_dbg!(
                                    "Thread {} is timed out on cond var {:?}.",
                                    thread_id,
                                    cond
                                );
                                assert!(!host_cond.timed_out.contains(&thread_id));
                                host_cond.timed_out.insert(thread_id);

                                host_cond.waking.retain(|&t| t != thread_id);
                                host_cond.waiting.retain(|&t| t != thread_id);

                                self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                                self.relock_unblocked_mutex_for_thread(thread_id, mutex);
                                return thread_id;
                            }
                            let left = deadline.saturating_sub(time).max(Duration::from_millis(1));
                            // It can be very far away.
                            let when = Instant::now() + left.min(Duration::from_secs(3600));
                            next_awakening =
                                Some(next_awakening.map_or(when, |other| other.min(when)));
                        }
                    }
                    ThreadBlock::Joining(joinee_thread, ptr) => {
                        if !self.threads[joinee_thread].is_alive() {
                            log_dbg!(
                                "Thread {} joining with now finished thread {}.",
                                self.current_thread,
                                joinee_thread
                            );
                            // Write the return value, unless the pointer to
                            // write to is null.
                            if !ptr.is_null() {
                                self.mem
                                    .write(ptr, self.threads[joinee_thread].return_value.unwrap());
                            }
                            self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                            return thread_id;
                        }
                    }
                    ThreadBlock::NotBlocked => {
                        return thread_id;
                    }
                    ThreadBlock::WaitingForDebugger(_) => unreachable!(),
                    ThreadBlock::Suspended(cnt, _) => {
                        assert!(cnt > 0);
                    }
                    ThreadBlock::FileObjectLock(file_ptr) => {
                        // TODO: fairness
                        let acquired = self.libc_state.stdio.try_acquire_file_object_lock(
                            &mut self.mem,
                            file_ptr,
                            thread_id,
                        );
                        if acquired {
                            self.threads[thread_id].blocked_by = ThreadBlock::NotBlocked;
                            return thread_id;
                        }
                    }
                }
            }

            let (started, next_work) = crate::libc::dispatch::handle_other_queues(self);
            if started {
                continue;
            }
            let next_awakening = next_awakening.into_iter().chain(next_work).min();

            // All suitable threads are blocked and at least one is asleep.
            // Sleep until one of them wakes up.
            if let Some(next_awakening) = next_awakening {
                let duration = next_awakening.saturating_duration_since(Instant::now());
                log_dbg!("All threads blocked/asleep, sleeping for {:?}.", duration);
                std::thread::sleep(duration);
                // Try again, there should be some thread awake now (or
                // there will be soon, since timing is approximate).
                continue;
            } else {
                // This should hopefully not happen, but if a thread is
                // blocked on another thread waiting for a deferred return,
                // it could.
                // TODO: handle a thread waiting on condition with a timeout
                panic!("No active threads, program has deadlocked!");
            }
        }
    }

    fn set_up_initial_env_vars(&mut self) {
        // TODO: Provide all the system environment variables an app might
        // expect to find.

        // Initialize HOME envvar
        let home_value_cstr = self
            .mem
            .alloc_and_write_cstr(self.fs.home_directory().as_str().as_bytes());
        self.env_vars.insert(b"HOME".to_vec(), home_value_cstr);
    }

    fn get_sorted_bin_indices(&self) -> Result<Vec<usize>, String> {
        let dylib_graph: Vec<BinaryDependencyNode> = self
            .bins
            .iter()
            .map(|bin| BinaryDependencyNode {
                name: bin.name.clone(),
                dependencies: bin.dynamic_libraries.clone(),
            })
            .collect();

        generate_binary_load_order(&dylib_graph)
    }

    /// Run a function using window and options on the parent stack if we are
    /// inside a coroutine, or run it directly if we aren't. Some
    /// [window::Window] functions require to be called inside this function.
    ///
    /// Android's ABI seems to dislike if certain functions aren't called from
    /// the main stack. Since corosensei uses seperate stacks to run
    /// coroutines, Android doesn't recognize it as the main stack, so those
    /// functions need to be run on the main stack. Unfortunately, there's no
    /// documentation of which functions need to be called with this, so we
    /// have to check ourselves.
    pub fn on_parent_stack_in_coroutine<F, R>(&mut self, f: F) -> R
    where
        F: FnOnce(&mut window::Window, &mut options::Options) -> R + Send,
    {
        struct WindowWrapper<'a> {
            window: &'a mut window::Window,
        }
        // SAFETY: we're not sending across threads, we're only sending across
        // the coroutine boundary so it's ok.
        unsafe impl Send for WindowWrapper<'_> {}

        if !self.yielder.is_null() {
            unsafe {
                let yielder = self.yielder.as_ref().unwrap();
                let wrapped = WindowWrapper {
                    window: self.window.as_mut().unwrap(),
                };
                let res = yielder.on_parent_stack(|| {
                    let wrapped = wrapped;
                    wrapped.window.on_main_stack = true;
                    f(wrapped.window, self.options.as_mut())
                });
                self.window.as_mut().unwrap().on_main_stack = false;
                res
            }
        } else {
            if let Some(w) = self.window.as_mut() {
                w.on_main_stack = true;
            }
            f(self.window.as_mut().unwrap(), self.options.as_mut())
        }
    }
}

impl Drop for Environment {
    // Clean up all the remaining HostContexts. This isn't strictly required,
    // since this should only occur after a sucessful panic or the app ending,
    // but it is a bit cleaner and avoids confusion inside the logs.
    fn drop(&mut self) {
        if self.objc.is_null() {
            return;
        }
        if let Some(w) = self.window.as_mut() {
            w.on_main_stack = false;
        }
        if self.threads.is_empty()
            || self
                .threads
                .iter()
                .all(|thread| thread.host_context.is_none())
        {
            ENVIRONMENT_INSTANCE_EXISTS.store(false, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        unsafe {
            let mut env = std::mem::replace(self, Environment::new_fake());
            let panic_cell = env.panic_cell.clone();
            let threads_len = env.threads.len();
            for i in 0..threads_len {
                let host_context = env.threads[i].host_context.take();
                panic_cell.set(Some(env));
                std::mem::drop(host_context);
                env = panic_cell.take().unwrap_or_else(|| {
                    log_no_panic!(
                        "Did not recieve env from coroutine unwind during drop, must abort!"
                    );
                    std::process::exit(-1)
                });
            }
            *self = env;
        }
        ENVIRONMENT_INSTANCE_EXISTS.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod dylib_sorting_tests {
    use std::collections::HashSet;

    use super::*;

    fn create_dylib_graph(bin_configs: &[(&str, &[&str])]) -> Vec<BinaryDependencyNode> {
        bin_configs
            .iter()
            .map(|(name, dependencies)| BinaryDependencyNode {
                name: name.to_string(),
                dependencies: dependencies.iter().map(|s| s.to_string()).collect(),
            })
            .collect()
    }

    /// Verify dylib sort by checking that no dependents are needed
    /// before their import
    fn verify_sort(graph: &[BinaryDependencyNode], sorted_indices: &[usize]) {
        assert_eq!(sorted_indices.len(), graph.len());

        let bin_to_index: HashMap<_, _> = graph
            .iter()
            .enumerate()
            .map(|(idx, node)| (node.name.as_str(), idx))
            .collect();

        let mut loaded_dylibs = HashSet::new();

        for &index in sorted_indices {
            let current_bin = graph.get(index).unwrap();

            for dependency in current_bin
                .dependencies
                .iter()
                .map(|path| path.strip_prefix("/usr/lib/").unwrap_or(path.as_str()))
            {
                // Ignore dependencies that are not included in packaged dylibs
                let Some(&dylib_index) = bin_to_index.get(dependency) else {
                    continue;
                };

                assert!(loaded_dylibs.contains(&dylib_index));
            }

            loaded_dylibs.insert(index);
        }
    }

    #[test]
    fn test_no_dependencies() {
        let dylib_graph = create_dylib_graph(&[]);
        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();
        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_single_bin() {
        let dylib_graph = create_dylib_graph(&[("A", &[])]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_linear_dependencies() {
        // A -> B -> C -> D
        let dylib_graph = create_dylib_graph(&[
            ("A", &[]),
            ("B", &["/usr/lib/A"]),
            ("C", &["/usr/lib/B"]),
            ("D", &["/usr/lib/C"]),
        ]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_diamond_dependencies() {
        // A -> B -> D
        //  \-> C -/
        let dylib_graph =
            create_dylib_graph(&[("A", &[]), ("B", &["A"]), ("C", &["A"]), ("D", &["B", "C"])]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_with_isolated_nodes() {
        // A -> B
        // C
        // D
        let dylib_graph = create_dylib_graph(&[("A", &[]), ("B", &["A"]), ("C", &[]), ("D", &[])]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_complex_dependency_graph() {
        // A -> B -> D
        // A -> C -> E
        // F -> G
        // H
        let dylib_graph = create_dylib_graph(&[
            ("A", &[]),
            ("B", &["A"]),
            ("C", &["A"]),
            ("D", &["B"]),
            ("E", &["C"]),
            ("F", &[]),
            ("G", &["F"]),
            ("H", &[]),
        ]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_with_external_dependencies() {
        let dylib_graph = create_dylib_graph(&[
            ("A", &["external1"]),
            ("B", &["A", "external2"]),
            ("C", &["B"]),
        ]);

        let sorted_indices = generate_binary_load_order(&dylib_graph).unwrap();

        verify_sort(&dylib_graph, &sorted_indices);
    }

    #[test]
    fn test_cycle() {
        // A -> B -> C -> A
        let dylib_graph = create_dylib_graph(&[("A", &["C"]), ("B", &["A"]), ("C", &["B"])]);

        let result = generate_binary_load_order(&dylib_graph);

        assert!(
            result.is_err(),
            "Sort should detect cycle and return an error"
        );
    }

    #[test]
    fn test_self_dependency() {
        let dylib_graph = create_dylib_graph(&[("A", &["A"])]);

        let result = generate_binary_load_order(&dylib_graph);

        assert!(
            result.is_err(),
            "Sort should detect self-dependency as a cycle and return an error"
        );
    }
}
