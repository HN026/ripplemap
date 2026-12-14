use super::{Request, Tools};
use crate::repository::RepositoryManifest;
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub repository: String,
    pub commit: String,
    pub status: String,
    pub stage: String,
    pub submitted_at: String,
    pub finished_at: Option<String>,
    pub run_id: Option<i64>,
    pub artifact_id: Option<String>,
    pub error: Option<String>,
}
struct Entry {
    view: Job,
    cancelled: Arc<AtomicBool>,
}
struct Work {
    id: String,
    request: Request,
}
pub struct Runner {
    sender: SyncSender<Work>,
    entries: Arc<Mutex<VecDeque<Entry>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Runner {
    /**
     * Start one synchronous worker with four waiting slots and a bounded in-memory job history.
     */
    pub fn new(database: PathBuf, manifest: PathBuf, tools: Tools) -> Result<Self> {
        let (sender, receiver) = sync_channel::<Work>(4);
        let entries = Arc::new(Mutex::new(VecDeque::<Entry>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let jobs = entries.clone();
        let stopping = stop.clone();
        let worker = thread::Builder::new()
            .name("ripplemap-indexer".into())
            .spawn(move || {
                loop {
                    match receiver.recv_timeout(Duration::from_millis(100)) {
                        Ok(work) => process(&database, &manifest, &tools, &jobs, work),
                        Err(RecvTimeoutError::Timeout) if stopping.load(Ordering::Relaxed) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })?;
        Ok(Self {
            sender,
            entries,
            stop,
            worker: Some(worker),
        })
    }
    /**
     * Queue an explicitly authorized registered-root request without allocating an unbounded task backlog.
     */
    pub fn submit(&self, request: Request) -> Result<Job> {
        crate::repository::validate_id(&request.repository)?;
        crate::repository::validate_commit(&request.commit)?;
        ensure!(
            request.allow_indexer,
            "explicit indexer authorization is required"
        );
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| anyhow::anyhow!("index job state unavailable"))?;
        while entries.len() >= 32 {
            let index = entries
                .iter()
                .position(|e| e.view.finished_at.is_some())
                .context("index job history is occupied")?;
            entries.remove(index);
        }
        let id = super::key(&(super::now()?, entries.len(), std::process::id()))?;
        let view = Job {
            id: id.clone(),
            repository: request.repository.clone(),
            commit: request.commit.clone(),
            status: "queued".into(),
            stage: "queued".into(),
            submitted_at: super::now()?,
            finished_at: None,
            run_id: None,
            artifact_id: None,
            error: None,
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        entries.push_back(Entry {
            view: view.clone(),
            cancelled,
        });
        if let Err(error) = self.sender.try_send(Work {
            id: id.clone(),
            request,
        }) {
            entries.retain(|e| e.view.id != id);
            anyhow::bail!("index queue is full or unavailable: {error}");
        }
        Ok(view)
    }
    /**
     * Read bounded progress without copying large SCIP metadata or process output into every polling response.
     */
    pub fn list(&self) -> Result<Vec<Job>> {
        Ok(self
            .entries
            .lock()
            .map_err(|_| anyhow::anyhow!("index job state unavailable"))?
            .iter()
            .rev()
            .map(|e| e.view.clone())
            .collect())
    }
    /**
     * Request cancellation for the exact active or queued job; retain completed results unchanged.
     */
    pub fn cancel(&self, id: &str) -> Result<()> {
        let jobs = self
            .entries
            .lock()
            .map_err(|_| anyhow::anyhow!("index job state unavailable"))?;
        let entry = jobs
            .iter()
            .find(|e| e.view.id == id)
            .context("unknown index job")?;
        ensure!(
            entry.view.finished_at.is_none(),
            "index job already finished"
        );
        entry.cancelled.store(true, Ordering::Relaxed);
        Ok(())
    }
}
impl Drop for Runner {
    /**
     * Stop accepting work and cancel the bounded worker before releasing configured application resources.
     */
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(jobs) = self.entries.lock() {
            for job in jobs.iter() {
                job.cancelled.store(true, Ordering::Relaxed);
            }
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/**
 * Transition one queued request through shared generation and retain either its immutable run or contextual failure.
 */
fn process(
    database: &std::path::Path,
    manifest: &std::path::Path,
    tools: &Tools,
    jobs: &Arc<Mutex<VecDeque<Entry>>>,
    work: Work,
) {
    let token = {
        let Ok(mut entries) = jobs.lock() else { return };
        let Some(entry) = entries.iter_mut().find(|e| e.view.id == work.id) else {
            return;
        };
        entry.view.status = "running".into();
        entry.view.stage = "validating".into();
        entry.cancelled.clone()
    };
    let progress = |stage: &str| {
        if let Ok(mut entries) = jobs.lock()
            && let Some(e) = entries.iter_mut().find(|e| e.view.id == work.id)
        {
            e.view.stage = stage.into();
        }
    };
    let result = (|| {
        let manifest = RepositoryManifest::load(manifest)?;
        let repository = manifest.repository(&work.request.repository)?;
        super::generate(
            database,
            repository,
            work.request.clone(),
            tools,
            &token,
            &progress,
        )
    })();
    if let Ok(mut entries) = jobs.lock()
        && let Some(entry) = entries.iter_mut().find(|e| e.view.id == work.id)
    {
        entry.view.finished_at = super::now().ok();
        match result {
            Ok(run) => {
                entry.view.status = run.report.status;
                entry.view.stage = run.report.stage;
                entry.view.run_id = Some(run.id);
                entry.view.artifact_id = run.report.artifact.map(|a| a.id);
                entry.view.error = run.report.error;
            }
            Err(error) => {
                entry.view.status = "failed".into();
                entry.view.error = Some(format!("{error:#}"));
            }
        }
    }
}
