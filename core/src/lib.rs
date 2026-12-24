//! Studio: music made from whole numbers.
//!
//! Everything but the glue lives here, with no Xous in it: the sounds
//! ([`voice`]), the machine that plays them ([`engine`]), the music ([`song`]),
//! and the screens ([`studio`], [`screens`]), which are drawn into a one-bit
//! [`picture`] so that the device and the web page show the same thing.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod away;
pub mod math;
pub mod engine;
pub mod feed;
pub mod ideas;
pub mod kit;
pub mod font;
pub mod pack;
pub mod picture;
pub mod qr;
pub mod show;
pub mod song;
pub mod space;
pub mod songs;
pub mod tape;
pub mod tapes;
pub mod voice;
#[cfg(feature = "screens")]
pub mod desk;
#[cfg(feature = "screens")]
pub mod screens;
#[cfg(feature = "screens")]
pub mod studio;
