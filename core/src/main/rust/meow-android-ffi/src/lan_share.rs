//! Settings' "LAN sharing" switch: a mixed SOCKS5/HTTP listener on
//! `0.0.0.0:2080` so other devices on the Wi-Fi can proxy through the
//! phone. Default off, and the only way to open a listener on Android —
//! `engine::strip` keeps removing the profile's own listener ports, so
//! importing a profile can never silently share the node. The profile's
//! `authentication:` and `lan-allowed-ips`/`lan-disallowed-ips` still
//! apply, taken from the parsed config at engine start.

use meow_common::{AuthConfig, LanAcl, TcpKeepaliveConfig};
use meow_listener::MixedListener;
use meow_tunnel::Tunnel;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The port Settings shows next to the phone's LAN address.
pub(crate) const LAN_SHARE_PORT: u16 = 2080;

pub(crate) struct LanShare {
    tunnel: Tunnel,
    auth: Arc<AuthConfig>,
    lan_acl: Arc<LanAcl>,
    tcp_keepalive: TcpKeepaliveConfig,
    addr: SocketAddr,
    handle: Option<JoinHandle<()>>,
}

impl LanShare {
    pub(crate) fn new(
        tunnel: Tunnel,
        auth: Arc<AuthConfig>,
        lan_acl: Arc<LanAcl>,
        tcp_keepalive: TcpKeepaliveConfig,
    ) -> Self {
        Self::with_addr(
            tunnel,
            auth,
            lan_acl,
            tcp_keepalive,
            SocketAddr::from(([0, 0, 0, 0], LAN_SHARE_PORT)),
        )
    }

    fn with_addr(
        tunnel: Tunnel,
        auth: Arc<AuthConfig>,
        lan_acl: Arc<LanAcl>,
        tcp_keepalive: TcpKeepaliveConfig,
        addr: SocketAddr,
    ) -> Self {
        Self {
            tunnel,
            auth,
            lan_acl,
            tcp_keepalive,
            addr,
            handle: None,
        }
    }

    /// Starts or stops the listener to match the switch. Binding happens
    /// before spawning so a taken port surfaces as an error the switch
    /// can report, instead of a listener that silently never came up.
    pub(crate) async fn set(&mut self, enabled: bool) -> anyhow::Result<()> {
        if enabled == self.handle.is_some() {
            return Ok(());
        }
        if !enabled {
            self.stop();
            return Ok(());
        }
        let socket = TcpListener::bind(self.addr)
            .await
            .map_err(|e| anyhow::anyhow!("LAN sharing: bind {} failed: {e}", self.addr))?;
        let bound = socket.local_addr().unwrap_or(self.addr);
        let listener = MixedListener::new(self.tunnel.clone(), bound, "lan-share".to_string())
            .with_auth(Arc::clone(&self.auth))
            .with_lan_acl(Arc::clone(&self.lan_acl))
            .with_tcp_keepalive(self.tcp_keepalive);
        self.handle = Some(tokio::spawn(async move {
            if let Err(e) = listener.run_on(socket).await {
                tracing::error!("LAN sharing listener error: {e}");
            }
        }));
        crate::logging::bridge_log(&format!("LAN sharing: listening on {bound}"));
        Ok(())
    }

    pub(crate) fn stop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
            crate::logging::bridge_log("LAN sharing: listener stopped");
        }
    }
}

/// Applies Settings' "LAN sharing" switch to the running engine. Nothing
/// running is not an error: the next start reads the store.
pub(crate) fn switch(enabled: bool) -> anyhow::Result<()> {
    let mut engine = crate::ENGINE.lock();
    let Some(state) = engine.as_mut() else {
        return Ok(());
    };
    crate::get_runtime().block_on(state.lan_share.set(enabled))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tunnel() -> Tunnel {
        Tunnel::new(Arc::new(meow_dns::Resolver::new(
            vec![],
            vec![],
            meow_common::DnsMode::Normal,
            meow_trie::DomainTrie::new(),
            false,
            false,
        )))
    }

    fn share() -> LanShare {
        LanShare::with_addr(
            test_tunnel(),
            Arc::new(AuthConfig::default()),
            Arc::new(LanAcl::default()),
            TcpKeepaliveConfig::default(),
            SocketAddr::from(([127, 0, 0, 1], 0)),
        )
    }

    #[tokio::test]
    async fn toggle_binds_and_releases_the_port() {
        let mut share = share();
        share.set(true).await.unwrap();
        // Re-applying the same position is a no-op, not a rebind.
        share.set(true).await.unwrap();
        share.set(false).await.unwrap();
        share.set(false).await.unwrap();
        // And it can come back up after stopping.
        share.set(true).await.unwrap();
        share.stop();
    }

    #[tokio::test]
    async fn a_taken_port_is_an_error_not_a_silent_no_op() {
        let held = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = held.local_addr().unwrap();
        let mut share = LanShare::with_addr(
            test_tunnel(),
            Arc::new(AuthConfig::default()),
            Arc::new(LanAcl::default()),
            TcpKeepaliveConfig::default(),
            addr,
        );
        assert!(share.set(true).await.is_err());
        assert!(share.handle.is_none());
    }
}
