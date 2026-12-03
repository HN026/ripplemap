mod checks;
mod compiler;
mod outcome;
mod run;
pub use run::check;

pub struct HealthOptions {
    pub max_index_age_days: u32,
    pub limit: u32,
    pub compiler: Option<super::Options>,
}
