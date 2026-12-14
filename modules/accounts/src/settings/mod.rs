//! The person's own account pages under Settings: profile, password, sessions and devices, and
//! "Your data" (the export and deleting the account). Two-factor setup stays in the kernel, since
//! staff are sent there whatever is installed.

pub mod account;
pub mod account_choices;
pub mod account_exports;
pub mod browser_sessions;
pub mod password;
pub mod profile;
