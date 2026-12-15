//! Rust's global allocator replaces `ts_malloc`, `ts_calloc`, `ts_realloc`, and
//! `ts_free`. Use `Box`, `Vec`, and `Arc`. Allocation failures follow Rust's
//! usual OOM policy. Mesquite doesn't expose custom C allocator hooks.
pub(crate) use std::boxed::Box;
pub(crate) use std::sync::Arc;
