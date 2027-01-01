// SPDX-License-Identifier: GPL-3.0-only

//! A locked file as Windows wants it: a stream that its video parts write to and read from. What they give goes sealed to the drive, piece by piece.
use crate::seal::Sealed; use std::{io::{Read, Seek, SeekFrom, Write}, sync::{Arc, Mutex, MutexGuard}};
use windows::{core::*, Win32::{Foundation::{E_NOTIMPL, E_POINTER, S_FALSE, S_OK}, Media::MediaFoundation::{IMFByteStream, MFCreateMFByteStreamOnStream}, System::Com::*}};
#[implement(IStream)]
struct Flow(Arc<Mutex<Sealed>>);
impl Flow { fn get(&self) -> MutexGuard<'_, Sealed> { self.0.lock().unwrap_or_else(|e| e.into_inner()) } }
pub fn of(s: &Arc<Mutex<Sealed>>) -> Result<IMFByteStream> { let i: IStream = Flow(s.clone()).into(); unsafe { MFCreateMFByteStreamOnStream(&i) } }
impl ISequentialStream_Impl for Flow_Impl {
    fn Read(&self, p: *mut core::ffi::c_void, n: u32, got: *mut u32) -> HRESULT { if p.is_null() { return E_POINTER; } let b = unsafe { std::slice::from_raw_parts_mut(p as *mut u8, n as usize) }; match self.get().read(b) { Ok(k) => { if !got.is_null() { unsafe { *got = k as u32; } } if k < n as usize { S_FALSE } else { S_OK } } Err(e) => Error::from(e).code() } }
    fn Write(&self, p: *const core::ffi::c_void, n: u32, done: *mut u32) -> HRESULT { if p.is_null() { return E_POINTER; } let b = unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) }; match self.get().write_all(b) { Ok(()) => { if !done.is_null() { unsafe { *done = n; } } S_OK } Err(e) => Error::from(e).code() } }
}
impl IStream_Impl for Flow_Impl {
    fn Seek(&self, by: i64, from: STREAM_SEEK, at: *mut u64) -> Result<()> { let n = self.get().seek(match from { STREAM_SEEK_SET => SeekFrom::Start(by as u64), STREAM_SEEK_END => SeekFrom::End(by), _ => SeekFrom::Current(by) })?; if !at.is_null() { unsafe { *at = n; } } Ok(()) }
    fn SetSize(&self, n: u64) -> Result<()> { Ok(self.get().resize(n)?) }
    fn CopyTo(&self, _: Ref<IStream>, _: u64, _: *mut u64, _: *mut u64) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn Commit(&self, _: &STGC) -> Result<()> { Ok(self.get().flush()?) }
    fn Revert(&self) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn Stat(&self, s: *mut STATSTG, _: &STATFLAG) -> Result<()> { if s.is_null() { return Err(E_POINTER.into()); } unsafe { *s = STATSTG { r#type: STGTY_STREAM.0 as u32, cbSize: self.get().len(), grfMode: STGM_READWRITE, ..Default::default() }; } Ok(()) }
    fn Clone(&self) -> Result<IStream> { Err(E_NOTIMPL.into()) }
}
