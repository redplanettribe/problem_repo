//! The adapters of the port a **Repository's** host is asked through.
//!
//! Nothing here imports from `http`, the feature's or the shared one.

mod allowance;
mod host_api;
mod hosts;
mod live_hosts;
mod sample_hosts;

pub use hosts::HostsAdapter;
