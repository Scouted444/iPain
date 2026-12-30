/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! IPA file format support, allowing it to be used as part of the guest
//! filesystem.
use crate::fs::{FsNode, GuestPath};
use crate::libc::time::{calendar_date_to_timestamp, time_t, tm};
use std::fmt::Debug;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use zip::result::ZipError;
use zip::ZipArchive;

/// A helper struct to build an FsNode with files and directories coming in
/// arbitrary order. This is required, because ZIP files are allowed to store
/// entries in arbitrary order.
struct FsNodeBuilder {
    root: FsNode,
}

impl FsNodeBuilder {
    fn new() -> Self {
        Self {
            root: FsNode::dir(),
        }
    }

    fn find_or_make_directory(&mut self, path: &GuestPath) -> &mut FsNode {
        let mut current = &mut self.root;
        for part in path.as_str().split('/') {
            if part.is_empty() {
                continue;
            }
            assert_ne!(part, "..", "unexpected .. in path: {path:?}");
            let FsNode::Directory { children, .. } = current else {
                panic!("expected directory, got {current:?}");
            };

            let next = children.entry(part.to_string()).or_insert_with(FsNode::dir);
            current = next;
        }
        current
    }

    fn add_file(&mut self, path: &GuestPath, node: FsNode) {
        let (parent_name, file_name) = path.parent_and_file_name().unwrap();
        assert_ne!(file_name, "..", "unexpected .. in path: {path:?}");
        let dir = self.find_or_make_directory(parent_name);
        let FsNode::Directory { children, .. } = dir else {
            panic!("expected directory, got {dir:?}");
        };

        children.insert(file_name.to_string(), node);
    }

    fn add_directory(&mut self, path: &GuestPath) {
        self.find_or_make_directory(path);
    }

    fn build(self) -> FsNode {
        self.root
    }
}

/// Represents an open app bundle, either a directory or a zip file.
pub enum BundleData {
    HostDirectory(PathBuf),
    Zip {
        zip: ZipArchive<SharedFile>,
        /// Path to the app bundle inside the zip file.
        /// It should be `"Payload/<app name>.app"` (no trailing slash!).
        bundle_path: String,
    },
}

impl BundleData {
    fn find_bundle_path_in_archive(zip: &mut ZipArchive<SharedFile>) -> Result<String, String> {
        for i in 0..zip.len() {
            let file = zip
                .by_index(i)
                .map_err(|e| format!("Could not open IPA archive entry: {e}"))?;
            let path = file.name();
            if let Some(name) = path
                .strip_prefix("Payload/")
                .and_then(|path| path.split_once('/'))
                .and_then(|(name, _)| name.strip_suffix(".app"))
            {
                return Ok(format!("Payload/{name}.app"));
            }
        }
        Err("no app bundle found in the IPA archive".to_string())
    }

    pub fn bundle_name(&self) -> &str {
        match self {
            BundleData::HostDirectory(bundle_path) => {
                bundle_path.file_stem().unwrap().to_str().unwrap()
            }
            BundleData::Zip { bundle_path, .. } => bundle_path
                .rsplit_once('/')
                .unwrap()
                .1
                .strip_suffix(".app")
                .unwrap(),
        }
    }

    pub fn open_host_dir(path: &Path) -> Result<BundleData, String> {
        Ok(BundleData::HostDirectory(path.to_path_buf()))
    }

    pub fn open_ipa(path: &Path) -> Result<BundleData, String> {
        let file =
            std::fs::File::open(path).map_err(|e| format!("Could not open IPA file: {e}"))?;
        let mut zip =
            ZipArchive::new(SharedFile::new(file)).map_err(|e| format!("Could not open IPA archive: {e}"))?;
        let bundle_path = Self::find_bundle_path_in_archive(&mut zip)?;
        Ok(BundleData::Zip { zip, bundle_path })
    }

    pub fn open_any(path: &Path) -> Result<BundleData, String> {
        if path.is_file()
            && path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("ipa"))
                .unwrap_or(false)
        {
            Ok(Self::open_ipa(path)?)
        } else if path.is_dir() {
            Ok(Self::open_host_dir(path)?)
        } else {
            Err(format!(
                "{} is not a directory or an IPA file",
                path.display()
            ))
        }
    }

    pub(super) fn into_fs_node(self) -> FsNode {
        match self {
            BundleData::HostDirectory(path) => FsNode::from_host_dir(&path, false),
            BundleData::Zip {
                mut zip,
                bundle_path,
            } => {
                let archive = Arc::new(Archive {
                    zip: zip.clone(),
                    files: (0..zip.len()).map(|_| OnceLock::new()).collect(),
                });
                let mut wanted = Vec::new();

                let mut builder = FsNodeBuilder::new();
                for i in 0..zip.len() {
                    let file = zip.by_index_raw(i).unwrap(); // TODO: report IO error?
                    let name = file.name();
                    if let Some(path) = name.strip_prefix(&bundle_path) {
                        if is_needed_at_start(path) && file.size() > 100_000 {
                            wanted.push((file.size(), i));
                        }
                        let path = GuestPath::new(path);
                        if file.is_dir() {
                            builder.add_directory(path);
                        } else {
                            builder.add_file(
                                path,
                                FsNode::bundle_zip_file(IpaFileRef {
                                    archive: archive.clone(),
                                    index: i,
                                }),
                            );
                        }
                    }
                }
                // The largest one takes the longest, so it's first.
                wanted.sort_by_key(|&(size, _)| std::cmp::Reverse(size));
                archive.unpack_in_background(wanted.into_iter().map(|(_, i)| i).collect());
                builder.build()
            }
        }
    }

    pub fn read_plist(&mut self) -> Result<Vec<u8>, String> {
        match self {
            BundleData::HostDirectory(path) => {
                std::fs::read(path.join("Info.plist")).map_err(|e| {
                    format!("Could not read Info.plist from the app bundle directory: {e}")
                })
            }
            BundleData::Zip { zip, bundle_path } => {
                let mut file = zip
                    .by_name(&format!("{bundle_path}/Info.plist"))
                    .map_err(|e| format!("Could not open Info.plist from the IPA archive: {e}"))?;
                let mut buf = Vec::new();
                file.read_to_end(&mut buf)
                    .map_err(|e| format!("Could not read Info.plist from the IPA archive: {e}"))?;
                Ok(buf)
            }
        }
    }
}

/// Whether an app is likely to use a file as soon as it starts: its code, and
/// the things that every game made with Unity loads first.
fn is_needed_at_start(path: &str) -> bool {
    let path = path.trim_start_matches('/');
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_code = !name.contains('.') && (path.starts_with("Frameworks/") || path == name);
    let is_dylib = path.starts_with("Frameworks/") && name.ends_with(".dylib");
    let is_unity = path.starts_with("Data/")
        && (name == "global-metadata.dat"
            || name == "data.unity3d"
            || name == "level0"
            || ["globalgamemanagers", "resources.", "sharedassets0.", "unity"]
                .iter()
                .any(|start| name.starts_with(start)));
    is_code || is_dylib || is_unity
}

/// A file that several threads can read at the same time
#[derive(Clone, Debug)]
pub struct SharedFile {
    file: Arc<std::fs::File>,
    position: u64,
}
impl SharedFile {
    fn new(file: std::fs::File) -> SharedFile {
        SharedFile {
            file: Arc::new(file),
            position: 0,
        }
    }
}
impl Read for SharedFile {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        #[cfg(unix)]
        let count = std::os::unix::fs::FileExt::read_at(&*self.file, buf, self.position)?;
        #[cfg(windows)]
        let count = std::os::windows::fs::FileExt::seek_read(&*self.file, buf, self.position)?;
        self.position += count as u64;
        Ok(count)
    }
}
impl std::io::Seek for SharedFile {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        use std::io::SeekFrom;
        let (base, offset) = match pos {
            SeekFrom::Start(position) => (position, 0),
            SeekFrom::Current(offset) => (self.position, offset),
            SeekFrom::End(offset) => (self.file.metadata()?.len(), offset),
        };
        self.position = base
            .checked_add_signed(offset)
            .ok_or(std::io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

/// The decompressed version of a file in an IPA.
///
/// Seeking in compressed files is hard, so the simple solution is to read the
/// whole file into memory. This is shared so having multiple copies of the same
/// file open won't waste memory.
type DecompressedFile = Arc<Vec<u8>>;

/// All the files in an IPA
struct Archive {
    zip: ZipArchive<SharedFile>,
    /// Some games, like THPS2, use a single resource bundle file which is
    /// opened each time a new game resource is being read. As IPA is basically
    /// an archive, this pattern requires unzipping to be done each time, which
    /// is extremely slow.
    /// The solution here is to cache unzipped data in memory, which should be
    /// OK as early iOS IPA files are relatively small in size.
    files: Vec<OnceLock<DecompressedFile>>,
}
impl std::fmt::Debug for Archive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Archive({} files)", self.files.len())
    }
}
impl Archive {
    /// Decompress a file, or wait until another thread has done that.
    fn unpack(&self, index: usize) -> &DecompressedFile {
        self.files[index].get_or_init(|| {
            let mut zip = self.zip.clone();
            let mut file = match zip.by_index(index) {
                Ok(file) => file,
                Err(ZipError::Io(e)) => {
                    // this is a runtime error, which we __probably__ should not
                    // bubble up to the guest
                    panic!("IO error while opening file from IPA bundle: {e}")
                }
                // anything other than IO error is a bug in the code, we should
                // always have a valid index
                Err(e) => panic!("BUG: could not open file from IPA bundle: {e}"),
            };
            let mut content = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut content).unwrap();
            Arc::new(content)
        })
    }
    /// Get some files ready before the app asks for them. Decompressing takes a
    /// while, and all of the app's code runs on only one thread.
    fn unpack_in_background(self: &Arc<Self>, files: Vec<usize>) {
        let count = std::thread::available_parallelism().map_or(1, |count| count.get());
        let next = Arc::new(AtomicUsize::new(0));
        let files = Arc::new(files);
        for _ in 0..count.clamp(1, 4).min(files.len()) {
            let (archive, files, next) = (self.clone(), files.clone(), next.clone());
            std::thread::spawn(move || {
                while let Some(&index) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Damaged files are only a problem once the app needs them.
                    let unpack = std::panic::AssertUnwindSafe(|| {
                        archive.unpack(index);
                    });
                    if std::panic::catch_unwind(unpack).is_err() {
                        break;
                    }
                }
            });
        }
    }
}

/// Represents a file inside an IPA bundle that can be opened.
#[derive(Debug)]
pub struct IpaFileRef {
    archive: Arc<Archive>,
    index: usize,
}

impl IpaFileRef {
    pub fn open(&self) -> IpaFile {
        IpaFile {
            file: Cursor::new(ReadableFile(self.archive.unpack(self.index).clone())),
        }
    }

    pub fn get_last_modified(&self) -> time_t {
        let mut zip = self.archive.zip.clone();
        let modified = zip.by_index_raw(self.index).unwrap().last_modified();
        // This is not the cleanest way!
        // TODO: just use `time` or `chrono` crates for time conversions
        // (this also entails a lot of refactoring in [crate::libc:time])
        let tm = tm::from(
            modified.year(),
            modified.month(),
            modified.day(),
            modified.hour(),
            modified.minute(),
            modified.second(),
        );
        calendar_date_to_timestamp(tm)
    }
    pub fn get_size(&self) -> u64 {
        let mut zip = self.archive.zip.clone();
        let size = zip.by_index_raw(self.index).unwrap().size();
        size
    }
}

#[derive(Clone)]
struct ReadableFile(DecompressedFile);
impl AsRef<[u8]> for ReadableFile {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Represents an opened file in an IPA bundle.
pub struct IpaFile {
    file: Cursor<ReadableFile>,
}

impl Debug for IpaFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IpaFile")
            .field("size", &self.file.get_ref().0.len())
            .finish()
    }
}

impl Read for IpaFile {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }
}

impl std::io::Seek for IpaFile {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.file.seek(pos)
    }
}
