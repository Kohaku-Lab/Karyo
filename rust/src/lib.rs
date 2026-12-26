#![doc = include_str!("../README.md")]
//!
//! [`creature`] is one agent: its turns, its calls, its conversation and its session, in parts
//! that can be used alone. Only its [`kernel`](creature::kernel) starts threads and reads a clock,
//! and only its [`storage`](creature::storage) waits for a disk.

pub mod creature;
