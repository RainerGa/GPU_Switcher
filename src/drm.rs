//! Disable scanout only. Never unbind the driver or force a connector disconnected.
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::ptr;

use crate::detect::Card;

// Stable libdrm ABI (xf86drmMode.h). Only read the initial fields of the
// library-owned objects. Always return them to their matching free function.
#[repr(C)]
struct Connector {
    id: u32,
    encoder: u32,
}

#[repr(C)]
struct Encoder {
    id: u32,
    kind: u32,
    crtc: u32,
}

#[link(name = "libdrm.so.2", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn drmIsMaster(fd: i32) -> i32;
    fn drmDropMaster(fd: i32) -> i32;
    fn drmModeGetConnectorCurrent(fd: i32, id: u32) -> *mut Connector;
    fn drmModeFreeConnector(conn: *mut Connector);
    fn drmModeGetEncoder(fd: i32, id: u32) -> *mut Encoder;
    fn drmModeFreeEncoder(enc: *mut Encoder);
    fn drmModeSetCrtc(fd: i32, crtc: u32, fb: u32, x: u32, y: u32,
                      connectors: *mut u32, count: i32, mode: *mut std::ffi::c_void) -> i32;
}

fn crtc(file: &File, id: u32) -> io::Result<u32> {
    let fd = file.as_raw_fd();
    // SAFETY: fd stays open, each pointer is checked, read once and freed.
    unsafe {
        let conn = drmModeGetConnectorCurrent(fd, id);
        if conn.is_null() {
            return Err(io::Error::last_os_error());
        }
        let encoder = (*conn).encoder;
        drmModeFreeConnector(conn);
        if encoder == 0 {
            return Err(io::Error::other("DRM: no encoder"));
        }
        let enc = drmModeGetEncoder(fd, encoder);
        if enc.is_null() {
            return Err(io::Error::last_os_error());
        }
        let pipe = (*enc).crtc;
        drmModeFreeEncoder(enc);
        if pipe == 0 {
            return Err(io::Error::other("DRM: no CRTC"));
        }
        Ok(pipe)
    }
}

pub fn disable(card: &Card) -> io::Result<File> {
    let node = card.node.as_deref().ok_or(io::ErrorKind::NotFound)?;
    let file = File::options().read(true).write(true).open(node)?;
    let fd = file.as_raw_fd();
    let meta = file.metadata()?;
    // Primary DRM nodes have major 226 and minors 0..63. Verify the opened
    // device itself against the chosen PCI device, even after renumbering.
    let minor = meta.rdev().checked_sub(226 << 8).filter(|n| *n < 64);
    if !meta.file_type().is_char_device()
        || minor.map(|n| format!("card{n}")).as_deref() != Some(&card.name)
        || !fs::canonicalize(format!("/sys/class/drm/{}/device", card.name))?
            .ends_with(&card.pci_addr)
    {
        return Err(io::Error::other("DRM: device changed"));
    }
    // Never try to take master away from a compositor on the other GPU.
    if unsafe { drmIsMaster(fd) } != 1 {
        return Err(io::Error::other("DRM: not master"));
    }

    let mut pipes = Vec::new();
    for output in card.connectors.iter().filter(|c| c.enabled == Some(true)) {
        let path = format!("/sys/class/drm/{}-{}/connector_id", card.name, output.name);
        let id = fs::read_to_string(path)?.trim().parse().map_err(|_| io::ErrorKind::InvalidData)?;
        pipes.push(crtc(&file, id)?);
    }
    pipes.sort_unstable();
    pipes.dedup(); // cloned displays can share a CRTC
    for pipe in pipes {
        // SAFETY: null mode, zero FB and no connectors disable this CRTC.
        let result = unsafe {
            drmModeSetCrtc(fd, pipe, 0, 0, 0, ptr::null_mut(), 0, ptr::null_mut())
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    // Keep an ordinary FD until logout to prevent fbcon restoring its mode on
    // last close. Release master immediately so KWin can take over at any time.
    if unsafe { drmDropMaster(fd) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}
