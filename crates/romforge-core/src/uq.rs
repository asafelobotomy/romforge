//! romforge on the uQ desktop (uQ Phase 4): what its launcher provider
//! (`romforge-provider`) searches and checks, where uQ's theme tokens are
//! for the app, and uQ's on-screen keyboard for the fullscreen mode. Nothing here is needed without uQ, and nothing here
//! touches a ROM.

pub mod launcher;
#[cfg(unix)]
pub mod osk;
pub mod scope;
pub mod tokens;
pub mod user_provider;
