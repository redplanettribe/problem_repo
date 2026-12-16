use domain::solutions::RepositoryAddress;
use domain::solutions::application::{HostAnswer, RepositoryHosts};

use super::sample_hosts;
use crate::platform::config::RepositoryHostsConfig;

/// What answers for the hosts of **Repositories**: the adapter of the `domain` crate's
/// `RepositoryHosts` port (ADR 0025).
///
/// An enum that implements the port by matching on itself, as the sender of **Login codes**
/// does, so `AppState` names one type and nothing is `dyn`.
#[derive(Debug, Clone, Copy)]
pub enum HostsAdapter {
    /// The hosts themselves, production's. Until the request to them is written (#338), it
    /// answers that the host could not answer.
    Live,
    /// A fixed set of invented **Repositories**, with no network, for `just dev`,
    /// `just prod-local` and the tests.
    Sample,
}

impl HostsAdapter {
    /// The adapter `REPOSITORY_HOSTS` asks for.
    #[must_use]
    pub const fn from_config(config: RepositoryHostsConfig) -> Self {
        match config {
            RepositoryHostsConfig::Live => Self::Live,
            RepositoryHostsConfig::Sample => Self::Sample,
        }
    }
}

impl RepositoryHosts for HostsAdapter {
    async fn ask(&self, address: &RepositoryAddress) -> HostAnswer {
        match self {
            Self::Live => HostAnswer::CouldNotAnswer,
            Self::Sample => sample_hosts::answer(address),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn only_the_sample_knows_an_invented_repository() {
        let address = RepositoryAddress::new("github.com/minka-ec/mapa-basura").unwrap();
        let sample = HostsAdapter::from_config(RepositoryHostsConfig::Sample);
        let live = HostsAdapter::from_config(RepositoryHostsConfig::Live);

        assert!(matches!(sample.ask(&address).await, HostAnswer::Public(_)));
        assert_eq!(live.ask(&address).await, HostAnswer::CouldNotAnswer);
    }
}
