use crate::{
    evidence::{ArtifactDigest, PackageIdentity, PublicBinding, Tool},
    store::Snapshot,
};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct PublicApi {
    pub package: PackageIdentity,
    pub entrypoint: String,
    pub bindings: Vec<PublicBinding>,
    pub sources: BTreeMap<String, Snapshot>,
    pub compiler: Tool,
    pub compiler_inputs: Vec<ArtifactDigest>,
    pub extraction_source: String,
}
