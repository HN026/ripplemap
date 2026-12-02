mod evidence;
mod model;
mod run;
mod summary;
pub use model::{
    Compiler, CompilerEvidence, DependencyResult, Diagnostic, Options, Report, Status,
};
pub use run::{check, check_with_adapter};
