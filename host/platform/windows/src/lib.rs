//! The Windows implementation of the DEXILE platform interfaces.
//! This crate is empty on other systems.
#![cfg(windows)]
// Windows functions are foreign code. Each use states why it is sound.
#![allow(unsafe_code)]

mod clipboard;
mod input;
mod system;

/// Windows 10 and 11.
#[derive(Debug, Clone, Copy, Default)]
pub struct Windows;
