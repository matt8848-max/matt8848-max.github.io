//! 本 crate 只是 `build.rs`（站点生成器）的载体。
//!
//! 站点全部产物（纯 HTML / CSS / JS）由 `build.rs` 写入 `webpage/dist/`；
//! 该文件仅用于满足 Cargo「package 至少需要一个 target」的要求。
