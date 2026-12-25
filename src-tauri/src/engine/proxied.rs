use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::proxy::{Method, Resolver, Server};
use super::EngineError;
use crate::catalog::{self, Region};

static PROXY_SET: AtomicBool = AtomicBool::new(false);

pub struct Engine {
    resolver: Arc<Resolver>,
}

pub struct Running {
    server: Server,
    active: bool,
    manual: bool,
}

impl Engine {
    pub fn new(_resources: PathBuf) -> Self {
        Self { resolver: Arc::new(Resolver::new()) }
    }

    pub fn profiles(region: Region) -> Vec<&'static str> {
        catalog::proxy_profiles(region)
    }

    pub fn recover() {
        PROXY_SET.store(false, Ordering::SeqCst);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let _ = super::sysproxy::disable();
    }

    pub fn cleanup_on_exit() {
        if PROXY_SET.swap(false, Ordering::SeqCst) {
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            let _ = super::sysproxy::disable();
        }
    }

    pub fn unload() {}

    pub async fn prepare(&self) -> Result<(), EngineError> {
        Ok(())
    }

    pub async fn start(&self, profile: &str, only: Option<&[String]>, excluded: &[String], _windows_dns: &str, custom_doh: &str) -> Result<Running, EngineError> {
        self.resolver.set_custom(custom_doh);
        let method = Method::parse(profile).ok_or_else(|| EngineError::Failed(format!("invalid profile: {profile}")))?;
        let server = Server::start(method, self.resolver.clone(), only.map(|d| Arc::new(d.to_vec())), Arc::new(excluded.to_vec()))
            .await
            .map_err(|e| EngineError::Failed(e.to_string()))?;
        Ok(Running { server, active: false, manual: false })
    }
}

impl Running {
    pub fn alive(&mut self) -> bool {
        true
    }

    pub fn probe_proxy(&self) -> Option<u16> {
        Some(self.server.port())
    }

    pub fn manual_proxy(&self) -> bool {
        self.manual
    }

    pub async fn activate(&mut self) -> Result<(), EngineError> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            let port = self.server.port();
            PROXY_SET.store(true, Ordering::SeqCst);
            let result = tokio::task::spawn_blocking(move || super::sysproxy::enable(port))
                .await
                .map_err(|e| EngineError::Failed(e.to_string()))?;
            match result {
                Ok(applied) => {
                    self.active = applied;
                    self.manual = !applied;
                    if !applied {
                        PROXY_SET.store(false, Ordering::SeqCst);
                    }
                    return Ok(());
                }
                Err(err) => {
                    PROXY_SET.store(false, Ordering::SeqCst);
                    return Err(err);
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            self.active = true;
            Ok(())
        }
    }

    pub async fn refresh(&mut self) -> Result<(), EngineError> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            if self.active {
                let port = self.server.port();
                let _ = tokio::task::spawn_blocking(move || super::sysproxy::enable(port))
                    .await
                    .map_err(|e| EngineError::Failed(e.to_string()))??;
            }
        }
        Ok(())
    }

    pub async fn stop(self) {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            if self.active {
                PROXY_SET.store(false, Ordering::SeqCst);
                let _ = tokio::task::spawn_blocking(super::sysproxy::disable).await;
            }
        }
        self.server.stop().await;
    }
}
