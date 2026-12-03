use super::{Report, Status};

impl Report {
    /**
     * Finalize full health outcomes before applying the display-only diagnostic limit.
     */
    pub(super) fn finish(
        &mut self,
        adapter: crate::adapters::Adapter,
        limit: u32,
    ) -> anyhow::Result<()> {
        adapter.apply_dependency_findings(self)?;
        self.status = self
            .diagnostics
            .iter()
            .chain(self.dependencies.iter().flat_map(|d| &d.diagnostics))
            .map(|d| d.status)
            .max()
            .unwrap_or(Status::Unknown);
        self.limit_diagnostics(limit);
        Ok(())
    }

    /**
     * Bound displayed diagnostics while preserving full counts and already computed
     * statuses.
     */
    fn limit_diagnostics(&mut self, limit: u32) {
        self.diagnostics_total = self.diagnostics.len()
            + self
                .dependencies
                .iter()
                .map(|d| d.diagnostics.len())
                .sum::<usize>();
        let mut remaining = limit as usize;
        self.diagnostics.truncate(remaining);
        remaining -= self.diagnostics.len();
        for dependency in &mut self.dependencies {
            dependency.diagnostics.truncate(remaining);
            remaining -= dependency.diagnostics.len();
        }
        self.truncated = self.diagnostics_total > limit as usize;
    }
}
