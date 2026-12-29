use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{self, Receiver};

use parking_lot::{Mutex, RwLock};

use super::{
    CHANNEL_CAPACITY, Client, ClientSession, Config, Job, Msg, Saved, SendRule, Worker, upload_loop,
};

pub fn start_local(config: Config) -> (Arc<Client>, ClientSession) {
    super::start_inner(config, true)
}

pub(super) fn build(config: Config, local: bool) -> (Arc<Client>, Receiver<Msg>) {
    let (tx, rx) = mpsc::sync_channel(CHANNEL_CAPACITY);
    let saved = Saved::read(&config.data_dir);
    let send = SendRule::new(&config.info, config.url.as_deref());
    let client = Arc::new(Client {
        dir: config.data_dir.clone(),
        info: RwLock::new(config.info),
        saved: Mutex::new(saved),
        revision: AtomicU64::new(0),
        published: Mutex::new(0),
        written: Mutex::new(0),
        watch_steady: Mutex::new(None),
        session: Mutex::new(String::new()),
        history: RwLock::default(),
        upcoming_id: Mutex::new(None),
        tx,
        added: Mutex::default(),
        clears: Mutex::default(),
        send,
        poster: config.poster,
        local,
        continuing: config.continuing,
        dropped_while_off: AtomicU64::new(0),
        dropped_full: AtomicU64::new(0),
        ending: AtomicBool::new(false),
        gate: crate::gate::WriteGate::default(),
        layout_note_lock: Mutex::new(()),
        requests: AtomicU64::new(0),
        dry_runs: AtomicU64::new(0),
        post_stats: Mutex::new(None),
        session_start: Mutex::new(None),
        scope: crate::scope::Carried::here(),
    });
    (client, rx)
}

pub(super) fn start_workers(client: &Arc<Client>, rx: Receiver<Msg>, local: bool) {
    let (jobs, job_rx) = mpsc::channel::<Job>();
    if local {
        drop(job_rx);
    } else {
        let upload = client.clone();
        let results = client.tx.clone();
        let scope = client.scope.clone();
        scope.start_utility("ardia-telemetry-upload", move || {
            upload_loop(upload, job_rx, results)
        });
    }
    let worker = Worker::new(client.clone(), jobs);
    let scope = client.scope.clone();
    scope.start_utility("ardia-telemetry", move || worker.run(rx));
}

impl Client {
    pub fn is_local(&self) -> bool {
        self.local
    }
}

pub(super) fn reset_local_worker(worker: &mut Worker) -> bool {
    if !worker.client.local {
        return false;
    }
    worker.queue_epoch = None;
    worker.flush_due = None;
    worker.retry_at = None;
    worker.drain = None;
    worker.events.clear();
    worker.logs.clear();
    true
}
