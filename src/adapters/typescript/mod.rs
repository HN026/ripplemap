pub(crate) mod api;
pub(super) mod changes;
mod dependencies;
pub(crate) mod health;
pub mod npm;
mod public_api;

pub(crate) use changes::classify;
pub use dependencies::dependency_evidence;
pub use public_api::public_api;
mod capabilities;
pub(super) use capabilities::capabilities;
pub(crate) mod coverage;
pub use health::health_evidence;

pub mod compiler;
pub(crate) mod upgrade;

pub(crate) mod indexing;
