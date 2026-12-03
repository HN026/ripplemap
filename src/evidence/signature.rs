use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TypeScriptFunctionV1 {
    pub required_parameters: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GoFunctionV1 {
    pub compiler_signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "kind",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum SignatureEvidence {
    TypescriptFunctionV1(TypeScriptFunctionV1),
    GoFunctionV1(GoFunctionV1),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SignatureChange {
    TypescriptRequiredParametersAddedV1 {
        before: TypeScriptFunctionV1,
        after: TypeScriptFunctionV1,
    },
}
