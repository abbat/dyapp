#[cfg(target_os = "linux")]
mod platform {
    use std::collections::HashMap;
    use std::fmt::Write;

    // Keep Secret Service encryption and prompts in the maintained provider instead of a custom zbus adapter.
    use dbus_secret_service::{EncryptionType, Error, SecretService};
    use dyapp_identity::Identity;
    use zeroize::Zeroizing;

    fn attributes(slot: &str) -> HashMap<&str, &str> {
        HashMap::from([
            ("application", "dyapp"),
            ("kind", "identity"),
            ("slot", slot),
        ])
    }

    #[derive(Debug, PartialEq, Eq)]
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub enum Unavailable {
        NoSessionBus,
        NoService,
        NoDefaultCollection,
        Locked,
        AccessDenied,
    }

    impl Unavailable {
        #[expect(unreachable_pub, reason = "Retained module API visibility")]
        pub fn key(&self) -> &'static str {
            match self {
                Self::NoSessionBus => "storage.system.noSessionBus",
                Self::NoService => "storage.system.noService",
                Self::NoDefaultCollection => "storage.system.noCollection",
                Self::Locked => "storage.system.locked",
                Self::AccessDenied => "storage.system.denied",
            }
        }
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn probe() -> Result<(), Unavailable> {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            return Err(Unavailable::NoSessionBus);
        }
        let service = SecretService::connect(EncryptionType::Dh).map_err(map_service_error)?;
        let collection = service
            .get_default_collection()
            .map_err(map_collection_error)?;
        if collection.is_locked().map_err(map_collection_error)? {
            return Err(Unavailable::Locked);
        }
        let item = collection
            .create_item(
                "DYApp storage check",
                attributes("capability-probe"),
                b"probe",
                true,
                "text/plain",
            )
            .map_err(map_collection_error)?;
        let secret = item.get_secret();
        item.delete().map_err(map_collection_error)?;
        if secret.map_err(map_collection_error)?.as_slice() != b"probe" {
            return Err(Unavailable::AccessDenied);
        }
        Ok(())
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "Result::map_err invokes this classifier with an owned error"
    )]
    fn map_service_error(error: Error) -> Unavailable {
        match error {
            Error::Locked => Unavailable::Locked,
            Error::Prompt => Unavailable::AccessDenied,
            _ => Unavailable::NoService,
        }
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "Result::map_err invokes this classifier with an owned error"
    )]
    fn map_collection_error(error: Error) -> Unavailable {
        match error {
            Error::Locked => Unavailable::Locked,
            Error::NoResult => Unavailable::NoDefaultCollection,
            _ => Unavailable::AccessDenied,
        }
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn load_slot(slot: &str) -> Result<Option<Identity>, String> {
        let service = SecretService::connect(EncryptionType::Dh).map_err(|e| e.to_string())?;
        let collection = service
            .get_default_collection()
            .map_err(|e| e.to_string())?;
        if collection.is_locked().map_err(|e| e.to_string())? {
            return Err("Secret Service collection is locked".into());
        }
        let items = collection
            .search_items(attributes(slot))
            .map_err(|e| e.to_string())?;
        match items.as_slice() {
            [] => Ok(None),
            [item] => {
                let secret = Zeroizing::new(item.get_secret().map_err(|e| e.to_string())?);
                decode_identity(&secret).map(Some)
            }
            _ => Err("Multiple DYApp identities found in Secret Service".into()),
        }
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn save_slot(slot: &str, identity: &Identity) -> Result<(), String> {
        let service = SecretService::connect(EncryptionType::Dh).map_err(|e| e.to_string())?;
        let collection = service
            .get_default_collection()
            .map_err(|e| e.to_string())?;
        if collection.is_locked().map_err(|e| e.to_string())? {
            return Err("Secret Service collection is locked".into());
        }
        if !collection
            .search_items(attributes(slot))
            .map_err(|e| e.to_string())?
            .is_empty()
        {
            return Err("DYApp identity already exists in Secret Service".into());
        }
        let secret = encode_identity(identity);
        collection
            .create_item(
                "DYApp identity",
                attributes(slot),
                secret.as_bytes(),
                false,
                "text/plain",
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Deletes the slot's item; an absent item is already deleted.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn delete_slot(slot: &str) -> Result<(), String> {
        let service = SecretService::connect(EncryptionType::Dh).map_err(|e| e.to_string())?;
        let collection = service
            .get_default_collection()
            .map_err(|e| e.to_string())?;
        if collection.is_locked().map_err(|e| e.to_string())? {
            return Err("Secret Service collection is locked".into());
        }
        for item in collection
            .search_items(attributes(slot))
            .map_err(|e| e.to_string())?
        {
            item.delete().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn encode_identity(identity: &Identity) -> Zeroizing<String> {
        let mut result = Zeroizing::new(String::with_capacity(64));
        let secret = identity.secret();
        for byte in secret.iter() {
            write!(&mut *result, "{byte:02x}").expect("writing to a String cannot fail");
        }
        result
    }

    fn decode_identity(secret: &[u8]) -> Result<Identity, String> {
        if secret.len() != 64 {
            return Err("Invalid DYApp identity length in Secret Service".into());
        }
        let mut bytes = Zeroizing::new([0_u8; 32]);
        for (index, pair) in secret.as_chunks::<2>().0.iter().enumerate() {
            let digits =
                std::str::from_utf8(pair).map_err(|_| "Invalid DYApp identity encoding")?;
            bytes[index] =
                u8::from_str_radix(digits, 16).map_err(|_| "Invalid DYApp identity encoding")?;
        }
        Ok(Identity::from_secret(&bytes))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn identity_encoding_round_trips_and_rejects_corruption() {
            let identity = Identity::try_generate().unwrap();
            let encoded = encode_identity(&identity);
            assert_eq!(
                decode_identity(encoded.as_bytes()).unwrap().peer_id(),
                identity.peer_id()
            );
            assert!(decode_identity(b"short").is_err());
            assert!(decode_identity(&[b'z'; 64]).is_err());
        }

        #[test]
        fn controlled_secret_service_round_trip() {
            if std::env::var_os("DYAPP_TEST_SECRET_SERVICE").is_none() {
                return;
            }
            assert_eq!(probe(), Ok(()));
            let slot = "controlled-test";
            assert!(load_slot(slot).unwrap().is_none());
            let identity = Identity::try_generate().unwrap();
            save_slot(slot, &identity).unwrap();
            assert_eq!(
                load_slot(slot).unwrap().unwrap().peer_id(),
                identity.peer_id()
            );
            assert!(save_slot(slot, &Identity::try_generate().unwrap()).is_err());
            assert_eq!(
                load_slot(slot).unwrap().unwrap().peer_id(),
                identity.peer_id()
            );
            delete_slot(slot).unwrap();
            assert!(load_slot(slot).unwrap().is_none());
            delete_slot(slot).unwrap();
        }

        /// secret-tool stores what secret-service 5.2 did: same attributes, label and hex text.
        #[test]
        fn controlled_item_of_the_old_backend_loads_unchanged() {
            use std::io::Write as _;
            use std::process::{Command, Stdio};

            if std::env::var_os("DYAPP_TEST_SECRET_SERVICE").is_none() {
                return;
            }
            let slot = "controlled-old-item";
            let query = ["application", "dyapp", "kind", "identity", "slot", slot];
            let identity = Identity::try_generate().unwrap();
            let stored = encode_identity(&identity);
            let mut tool = Command::new("secret-tool")
                .args(["store", "--label=DYApp identity"])
                .args(query)
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            let mut input = tool.stdin.take().unwrap();
            input.write_all(stored.as_bytes()).unwrap();
            drop(input);
            assert!(tool.wait().unwrap().success());
            assert_eq!(
                load_slot(slot).unwrap().unwrap().peer_id(),
                identity.peer_id()
            );
            let lookup = Command::new("secret-tool")
                .arg("lookup")
                .args(query)
                .output()
                .unwrap();
            assert_eq!(lookup.stdout, stored.as_bytes());
            delete_slot(slot).unwrap();
        }

        /// tests/scripts/linux-test.sh runs this alone, last: the locked case locks the keyring.
        #[test]
        fn controlled_service_out_of_reach_refuses_every_operation() {
            let state = std::env::var("DYAPP_TEST_SECRET_SERVICE").unwrap_or_default();
            let expected = match state.as_str() {
                "absent" => Unavailable::NoService,
                "locked" => {
                    SecretService::connect(EncryptionType::Dh)
                        .unwrap()
                        .get_default_collection()
                        .unwrap()
                        .lock()
                        .unwrap();
                    Unavailable::Locked
                }
                _ => return,
            };
            let slot = "controlled-test";
            assert_eq!(probe(), Err(expected));
            assert!(load_slot(slot).is_err());
            assert!(save_slot(slot, &Identity::try_generate().unwrap()).is_err());
            assert!(delete_slot(slot).is_err());
        }

        #[test]
        fn provider_errors_have_distinct_unavailable_reasons() {
            // CI launches the desktop in a controlled D-Bus session; this test only checks
            // the classifier so it remains safe in a developer's active desktop session.
            assert_eq!(
                map_service_error(Error::Unavailable),
                Unavailable::NoService
            );
            assert_eq!(
                map_collection_error(Error::NoResult),
                Unavailable::NoDefaultCollection
            );
            assert_eq!(map_collection_error(Error::Locked), Unavailable::Locked);
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod platform {
    #[cfg(target_os = "windows")]
    use std::collections::HashMap;

    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::{Cred, MacKeychainDomain};
    use dyapp_identity::Identity;
    #[cfg(target_os = "windows")]
    use keyring_core::api::CredentialStoreApi;
    use keyring_core::{Entry, Error};
    #[cfg(target_os = "windows")]
    use windows_native_keyring_store::Store;
    use zeroize::Zeroizing;

    const SERVICE: &str = "com.dyapp.identity";

    #[derive(Debug, PartialEq, Eq)]
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub enum Unavailable {
        SystemStoreUnavailable,
        AccessDenied,
    }

    impl Unavailable {
        #[expect(unreachable_pub, reason = "Retained module API visibility")]
        pub fn key(&self) -> &'static str {
            match self {
                Self::SystemStoreUnavailable => {
                    if cfg!(target_os = "macos") {
                        "storage.system.noKeychain"
                    } else {
                        "storage.system.unavailable"
                    }
                }
                Self::AccessDenied => "storage.system.denied",
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn entry(user: &str) -> Result<Entry, Error> {
        let store = Store::new()?;
        store.build(
            SERVICE,
            user,
            Some(&HashMap::from([("persistence", "Local")])),
        )
    }

    #[cfg(target_os = "macos")]
    fn entry(user: &str) -> Result<Entry, Error> {
        // The login keychain is local; the provisioned/iCloud protected store is not used.
        Cred::build(MacKeychainDomain::User, SERVICE, user)
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn probe() -> Result<(), Unavailable> {
        let entry = entry("capability-probe").map_err(map_probe_error)?;
        entry.set_secret(b"probe").map_err(map_probe_error)?;
        let secret = entry.get_secret();
        #[cfg(target_os = "windows")]
        let attributes = entry.get_attributes();
        entry.delete_credential().map_err(map_probe_error)?;
        #[cfg(target_os = "windows")]
        if attributes
            .map_err(map_probe_error)?
            .get("persistence")
            .map(String::as_str)
            != Some("Local")
        {
            return Err(Unavailable::SystemStoreUnavailable);
        }
        if secret.map_err(map_probe_error)?.as_slice() != b"probe"
            || !matches!(entry.get_secret(), Err(Error::NoEntry))
        {
            return Err(Unavailable::SystemStoreUnavailable);
        }
        Ok(())
    }

    fn map_probe_error(error: Error) -> Unavailable {
        match error {
            Error::NoStorageAccess(_) => Unavailable::AccessDenied,
            _ => Unavailable::SystemStoreUnavailable,
        }
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn load_slot(user: &str) -> Result<Option<Identity>, String> {
        let entry = entry(user).map_err(|e| e.to_string())?;
        let secret = match entry.get_secret() {
            Ok(secret) => Zeroizing::new(secret),
            Err(Error::NoEntry) => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let bytes: &[u8; 32] = secret
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid DYApp identity length in system credential store")?;
        Ok(Some(Identity::from_secret(bytes)))
    }

    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn save_slot(user: &str, identity: &Identity) -> Result<(), String> {
        let entry = entry(user).map_err(|e| e.to_string())?;
        match entry.get_secret() {
            Err(Error::NoEntry) => (),
            Ok(secret) => {
                let _secret = Zeroizing::new(secret);
                return Err("DYApp identity already exists in system credential store".into());
            }
            Err(error) => return Err(error.to_string()),
        }
        entry
            .set_secret(&*identity.secret())
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Deletes the slot's credential; an absent credential is already deleted.
    #[expect(unreachable_pub, reason = "Retained module API visibility")]
    pub fn delete_slot(user: &str) -> Result<(), String> {
        match entry(user).map_err(|e| e.to_string())?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn controlled_native_store_round_trip() {
            let enabled = if cfg!(target_os = "macos") {
                "DYAPP_TEST_KEYCHAIN"
            } else {
                "DYAPP_TEST_CREDENTIAL_MANAGER"
            };
            if std::env::var_os(enabled).is_none() {
                return;
            }
            assert_eq!(probe(), Ok(()));
            let user = "controlled-test";
            assert!(load_slot(user).unwrap().is_none());
            let identity = Identity::try_generate().unwrap();
            save_slot(user, &identity).unwrap();
            assert_eq!(
                load_slot(user).unwrap().unwrap().peer_id(),
                identity.peer_id()
            );
            assert!(save_slot(user, &Identity::try_generate().unwrap()).is_err());
            assert_eq!(
                load_slot(user).unwrap().unwrap().peer_id(),
                identity.peer_id()
            );
            #[cfg(target_os = "windows")]
            assert_eq!(
                entry(user).unwrap().get_attributes().unwrap()["persistence"],
                "Local"
            );
            delete_slot(user).unwrap();
            assert!(load_slot(user).unwrap().is_none());
            delete_slot(user).unwrap();
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub use platform::{delete_slot, load_slot, probe, save_slot};
