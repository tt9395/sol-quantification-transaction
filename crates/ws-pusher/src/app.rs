use serde::Deserialize;
//use warp::filters::ws::WebSocket;
//use wtx::misc::Uri;

use crate::subscription::SubnMux;

#[derive(Debug, Deserialize, Clone)]
pub struct MetricsConfig {
    pub port: Option<u16>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct WebSocketConfig {
    pub listen_addr: String,
    pub base_path: Option<String>,
    /// Enable special subscriptions like "all", "all_pumpfun", "all_raydium"
    /// Should only be enabled in testing environments
    #[serde(default)]
    pub enable_special_subscriptions: bool,
    //pub cert_path: Option<std::path::PathBuf>,
    //pub cert_inline: Option<String>,
    //pub key_path: Option<std::path::PathBuf>,
    //pub key_inline: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ChannelConfig {
    pub name: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RedisConfig {
    pub url: String,
    pub channels: Vec<ChannelConfig>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct AppConfig {
    pub metrics: Option<MetricsConfig>,
    pub websocket: Option<WebSocketConfig>,
    pub redis: RedisConfig,
}

impl AppConfig {
    pub fn from_file<P: AsRef<std::path::Path>>(path: P) -> anyhow::Result<Self> {
        let config_str = std::fs::read_to_string(path)?;
        let config = serde_yml::from_str(&config_str)?;
        Ok(config)
    }
}

pub struct App {
    config: AppConfig,
    registry: prometheus::Registry,
}

impl App {
    pub fn new(config: &AppConfig) -> Self {
        // Initialize application with the provided config
        App {
            config: config.clone(),
            registry: prometheus::Registry::new(),
        }
    }

    pub async fn run(self) -> anyhow::Result<()> {
        eprintln!("Starting application...");
        super::metrics::start_metrics_server(
            self.registry.clone(),
            self.config.metrics.as_ref().and_then(|m| m.port),
        );

        eprintln!("Starting application with config: {:?}", self.config);

        if let Some(ws_config) = &self.config.websocket {
            //let cert_path = ws_config.cert_path.as_ref().map_or_else(
            //    || {
            //        ws_config
            //            .cert_inline
            //            .as_ref()
            //            .map(|cert_inline| {
            //                let rand_fname = format!("cert_{}.pem", uuid::Uuid::new_v4());
            //                let tmp_path = std::env::temp_dir().join(rand_fname);
            //                std::fs::write(&tmp_path, cert_inline.as_str()).expect(
            //                    format!(
            //                        "Failed to write inline certificate to temporary file: {}",
            //                        tmp_path.display()
            //                    )
            //                    .as_str(),
            //                );
            //                tmp_path
            //            })
            //            .expect("cert_inline must be provided if cert_path is not set")
            //    },
            //    |x| x.clone(),
            //);

            //let key_path = ws_config.key_path.as_ref().map_or_else(
            //    || {
            //        ws_config
            //            .key_inline
            //            .as_ref()
            //            .map(|key_inline| {
            //                let rand_fname = format!("key_{}.pem", uuid::Uuid::new_v4());
            //                let tmp_path = std::env::temp_dir().join(rand_fname);
            //                std::fs::write(&tmp_path, key_inline.as_str()).ok();
            //                tmp_path
            //            })
            //            .expect("key_inline must be provided if key_path is not set")
            //    },
            //    |x| x.clone(),
            //);

            // Initialize and run the WebSocket service
            let mut ws_mux = SubnMux::new(ws_config.listen_addr.clone(), self.config.redis.clone())
                .with_base_path(ws_config.base_path.clone())
                .with_special_subscriptions(ws_config.enable_special_subscriptions);
            ws_mux.run().await?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_path_config_loading() {
        // Test config with base_path set
        let config_with_base_path = AppConfig {
            metrics: None,
            websocket: Some(WebSocketConfig {
                listen_addr: "localhost:8080".to_string(),
                base_path: Some("/ws-pusher".to_string()),
                enable_special_subscriptions: false,
            }),
            redis: RedisConfig {
                url: "redis://localhost:6379".to_string(),
                channels: vec![ChannelConfig {
                    name: "test".to_string(),
                }],
            },
        };

        // Verify base_path is loaded correctly
        assert_eq!(
            config_with_base_path.websocket.as_ref().unwrap().base_path,
            Some("/ws-pusher".to_string())
        );

        // Test config without base_path (None)
        let config_without_base_path = AppConfig {
            metrics: None,
            websocket: Some(WebSocketConfig {
                listen_addr: "localhost:8080".to_string(),
                base_path: None,
                enable_special_subscriptions: false,
            }),
            redis: RedisConfig {
                url: "redis://localhost:6379".to_string(),
                channels: vec![ChannelConfig {
                    name: "test".to_string(),
                }],
            },
        };

        // Verify base_path is None
        assert_eq!(
            config_without_base_path
                .websocket
                .as_ref()
                .unwrap()
                .base_path,
            None
        );
    }

    #[test]
    fn test_subn_mux_with_base_path() {
        // Test that SubnMux correctly receives and stores base_path
        let redis_config = RedisConfig {
            url: "redis://localhost:6379".to_string(),
            channels: vec![ChannelConfig {
                name: "test".to_string(),
            }],
        };

        // Test with base_path
        let mux_with_base_path = SubnMux::new("localhost:8080".to_string(), redis_config.clone())
            .with_base_path(Some("/ws-pusher".to_string()));

        assert_eq!(mux_with_base_path.base_path, Some("/ws-pusher".to_string()));

        // Test without base_path (None)
        let mux_without_base_path =
            SubnMux::new("localhost:8080".to_string(), redis_config.clone()).with_base_path(None);

        assert_eq!(mux_without_base_path.base_path, None);

        // Test default (no with_base_path call)
        let mux_default = SubnMux::new("localhost:8080".to_string(), redis_config);
        assert_eq!(mux_default.base_path, None);
    }

    #[test]
    fn test_app_config_passes_base_path_to_subn_mux() {
        // This test verifies the configuration flow from AppConfig to SubnMux
        // Note: This tests configuration loading only, not actual path routing
        // since tokio_tungstenite doesn't provide HTTP request path during WebSocket upgrade

        let config = AppConfig {
            metrics: None,
            websocket: Some(WebSocketConfig {
                listen_addr: "localhost:8080".to_string(),
                base_path: Some("/ws-pusher".to_string()),
                enable_special_subscriptions: true,
            }),
            redis: RedisConfig {
                url: "redis://localhost:6379".to_string(),
                channels: vec![ChannelConfig {
                    name: "test".to_string(),
                }],
            },
        };

        // Verify the config structure is correct
        let ws_config = config.websocket.as_ref().unwrap();
        assert_eq!(ws_config.base_path, Some("/ws-pusher".to_string()));
        assert_eq!(ws_config.listen_addr, "localhost:8080");

        // Test that we can create SubnMux with the config values
        let mux = SubnMux::new(ws_config.listen_addr.clone(), config.redis.clone())
            .with_base_path(ws_config.base_path.clone());

        assert_eq!(mux.base_path, Some("/ws-pusher".to_string()));
        assert_eq!(mux.ws_listen_addr, "localhost:8080");
    }
}
