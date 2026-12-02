use crate::health::{Diagnostic, Report, Status};

impl Report {
    /**
     * Attribute package-level findings conservatively when installation paths are
     * ambiguous.
     */
    pub(crate) fn apply_dependency_findings(&mut self) {
        let mut installations =
            std::collections::BTreeMap::<_, std::collections::BTreeSet<_>>::new();
        for dependency in &self.dependencies {
            installations
                .entry(dependency.dependency.name.clone())
                .or_default()
                .insert(dependency.dependency.target.clone());
        }
        for dependency in &mut self.dependencies {
            let ambiguous = installations[&dependency.dependency.name].len() > 1;
            if ambiguous
                && self.diagnostics.iter().any(|d| {
                    d.dependency.as_deref() == Some(&dependency.dependency.name)
                        && d.code.starts_with("TS")
                })
            {
                dependency.diagnostics.push(Diagnostic::new("typescript_compiler", "ambiguous_installation", Status::Unknown,
                    "Compiler finding names this package, but multiple installation paths exist; no individual copy is identified"));
            }
            dependency.status = self
                .diagnostics
                .iter()
                .filter(|d| d.dependency.as_deref() == Some(&dependency.dependency.name))
                .map(|d| {
                    if ambiguous && d.code.starts_with("TS") {
                        Status::Unknown
                    } else {
                        d.status
                    }
                })
                .chain(dependency.diagnostics.iter().map(|d| d.status))
                .max()
                .unwrap();
        }
    }
}
