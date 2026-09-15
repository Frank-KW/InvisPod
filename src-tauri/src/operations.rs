use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{watch, Semaphore};
use tokio::time::timeout;

const DEFAULT_OPERATION_TIMEOUT: Duration = Duration::from_secs(20);
const DEFAULT_QUEUE_TIMEOUT: Duration = Duration::from_secs(5);

pub struct OperationController {
    generation: AtomicU64,
    gate: Arc<Semaphore>,
    cancellation: watch::Sender<u64>,
    operation_timeout: Duration,
    queue_timeout: Duration,
}

impl Default for OperationController {
    fn default() -> Self {
        Self::new(DEFAULT_OPERATION_TIMEOUT, DEFAULT_QUEUE_TIMEOUT)
    }
}

impl OperationController {
    fn new(operation_timeout: Duration, queue_timeout: Duration) -> Self {
        let (cancellation, _) = watch::channel(0);
        Self {
            generation: AtomicU64::new(0),
            gate: Arc::new(Semaphore::new(1)),
            cancellation,
            operation_timeout,
            queue_timeout,
        }
    }

    pub fn current(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn cancel(&self) {
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.cancellation.send_replace(generation);
    }

    pub fn is_current(&self, ticket: u64) -> bool {
        self.current() == ticket
    }

    pub async fn run_blocking<T, F>(&self, ticket: u64, job: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        if !self.is_current(ticket) {
            return Err("Security operation cancelled.".into());
        }

        let mut cancellation = self.cancellation.subscribe();
        let acquire = timeout(self.queue_timeout, self.gate.clone().acquire_owned());
        let permit = tokio::select! {
            result = acquire => result
                .map_err(|_| "Another security operation is still running. Try again shortly.")?
                .map_err(|_| "Security operation controller is unavailable.")?,
            _ = cancellation.changed() => return Err("Security operation cancelled.".into()),
        };

        if !self.is_current(ticket) {
            return Err("Security operation cancelled.".into());
        }

        let task = tauri::async_runtime::spawn_blocking(move || {
            let _permit = permit;
            job()
        });

        let bounded = timeout(self.operation_timeout, task);
        let result = tokio::select! {
            result = bounded => match result {
                Ok(joined) => joined
                    .map_err(|error| format!("Security operation failed to run: {error}"))?,
                Err(_) => {
                    self.cancel();
                    return Err(
                        "Security operation timed out. No result was applied; try again or use a different backup."
                            .into(),
                    );
                }
            },
            _ = cancellation.changed() => {
                return Err("Security operation cancelled. No result was applied.".into());
            }
        }?;

        if !self.is_current(ticket) {
            return Err("Security operation cancelled. No result was applied.".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_a_result_after_cancellation() {
        let controller = Arc::new(OperationController::new(
            Duration::from_secs(1),
            Duration::from_secs(1),
        ));
        let ticket = controller.current();
        let running = controller.clone();
        let started = std::time::Instant::now();
        let task = tokio::spawn(async move {
            running
                .run_blocking(ticket, || {
                    std::thread::sleep(Duration::from_millis(250));
                    Ok::<_, String>("derived-key")
                })
                .await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        controller.cancel();
        let error = task.await.unwrap().unwrap_err();
        assert!(error.contains("cancelled"));
        assert!(started.elapsed() < Duration::from_millis(150));
    }

    #[tokio::test]
    async fn bounds_an_operation_with_a_timeout() {
        let controller =
            OperationController::new(Duration::from_millis(25), Duration::from_millis(25));
        let ticket = controller.current();
        let started = std::time::Instant::now();
        let error = controller
            .run_blocking(ticket, || {
                std::thread::sleep(Duration::from_millis(250));
                Ok::<_, String>(())
            })
            .await
            .unwrap_err();
        assert!(error.contains("timed out"));
        assert!(started.elapsed() < Duration::from_millis(150));
    }
}
