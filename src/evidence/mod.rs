mod artifact;
mod check;
mod coverage;
mod facts;
mod identity;
mod location;
mod signature;
mod source;
mod status;
mod validate;

pub use artifact::{EvidenceArtifact, FORMAT, FORMAT_VERSION, LATEST_FORMAT_VERSION};
pub use check::{Capability, CheckOutcome, CheckResult, Diagnostic, Support};
pub use coverage::{Coverage, Freshness, FreshnessStatus};
pub use facts::{
    ApiChange, BindingIdentity, BindingKey, BindingMapping, ChangeKind, Definition, Dependency,
    PackageSnapshot, PublicBinding, Reference, SymbolIdentity,
};
pub use identity::{
    PackageIdentity, PackageKey, RepositoryRevision, SnapshotKey, Technology, Tool,
};
pub use location::{PathScope, Position, PositionEncoding, SourceLocation};
pub use signature::{GoFunctionV1, SignatureChange, SignatureEvidence, TypeScriptFunctionV1};
pub use source::{ArtifactDigest, Evidence, EvidenceSource};
pub use status::{DependencyKind, EvidenceClass, HealthStatus, ResolutionStatus};
