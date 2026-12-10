use crate::{
    control::{Access, Work, error},
    jobs::JobStore,
    runtime::Engine,
};
use anyhow::Result;
use rl_platform::EngineProfile;
use rl_transport::{SessionEvent, SessionHandle};
use std::{sync::Arc, time::Duration};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

pub async fn run(profile: EngineProfile) -> Result<()> {
    let mut engine = Engine::open(profile.root.clone()).await?;
    let jobs = Arc::new(JobStore::open(&profile.root.join("jobs.redb"))?);
    let (serial, mut commands) = mpsc::channel(16);
    let (bulk, imports) = mpsc::channel(8);
    let (stopped, mut drain) = watch::channel(false);
    let (_watcher, mut edits) = crate::configuration::watch(&profile.root)?;
    let (notices, mut unread) = watch::channel(0u64);
    let (progress, mut transfer) = watch::channel(None);
    let api = Arc::new(Access {
        jobs,
        views: engine.updates.subscribe(),
        stopped,
        cancel: engine.transfer_cancel.clone(),
        cache: engine.cache.clone(),
        profile: profile.key()?,
        serial,
        bulk,
        admission: Default::default(),
        activity: Default::default(),
        notices,
    });
    engine.snapshot.unread_jobs = api
        .jobs
        .unread(engine.snapshot.settings.engine.notifications)?;
    engine.publish();
    let finish = CancellationToken::new();
    let mut listener = tokio::spawn(crate::serving::serve(
        profile.clone(),
        api.clone(),
        finish.clone(),
    ));
    let mut workers = tokio::spawn(crate::workers::imports(
        imports,
        api.clone(),
        engine.client.clone(),
        profile.root.clone(),
        progress,
    ));
    let mut bulk_done = false;
    let mut command_done = false;
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut count = 0u64;
    let (observe, mut match_state) = crate::stats::start();
    let mut profile_hold = None;
    loop {
        if engine.snapshot.settings.engine.resident || engine.session.is_some() {
            profile_hold.get_or_insert_with(|| api.activity.hold());
        } else {
            profile_hold.take();
        }
        if *drain.borrow_and_update() {
            commands.close();
        }
        if command_done && bulk_done {
            break;
        }
        tokio::select! {
            result = &mut listener => { result??; anyhow::bail!("Engine listener ended unexpectedly"); }
            result = &mut workers, if !bulk_done => { result??; bulk_done = true; }
            _ = drain.changed(), if !commands.is_closed() => (),
            work = commands.recv(), if !command_done => match work {
                Some(work) => execute(&mut engine, &api, work).await?,
                None => command_done = true,
            },
            Some(()) = edits.recv() => if engine.config.refresh() {
                engine.reconcile_config();
                let _ = engine.update_presence().await;
                engine.snapshot.unread_jobs=api.jobs.unread(engine.snapshot.settings.engine.notifications)?;
                engine.publish();
            },
            changed=unread.changed() => if changed.is_ok() {
                engine.snapshot.unread_jobs=api.jobs.unread(engine.snapshot.settings.engine.notifications)?;
                engine.publish();
            },
            changed = transfer.changed(), if !bulk_done => if changed.is_ok() {
                engine.snapshot.transfer_progress = *transfer.borrow_and_update(); engine.publish();
            },
            changed = match_state.changed() => if changed.is_ok() {
                engine.snapshot.match_observed = *match_state.borrow_and_update() && engine.snapshot.map_ready && engine.snapshot.room.is_some();
                engine.publish();
            },
            event = next_event(&mut engine.session) => if let Some(event) = event { engine.event(event).await; engine.publish(); },
            _ = tick.tick() => {
                count += 1;
                let grace = Duration::from_secs(engine.snapshot.settings.engine.idle_seconds);
                api.activity.stop_if_idle(grace, &api.stopped);
                if engine.session.is_some() {
                    let observed = tokio::task::spawn_blocking(rl_platform::observe_game).await?;
                    observe.send_replace(observed.running && engine.snapshot.map_ready);
                    if !observed.running && engine.snapshot.match_observed { engine.snapshot.match_observed = false; engine.publish(); }
                }
                if count.is_multiple_of(5) && engine.public_host && let Err(e) = engine.heartbeat().await {
                    engine.snapshot.error = Some(format!("Community heartbeat: {e:#}")); engine.publish();
                }
            },
        }
    }
    if engine.session.is_some() {
        engine.leave().await?;
    }
    finish.cancel();
    listener.await??;
    Ok(())
}

async fn execute(engine: &mut Engine, api: &Access, work: Work) -> Result<()> {
    api.record(&work.id, None).await?;
    let previous_error = engine.snapshot.error.take();
    let outcome = engine.command(work.command).await.map_err(error);
    if let Err(e) = &outcome {
        if e.code == rl_protocol::ErrorCode::Conflict {
            // A stale edit belongs to its submitting job. Other clients may be
            // reading the current revision or watching a different transfer.
            engine.snapshot.error = previous_error;
        } else {
            engine.snapshot.error = Some(e.message.clone());
            engine.snapshot.transfer_progress = None;
        }
    }
    engine.publish();
    api.record(&work.id, Some(outcome)).await
}

async fn next_event(session: &mut Option<SessionHandle>) -> Option<SessionEvent> {
    match session {
        Some(s) => s.events.recv().await,
        None => std::future::pending().await,
    }
}
