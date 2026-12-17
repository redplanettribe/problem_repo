use std::sync::Arc;

use domain::solutions::RepositoryAddress;
use domain::solutions::application::{HostAnswer, RepositoryHosts};

use super::live_hosts::LiveHosts;
use super::sample_hosts;
use crate::platform::config::RepositoryHostsConfig;

/// What answers for the hosts of **Repositories**: the adapter of the `domain` crate's
/// `RepositoryHosts` port (ADR 0025).
///
/// An enum that implements the port by matching on itself, as the sender of **Login codes**
/// does, so `AppState` names one type and nothing is `dyn`.
#[derive(Clone)]
pub enum HostsAdapter {
    /// The hosts themselves, production's. Clones share what is known of the hosts' limits, so
    /// the process holds one.
    Live(Arc<LiveHosts>),
    /// A fixed set of invented **Repositories**, with no network, for `just dev`,
    /// `just prod-local` and the tests.
    Sample,
}

impl HostsAdapter {
    /// The adapter `REPOSITORY_HOSTS` asks for.
    #[must_use]
    pub fn from_config(config: RepositoryHostsConfig) -> Self {
        match config {
            RepositoryHostsConfig::Live => Self::Live(Arc::new(LiveHosts::new())),
            RepositoryHostsConfig::Sample => Self::Sample,
        }
    }
}

impl RepositoryHosts for HostsAdapter {
    async fn ask(&self, address: &RepositoryAddress) -> HostAnswer {
        match self {
            Self::Live(hosts) => hosts.ask(address).await,
            Self::Sample => sample_hosts::answer(address),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The live one is only looked at: asking it would ask GitHub.
    #[tokio::test]
    async fn each_configuration_selects_its_adapter() {
        let address = RepositoryAddress::new("github.com/minka-ec/mapa-basura").unwrap();
        let sample = HostsAdapter::from_config(RepositoryHostsConfig::Sample);
        let live = HostsAdapter::from_config(RepositoryHostsConfig::Live);

        assert!(matches!(sample.ask(&address).await, HostAnswer::Public(_)));
        assert!(matches!(live, HostsAdapter::Live(_)));
    }
}
