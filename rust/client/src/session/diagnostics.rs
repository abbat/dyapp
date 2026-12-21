//! Opt-in, bounded native smoke observations for committed messaging transitions.

#[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
mod sink {
    use std::sync::{Arc, OnceLock};

    type Sink = Arc<dyn Fn(String) + Send + Sync>;
    pub(super) static SINK: OnceLock<Sink> = OnceLock::new();
}

/// Installs a native smoke sink once for the current process. The sink receives
/// only the stage, elapsed milliseconds and a fixed result code for each transition.
#[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
pub fn enable(record: impl Fn(String) + Send + Sync + 'static) {
    let _ = sink::SINK.set(std::sync::Arc::new(record));
}

#[derive(Clone, Copy)]
pub(super) enum Stage {
    Persist,
    Accept,
    Retry,
    Receive,
}

#[derive(Clone, Copy)]
pub(super) enum Outcome {
    Completed,
    Storage,
    Transport,
    Refused,
    Invalid,
    Replaced,
}

impl Outcome {
    pub(super) fn from_session<T>(result: &Result<T, super::Error>) -> Self {
        match result {
            Ok(_) => Self::Completed,
            Err(super::Error::Store(_)) => Self::Storage,
            Err(super::Error::Client(error)) => Self::from_client(error),
            Err(_) => Self::Invalid,
        }
    }

    pub(super) fn from_retry(result: &Result<(), crate::store::Error>) -> Self {
        match result {
            Ok(()) => Self::Completed,
            Err(crate::store::Error::OutboxConflict) => Self::Replaced,
            Err(_) => Self::Storage,
        }
    }

    pub(super) fn from_client(error: &crate::Error) -> Self {
        match error {
            crate::Error::Connect(_) | crate::Error::Request(_) | crate::Error::Timeout => {
                Self::Transport
            }
            crate::Error::Status(_) => Self::Refused,
            _ => Self::Invalid,
        }
    }
}

pub(super) struct Observation {
    #[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
    stage: Stage,
    #[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
    started: Option<std::time::Instant>,
}

impl Observation {
    pub(super) fn start(stage: Stage) -> Self {
        #[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
        {
            Self {
                stage,
                started: sink::SINK.get().map(|_| std::time::Instant::now()),
            }
        }
        #[cfg(not(any(test, debug_assertions, feature = "ui-smoke")))]
        {
            let _ = stage;
            Self {}
        }
    }

    pub(super) fn finish(self, outcome: Outcome) {
        #[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
        if let (Some(started), Some(record)) = (self.started, sink::SINK.get()) {
            record(render(self.stage, started.elapsed(), outcome));
        }
        #[cfg(not(any(test, debug_assertions, feature = "ui-smoke")))]
        let _ = outcome;
    }
}

#[cfg(any(test, debug_assertions, feature = "ui-smoke"))]
fn render(stage: Stage, elapsed: std::time::Duration, outcome: Outcome) -> String {
    let stage = match stage {
        Stage::Persist => "local_persistence",
        Stage::Accept => "node_acceptance",
        Stage::Retry => "outbox_retry",
        Stage::Receive => "mailbox_receive",
    };
    let elapsed_ms = u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX);
    let code = match outcome {
        Outcome::Completed => "completed",
        Outcome::Storage => "storage",
        Outcome::Transport => "transport",
        Outcome::Refused => "refused",
        Outcome::Invalid => "invalid",
        Outcome::Replaced => "replaced",
    };
    format!("stage={stage} elapsed_ms={elapsed_ms} result={code}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_registered_sink_receives_local_persistence_on_the_calling_thread() {
        let current = std::thread::current().id();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        enable(move |line| {
            if std::thread::current().id() == current {
                let _ = send.try_send(line);
            }
        });
        Observation::start(Stage::Persist).finish(Outcome::Completed);
        let line = receive.try_recv().expect("synchronous native stage record");
        let duration = line
            .strip_prefix("stage=local_persistence elapsed_ms=")
            .and_then(|value| value.strip_suffix(" result=completed"));
        assert!(duration
            .and_then(|value| value.parse::<u32>().ok())
            .is_some());
    }

    #[test]
    fn storage_refusal_and_replaced_retry_have_distinct_codes() {
        let cases = [
            (
                Stage::Retry,
                Outcome::from_retry(&Ok(())),
                "outbox_retry",
                "completed",
            ),
            (
                Stage::Retry,
                Outcome::from_retry(&Err(crate::store::Error::OutboxConflict)),
                "outbox_retry",
                "replaced",
            ),
            (
                Stage::Retry,
                Outcome::from_retry(&Err(crate::store::Error::ClockRange)),
                "outbox_retry",
                "storage",
            ),
            (
                Stage::Receive,
                Outcome::from_session(&Err::<(), _>(super::super::Error::MissingSnapshot)),
                "mailbox_receive",
                "invalid",
            ),
            (
                Stage::Accept,
                Outcome::from_client(&crate::Error::Status(dyapp_p2p_net::proto::Status::Refused)),
                "node_acceptance",
                "refused",
            ),
        ];
        for (stage, outcome, name, code) in cases {
            assert_eq!(
                render(stage, Duration::ZERO, outcome),
                format!("stage={name} elapsed_ms=0 result={code}"),
            );
        }
    }

    #[test]
    fn native_records_use_only_bounded_fields_and_never_format_the_error() {
        let failure = crate::Error::Request("sentinel peer id message profile key address".into());
        let outcome = Outcome::from_client(&failure);
        assert_eq!(
            render(Stage::Accept, Duration::MAX, outcome),
            "stage=node_acceptance elapsed_ms=4294967295 result=transport",
        );
        assert_eq!(
            render(Stage::Retry, Duration::from_millis(9), Outcome::Replaced),
            "stage=outbox_retry elapsed_ms=9 result=replaced",
        );
    }
}
