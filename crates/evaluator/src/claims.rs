//! Evaluations this process holds in `running`, so they never outlive their
//! worker: an error marks them failed, and a graceful shutdown requeues them
//! instead of leaving them to the orphan sweep.

use std::{
  collections::HashSet,
  sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use circus_common::{PgPool, models::EvaluationStatus, repo};
use uuid::Uuid;

static CLAIMED: LazyLock<Mutex<HashSet<Uuid>>> = LazyLock::new(Mutex::default);

fn claimed() -> MutexGuard<'static, HashSet<Uuid>> {
  CLAIMED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn track(id: Uuid) {
  claimed().insert(id);
}

/// Release a claim once its evaluation has run, recording `error` as a
/// failure when it errored after the claim.
pub async fn finish(pool: &PgPool, id: Uuid, error: Option<String>) {
  if let Some(error) = error
    && let Err(mark_err) = repo::evaluations::finish_running(
      pool,
      id,
      EvaluationStatus::Failed,
      Some(&error),
    )
    .await
  {
    tracing::warn!(eval_id = %id, "Failed to record evaluation failure status: {mark_err}");
  }
  claimed().remove(&id);
}

/// Hand every evaluation this process still holds back to the queue.
pub async fn requeue_all(pool: &PgPool) {
  let ids: Vec<Uuid> = claimed().drain().collect();
  if ids.is_empty() {
    return;
  }
  match repo::evaluations::requeue_claimed(pool, &ids).await {
    Ok(requeued) => {
      for eval in requeued {
        tracing::info!(
          eval_id = %eval.id,
          commit = %eval.commit_hash,
          "Requeued evaluation on shutdown"
        );
      }
    },
    Err(e) => tracing::warn!("Failed to requeue claimed evaluations: {e}"),
  }
}
