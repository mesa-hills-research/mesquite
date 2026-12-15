//! Rust determines the data layout. These constants replace the preprocessor
//! checks in host.h.
pub(crate) const TS_BIG_ENDIAN: bool = cfg!(target_endian = "big");
pub(crate) const TS_PTR_SIZE: usize = usize::BITS as usize;
