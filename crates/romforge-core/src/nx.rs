//! Nintendo Switch's file formats (milestones 22 and 23): the partition
//! file systems of NSPs and XCIs. Nothing here decrypts except to
//! compress, with keys the user supplied (PLAN.md, milestone 23).

pub mod crypto;
pub mod keys;
pub mod nca;
pub mod ncz;
pub mod nsz;
pub mod pfs;
pub mod titledb;
pub mod xcz;
