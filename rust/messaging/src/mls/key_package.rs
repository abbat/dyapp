use super::{verify_leaf, Device, Error, VerifiedProfile};

impl Device {
    /// Validate a `KeyPackage` and return its certified owner Peer ID.
    ///
    /// # Errors
    /// Returns the same validation errors as group creation or member addition.
    pub fn key_package_owner(
        &self,
        bytes: &[u8],
        profiles: &[VerifiedProfile],
    ) -> Result<String, Error> {
        let package = self.verify_key_package(bytes, profiles)?;
        verify_leaf(package.leaf_node(), profiles)
    }
}
