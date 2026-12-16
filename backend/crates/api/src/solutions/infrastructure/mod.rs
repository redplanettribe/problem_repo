//! The adapters of the port a **Repository's** host is asked through.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod hosts;
mod sample_hosts;

pub use hosts::HostsAdapter;
