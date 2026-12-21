//! Native smoke output for the shared messaging stages.

use std::sync::Arc;

/// Native test collector for the fixed, data-free mail stage records.
#[uniffi::export(with_foreign)]
pub trait MobileMailDiagnostics: Send + Sync {
    /// Record one stage, duration and bounded result code.
    fn record(&self, line: String);
}

/// Enables the process-local collector in a native smoke build.
#[uniffi::export]
pub fn enable_mail_diagnostics(sink: Arc<dyn MobileMailDiagnostics>) {
    dyapp_client::session::diagnostics::enable(move |line| sink.record(line));
}

#[cfg(test)]
mod tests {
    use super::*;
    use dyapp_client::{session::Session, store::Store};
    use dyapp_identity::Identity;
    use std::sync::mpsc::{sync_channel, SyncSender};
    use std::thread::{self, ThreadId};

    struct Collector(ThreadId, SyncSender<String>);

    impl MobileMailDiagnostics for Collector {
        fn record(&self, line: String) {
            if thread::current().id() == self.0 {
                let _ = self.1.try_send(line);
            }
        }
    }

    #[tokio::test]
    async fn exported_collector_receives_a_mailbox_refusal() {
        let directory = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::try_generate().unwrap();
        let device = Identity::try_generate().unwrap();
        let store = Store::open(&directory.path().join("client.db"), &owner).unwrap();
        let mut session = Session::open_or_create(store, &owner, &device, &[5; 32]).unwrap();
        let (send, receive) = sync_channel(1);
        enable_mail_diagnostics(Arc::new(Collector(thread::current().id(), send)));

        assert!(session
            .receive_page(&mut [], &device, &[], &[5; 32])
            .await
            .is_err());
        let line = receive
            .try_recv()
            .expect("registered FFI collector received no event");
        assert!(line.starts_with("stage=mailbox_receive elapsed_ms="));
        assert!(line.ends_with(" result=refused"));
    }
}
