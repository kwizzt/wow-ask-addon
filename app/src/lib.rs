//! Sagestone: answers questions copied from the WoW addon in a popup over the game.
#![cfg_attr(not(windows), allow(dead_code))] // elsewhere only the parts without windows can be tested
#[cfg(windows)]
mod app;
mod claude;
mod old;
mod past;
mod protocol;
mod setup;
mod store;
#[cfg(windows)]
mod ui;
mod update;
mod win;

#[cfg(windows)]
pub use app::run;

#[cfg(not(windows))]
pub fn run() {
    println!("Sagestone is a Windows app.");
}
