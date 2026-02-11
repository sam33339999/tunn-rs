use std::{fs, net::SocketAddr, path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use russh::{
    MethodSet,
    keys::key::{KeyPair, PublicKey},
    server,
    server::Server,
};
use ssh_key::{Algorithm, LineEnding, PrivateKey, rand_core::OsRng};

use crate::{
    AppError,
    config::AppConfig,
    ssh::handler::{
        AuthenticatedTunnel, SshAuthRequest, SshAuthService, parse_username, token_prefix,
    },
    ssh::tunnel::{start_reverse_tunnel, stop_reverse_tunnel},
    state::AppState,
};

#[derive(Clone)]
struct TunnSshServer {
    state: Arc<AppState>,
}

struct TunnSshHandler {
    state: Arc<AppState>,
    auth_service: SshAuthService,
    client_addr: Option<SocketAddr>,
    authenticated: Option<AuthenticatedTunnel>,
    running_subdomain: Option<String>,
}

pub async fn run_ssh_server(state: Arc<AppState>, config: Arc<AppConfig>) -> Result<(), AppError> {
    let mut ssh_config = server::Config::default();
    ssh_config.methods = MethodSet::PUBLICKEY;
    ssh_config.auth_rejection_time = Duration::from_millis(500);
    ssh_config.inactivity_timeout = Some(Duration::from_secs(600));

    let host_key = load_or_create_host_key(&config.ssh_host_key_path)?;
    ssh_config.keys.push(host_key);

    let bind_addr = format!("{}:{}", config.ssh_bind_address, config.ssh_port);

    tracing::info!(
        bind_addr = %bind_addr,
        host_key_path = %config.ssh_host_key_path,
        "starting SSH server"
    );

    let mut server = TunnSshServer { state };
    server
        .run_on_address(Arc::new(ssh_config), bind_addr)
        .await
        .map_err(|err| AppError::Internal(anyhow::anyhow!("ssh server failed: {err}")))
}

fn load_or_create_host_key(path: &str) -> Result<KeyPair, AppError> {
    let key_path = Path::new(path);
    if key_path.exists() {
        return russh::keys::load_secret_key(key_path, None).map_err(|err| {
            AppError::Internal(anyhow::anyhow!(
                "failed to load SSH host key from {}: {err}",
                key_path.display()
            ))
        });
    }

    if let Some(parent) = key_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| {
                AppError::Internal(anyhow::anyhow!(
                    "failed to create host key directory {}: {err}",
                    parent.display()
                ))
            })?;
        }
    }

    let mut rng = OsRng;
    let mut private_key = PrivateKey::random(&mut rng, Algorithm::Ed25519).map_err(|err| {
        AppError::Internal(anyhow::anyhow!(
            "failed to generate SSH host key (ed25519): {err}"
        ))
    })?;
    private_key.set_comment("tunn-rs-host");

    let openssh = private_key
        .to_openssh(LineEnding::LF)
        .map(|doc| doc.to_string())
        .map_err(|err| {
            AppError::Internal(anyhow::anyhow!("failed to encode SSH host key: {err}"))
        })?;

    fs::write(key_path, openssh.as_bytes()).map_err(|err| {
        AppError::Internal(anyhow::anyhow!(
            "failed to write SSH host key {}: {err}",
            key_path.display()
        ))
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(key_path, fs::Permissions::from_mode(0o600)).map_err(|err| {
            AppError::Internal(anyhow::anyhow!(
                "failed to set SSH host key permissions {}: {err}",
                key_path.display()
            ))
        })?;
    }

    russh::keys::load_secret_key(key_path, None).map_err(|err| {
        AppError::Internal(anyhow::anyhow!(
            "failed to parse generated SSH host key {}: {err}",
            key_path.display()
        ))
    })
}

impl server::Server for TunnSshServer {
    type Handler = TunnSshHandler;

    fn new_client(&mut self, peer_addr: Option<SocketAddr>) -> Self::Handler {
        TunnSshHandler {
            state: self.state.clone(),
            auth_service: SshAuthService::new(self.state.clone()),
            client_addr: peer_addr,
            authenticated: None,
            running_subdomain: None,
        }
    }

    fn handle_session_error(&mut self, error: <Self::Handler as server::Handler>::Error) {
        tracing::warn!(error = %error, "ssh session error");
    }
}

#[async_trait]
impl server::Handler for TunnSshHandler {
    type Error = anyhow::Error;

    async fn auth_publickey_offered(
        &mut self,
        user: &str,
        _public_key: &PublicKey,
    ) -> Result<server::Auth, Self::Error> {
        if parse_username(user).is_err() {
            return Ok(server::Auth::Reject {
                proceed_with_methods: Some(MethodSet::PUBLICKEY),
            });
        }

        Ok(server::Auth::Accept)
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        public_key: &PublicKey,
    ) -> Result<server::Auth, Self::Error> {
        let fingerprint = public_key.fingerprint();
        let client_ip = self
            .client_addr
            .map(|addr| addr.ip().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let request = SshAuthRequest {
            username: user,
            fingerprint: &fingerprint,
            client_ip: &client_ip,
        };

        match self.auth_service.authenticate(request).await {
            Ok(authenticated) => {
                tracing::info!(
                    subdomain = authenticated.subdomain,
                    fingerprint = authenticated.fingerprint,
                    client_ip = client_ip,
                    "ssh auth accepted"
                );
                self.authenticated = Some(authenticated);
                Ok(server::Auth::Accept)
            }
            Err(err) => {
                let token_prefix = parse_username(user)
                    .map(|(_, token)| token_prefix(token))
                    .unwrap_or_else(|_| "<invalid>".to_string());

                tracing::warn!(
                    client_ip = client_ip,
                    token_prefix = token_prefix,
                    error = %err,
                    "ssh auth rejected"
                );

                Ok(server::Auth::Reject {
                    proceed_with_methods: Some(MethodSet::PUBLICKEY),
                })
            }
        }
    }

    async fn auth_succeeded(&mut self, _session: &mut server::Session) -> Result<(), Self::Error> {
        if let Some(auth) = &self.authenticated {
            tracing::info!(subdomain = auth.subdomain, "ssh auth succeeded");
        }
        Ok(())
    }

    async fn channel_open_session(
        &mut self,
        _channel: russh::Channel<russh::server::Msg>,
        _session: &mut server::Session,
    ) -> Result<bool, Self::Error> {
        // Some OpenSSH client profiles still try to open a session channel
        // even when using `-N -R`. Accepting it avoids immediate disconnects
        // with "administratively prohibited" while tunnel forwarding stays
        // controlled by tcpip_forward auth + policy.
        Ok(true)
    }

    async fn tcpip_forward(
        &mut self,
        address: &str,
        port: &mut u32,
        session: &mut server::Session,
    ) -> Result<bool, Self::Error> {
        let Some(auth) = &self.authenticated else {
            return Ok(false);
        };

        let local_port = start_reverse_tunnel(
            self.state.clone(),
            auth,
            session.handle(),
            address.to_string(),
            *port,
        )
        .await?;
        self.running_subdomain = Some(auth.subdomain.clone());
        *port = u32::from(local_port);

        tracing::info!(
            subdomain = auth.subdomain,
            address = address,
            forwarded_port = *port,
            "tcpip_forward accepted"
        );

        Ok(true)
    }

    async fn cancel_tcpip_forward(
        &mut self,
        _address: &str,
        _port: u32,
        _session: &mut server::Session,
    ) -> Result<bool, Self::Error> {
        if let Some(subdomain) = self.running_subdomain.take() {
            stop_reverse_tunnel(self.state.clone(), &subdomain).await?;
            tracing::info!(subdomain = subdomain, "tcpip_forward canceled");
            return Ok(true);
        }

        Ok(false)
    }
}
