//! SHRINCS signer with optional state management.

use alloc::vec::Vec;
use core::fmt;

use bdk_shrincs::{PublicKey, SecretKey, Structure};

use crate::p2mr::SighashError;

use super::state::{KeyState, MemoryStateStore, StateStore};

/// The error returned by [`ShrincsSigner`].
#[derive(Debug)]
pub enum SignError<E> {
    /// The signature message could not be computed.
    Sighash(SighashError),
    /// The state store failed. No signature was made for the input being signed, but a counter
    /// may have been consumed.
    State(E),
    /// SHRINCS signing failed.
    Shrincs(bdk_shrincs::Error),
}

impl<E: fmt::Display> fmt::Display for SignError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sighash(e) => write!(f, "cannot compute the signature message: {e}"),
            Self::State(e) => write!(f, "SHRINCS state store error: {e}"),
            Self::Shrincs(e) => write!(f, "SHRINCS signing error: {e}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> core::error::Error for SignError<E> {}

impl<E> From<SighashError> for SignError<E> {
    fn from(e: SighashError) -> Self {
        Self::Sighash(e)
    }
}

/// Signs messages with a SHRINCS key, for [`p2mr::sign_shrincs`](crate::p2mr::sign_shrincs).
///
/// # State
///
/// With a [`StateStore`] which holds state for the key, the signer uses the compact stateful
/// signing path, reserving one counter per signature _before_ signing. Without a store, with a
/// store that does not know the key, or once the key's stateful capacity is exhausted, it signs on
/// the stateless path, which produces 5777-byte signatures.
#[derive(Debug)]
pub struct ShrincsSigner<S = MemoryStateStore> {
    secret_key: SecretKey,
    public_key: PublicKey,
    store: Option<S>,
    max_leaves: u64,
}

impl ShrincsSigner<MemoryStateStore> {
    /// A signer which only ever signs on the stateless path.
    ///
    /// This is the right signer for a key whose state is unknown, such as a key restored from a
    /// seed backup.
    pub fn stateless(secret_key: SecretKey) -> Self {
        Self {
            public_key: secret_key.public_key(),
            secret_key,
            store: None,
            max_leaves: bdk_shrincs::DEFAULT_MAX_LEAVES,
        }
    }
}

impl<S: StateStore> ShrincsSigner<S> {
    /// A signer which takes its state from `store`.
    ///
    /// If `store` holds no state for the key, the signer signs statelessly. To use the stateful
    /// path of a **newly generated** key, create the signer with [`ShrincsSigner::generate`], or
    /// [register](StateStore::register) the key yourself right after generating it. Never
    /// register a key which may have signed before.
    pub fn new(secret_key: SecretKey, store: S) -> Self {
        Self {
            public_key: secret_key.public_key(),
            secret_key,
            store: Some(store),
            max_leaves: bdk_shrincs::DEFAULT_MAX_LEAVES,
        }
    }

    /// Generates a new key from `seed`, which must be 48 fresh random bytes that have never been
    /// used to generate a key before, and registers it in `store` with no signatures issued.
    ///
    /// Fails if the store already holds state for the key, which means the seed is not fresh.
    pub fn generate(
        seed: &[u8; bdk_shrincs::SEED_SIZE],
        structure: Structure,
        mut store: S,
    ) -> Result<Self, SignError<S::Error>> {
        let (secret_key, public_key) =
            bdk_shrincs::keygen(seed, structure).map_err(SignError::Shrincs)?;
        store.register(&public_key).map_err(SignError::State)?;
        Ok(Self::new(secret_key, store))
    }

    /// Sets the bound on the number of leaves of the stateful tree the signer is willing to
    /// compute per signature. See [`bdk_shrincs::sign_with_limit`].
    pub fn with_max_leaves(mut self, max_leaves: u64) -> Self {
        self.max_leaves = max_leaves;
        self
    }

    /// The public key of the signer.
    pub fn public_key(&self) -> PublicKey {
        self.public_key
    }

    /// The structure of the key's stateful tree.
    pub fn structure(&self) -> Structure {
        self.secret_key.structure()
    }

    /// The state store.
    pub fn store(&self) -> Option<&S> {
        self.store.as_ref()
    }

    /// The sizes of the next `n` signatures this signer would produce, in order, without the
    /// sighash type byte. Does not consume state.
    ///
    /// Use the largest of them with
    /// [`TxBuilder::shrincs_signature_size`](crate::TxBuilder::shrincs_signature_size) so that
    /// the wallet estimates fees for the signatures it will actually get.
    ///
    /// Fails with the same error as [`ShrincsSigner::sign_message`] would if the stateful path
    /// would be used but the key's tree is unusable (depth zero) or has more leaves than the
    /// signer's limit.
    pub fn next_signature_sizes(&self, n: usize) -> Result<Vec<usize>, SignError<S::Error>> {
        let structure = self.structure();
        if structure.depth() == 0 {
            return Err(SignError::Shrincs(
                bdk_shrincs::Error::InvalidFxmssStructure,
            ));
        }
        let mut state = match &self.store {
            Some(store) => store.state(&self.public_key).map_err(SignError::State)?,
            None => None,
        };
        if structure.leaf_count().is_none_or(|n| n > self.max_leaves)
            && state.is_some_and(|state| state.usable_counter(structure).is_some())
        {
            return Err(SignError::Shrincs(bdk_shrincs::Error::TreeTooLarge));
        }
        Ok((0..n)
            .map(|_| {
                let counter = state.and_then(|state| state.usable_counter(structure));
                // Once a counter is unusable, every later one is too.
                state = counter.map(|counter| {
                    counter
                        .checked_add(1)
                        .map_or(KeyState::Exhausted, KeyState::Next)
                });
                structure.signature_size(counter)
            })
            .collect())
    }

    /// The largest size among the next `n` signatures, including one byte for a sighash type.
    pub fn max_next_signature_size(&self, n: usize) -> Result<usize, SignError<S::Error>> {
        Ok(self
            .next_signature_sizes(n.max(1))?
            .into_iter()
            .max()
            .unwrap_or(bdk_shrincs::MAX_SIGNATURE_SIZE)
            + 1)
    }

    /// Signs `message` under context `ctx`, on the stateful path if the store has a usable counter
    /// for the key and on the stateless path otherwise.
    ///
    /// Store, then sign: the counter is durably consumed before the key is used. A tree too
    /// large to sign with is refused first, so that no counter is spent on a signature which
    /// cannot be made.
    pub(crate) fn sign_message(
        &mut self,
        message: &[u8],
        ctx: &[u8],
    ) -> Result<Vec<u8>, SignError<S::Error>> {
        let structure = self.secret_key.structure();
        // Refuse an unusable tree before any counter is reserved.
        if structure.depth() == 0 {
            return Err(SignError::Shrincs(
                bdk_shrincs::Error::InvalidFxmssStructure,
            ));
        }
        let counter = match &mut self.store {
            Some(store) => {
                if structure.leaf_count().is_none_or(|n| n > self.max_leaves)
                    && store
                        .state(&self.public_key)
                        .map_err(SignError::State)?
                        .is_some_and(|state| state.usable_counter(structure).is_some())
                {
                    return Err(SignError::Shrincs(bdk_shrincs::Error::TreeTooLarge));
                }
                store
                    .reserve(&self.public_key, structure)
                    .map_err(SignError::State)?
            }
            None => None,
        };
        bdk_shrincs::sign_with_limit(
            message,
            ctx,
            &self.secret_key,
            counter,
            None,
            self.max_leaves,
        )
        .map_err(SignError::Shrincs)
    }
}
