// Copyright (c) 2023 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
// which is available at https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(non_camel_case_types)]
#![allow(clippy::missing_safety_doc)]

use crate::posix::{closedir, opendir, readdir, types::*, Errno};
use crate::posix::constants::{O_CREAT, O_EXCL, O_RDONLY, O_RDWR, O_WRONLY};
use alloc::ffi::CString;
use alloc::vec::Vec;
use core::ffi::CStr;

pub unsafe fn mlock(addr: *const void, len: size_t) -> int {
    libc::mlock(addr, len)
}

pub unsafe fn munlock(addr: *const void, len: size_t) -> int {
    libc::munlock(addr, len)
}

pub unsafe fn mlockall(flags: int) -> int {
    libc::mlockall(flags)
}

pub unsafe fn munlockall() -> int {
    libc::munlockall()
}

pub unsafe fn shm_open(name: *const c_char, oflag: int, mode: mode_t) -> int {
    internal::shm_open_impl(name, oflag, mode)
}

pub unsafe fn shm_unlink(name: *const c_char) -> int {
    internal::shm_unlink_impl(name)
}

pub unsafe fn shm_list() -> Vec<[i8; 256]> {
    let mut result = vec![];
    let dir = opendir(c"/dev/shm/".as_ptr().cast());
    if dir.is_null() {
        return result;
    }

    loop {
        let entry = readdir(dir);
        if entry.is_null() {
            break;
        }
        let mut temp = [0i8; 256];
        for (i, c) in temp.iter_mut().enumerate() {
            *c = (*entry).d_name[i] as _;
            if (*entry).d_name[i] == 0 {
                break;
            }
        }

        // skip empty names
        if temp[0] == 0 ||
        // skip dot (for current dir)
        temp[0] as u8 == b'.' && temp[1] == 0 ||
        // skip  dot dot (for parent dir)
        temp[0] as u8 == b'.' && temp[1] as u8 == b'.' && temp[2] == 0
        {
            continue;
        }

        result.push(temp);
    }
    closedir(dir);

    result
}

pub unsafe fn mmap(
    addr: *mut void,
    len: size_t,
    prot: int,
    flags: int,
    fd: int,
    off: off_t,
) -> *mut void {
    libc::mmap(addr, len, prot, flags, fd, off)
}

pub unsafe fn munmap(addr: *mut void, len: size_t) -> int {
    libc::munmap(addr, len)
}

pub unsafe fn mprotect(addr: *mut void, len: size_t, prot: int) -> int {
    libc::mprotect(addr, len, prot)
}

mod internal {
    use super::*;

    /// Constructs the full path for a shared memory object in /dev/shm/
    fn build_shm_path(name: *const c_char) -> Result<CString, Errno> {
        let name_cstr = unsafe { CStr::from_ptr(name) };
        let name_bytes = name_cstr.to_bytes();

        // Remove leading slash if present (POSIX convention: /name -> name)
        let name_trimmed = if !name_bytes.is_empty() && name_bytes[0] == b'/' {
            &name_bytes[1..]
        } else {
            name_bytes
        };

        if name_trimmed.is_empty() {
            Errno::set(Errno::EINVAL);
            return Err(Errno::EINVAL);
        }

        // Check for invalid characters (no slashes in the name itself)
        if name_trimmed.contains(&b'/') {
            Errno::set(Errno::EINVAL);
            return Err(Errno::EINVAL);
        }

        // Build path: /dev/shm/ + name
        let path_str = format!("/dev/shm/{}",
            core::str::from_utf8(name_trimmed)
                .map_err(|_| Errno::EINVAL)?);

        CString::new(path_str)
            .map_err(|_| {
                Errno::set(Errno::EINVAL);
                Errno::EINVAL
            })
    }

    pub(super) unsafe fn shm_open_impl(name: *const c_char, oflag: int, mode: mode_t) -> int {
        let path = match build_shm_path(name) {
            Ok(p) => p,
            Err(_) => return -1,
        };

        // Check if file exists
        let exists = libc::access(path.as_ptr(), libc::F_OK) == 0;

        // Handle O_EXCL flag: fail if file exists
        if oflag & O_EXCL != 0 && exists {
            Errno::set(Errno::EEXIST);
            return -1;
        }

        // Handle case where file doesn't exist and O_CREAT is not set
        if !exists && oflag & O_CREAT == 0 {
            Errno::set(Errno::ENOENT);
            return -1;
        }

        // Determine open flags
        let mut open_flags = oflag & !(O_CREAT | O_EXCL);

        // If no access mode specified, default to O_RDWR
        if open_flags & (O_RDONLY | O_WRONLY | O_RDWR) == 0 {
            open_flags |= O_RDWR;
        }

        // Add O_CREAT only if we need to create the file
        if !exists && oflag & O_CREAT != 0 {
            open_flags |= O_CREAT;
        }

        // Open the file
        let fd = crate::posix::open_with_mode(path.as_ptr(), open_flags, mode);
        if fd < 0 {
            return -1;
        }

        fd
    }

    pub(super) unsafe fn shm_unlink_impl(name: *const c_char) -> int {
        let path = match build_shm_path(name) {
            Ok(p) => p,
            Err(_) => return -1,
        };

        // Remove the file
        let result = crate::posix::unlink(path.as_ptr());
        if result < 0 {
            return -1;
        }

        0
    }
}
