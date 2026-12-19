#![windows_subsystem = "windows"]

mod automation;
mod config;
mod detector;
mod gui;
mod keyboard;
mod ocr;
mod win32;

fn main() {
    gui::run_app();
}
