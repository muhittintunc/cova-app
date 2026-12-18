//! Polar lisans API istemcisi (ARCHITECTURE.md §30.3).
//!
//! Yalnızca HTTP vardır; gövde kurma ve yanıt okuma `cova_core::polar` içindedir.
//! Lisans anahtarı çağrı başına verilir, saklanmaz, günlüğe veya hataya yazılmaz.

use std::time::Duration;

use cova_core::polar::{
    ACTIVATE_PATH, Activated, DEACTIVATE_PATH, PolarConfig, PolarError, VALIDATE_PATH, Validated,
    activate_body, deactivate_body, parse_activated, parse_validated, status_error, validate_body,
};

/// Polar istemcisi.
#[derive(Debug, Clone)]
pub struct PolarClient {
    http: reqwest::Client,
    base: String,
    cfg: PolarConfig,
}

impl PolarClient {
    /// Yapılandırmanın seçtiği uç (üretim veya sandbox).
    pub fn new(cfg: PolarConfig) -> Result<Self, PolarError> {
        let base = cfg.base().to_owned();
        Self::with_base(cfg, &base)
    }

    /// Testlerde yerel bir sunucuya yönlendirmek için.
    pub fn with_base(cfg: PolarConfig, base: &str) -> Result<Self, PolarError> {
        let mut b = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("Cova/", env!("CARGO_PKG_VERSION")));
        if base.starts_with("http://127.0.0.1") {
            b = b.no_proxy();
        }
        Ok(Self {
            http: b.build().map_err(|_| PolarError::Network)?,
            base: base.trim_end_matches('/').to_owned(),
            cfg,
        })
    }

    async fn post(&self, path: &str, body: String) -> Result<(u16, String), PolarError> {
        let resp = self
            .http
            .post(format!("{}{path}", self.base))
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|_| PolarError::Network)?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|_| PolarError::Network)?;
        Ok((status, text))
    }

    /// Bu bilgisayar için yeni bir etkinleştirme açar.
    pub async fn activate(&self, key: &str, label: &str) -> Result<Activated, PolarError> {
        let (status, body) = self
            .post(ACTIVATE_PATH, activate_body(key, &self.cfg, label))
            .await?;
        match status {
            200 | 201 => parse_activated(&body, &self.cfg),
            s => Err(status_error(s, &body)),
        }
    }

    /// Bu bilgisayarın etkinleştirmesinin hâlâ geçerli olduğunu doğrular.
    pub async fn validate(&self, key: &str, activation_id: &str) -> Result<Validated, PolarError> {
        let (status, body) = self
            .post(VALIDATE_PATH, validate_body(key, &self.cfg, activation_id))
            .await?;
        match status {
            200 => parse_validated(&body, &self.cfg, activation_id),
            s => Err(status_error(s, &body)),
        }
    }

    /// Bu bilgisayarın etkinleştirmesini kaldırır. Zaten yoksa (404) da başarılı sayılır.
    pub async fn deactivate(&self, key: &str, activation_id: &str) -> Result<(), PolarError> {
        let (status, body) = self
            .post(
                DEACTIVATE_PATH,
                deactivate_body(key, &self.cfg, activation_id),
            )
            .await?;
        match status {
            200 | 204 | 404 => Ok(()),
            s => Err(status_error(s, &body)),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const ORG: &str = "1dbfc517-0bbf-4301-9ba8-555ca42b9737";
    const ACT: &str = "6a1c3ff2-1111-4222-8333-944455556666";

    fn cfg() -> PolarConfig {
        PolarConfig::from_env(Some(ORG), None, None).unwrap()
    }

    /// Yola göre yanıt veren küçük bir HTTP/1.1 sunucusu. `limit` doluysa
    /// etkinleştirme 403 döner.
    async fn serve(limit: bool, seen: Arc<Mutex<Vec<String>>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let seen = seen.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 16_384];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
                    seen.lock().push(req);
                    let grant = format!(
                        r#"{{"organization_id":"{ORG}","benefit_id":"b","status":"granted","limit_activations":3,"expires_at":null,"activation":{{"id":"{ACT}"}}}}"#
                    );
                    let (status, body) = if path.ends_with("/activate") && limit {
                        (403, r#"{"error":"NotPermitted","detail":"License key activation limit reached"}"#.to_owned())
                    } else if path.ends_with("/activate") {
                        (200, format!(r#"{{"id":"{ACT}","license_key":{grant}}}"#))
                    } else if path.ends_with("/validate") {
                        (200, grant)
                    } else {
                        (204, String::new())
                    };
                    let resp = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });
        format!("http://127.0.0.1:{}", addr.port())
    }

    #[tokio::test]
    async fn activate_validate_and_deactivate_round_trip() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let base = serve(false, seen.clone()).await;
        let c = PolarClient::with_base(cfg(), &base).unwrap();
        let a = c.activate("KEY-123", "Cova · PC").await.unwrap();
        assert_eq!(a.activation_id, ACT);
        assert_eq!(a.limit_activations, Some(3));
        let v = c.validate("KEY-123", ACT).await.unwrap();
        assert_eq!(v.limit_activations, Some(3));
        c.deactivate("KEY-123", ACT).await.unwrap();
        let reqs = seen.lock().clone();
        assert_eq!(reqs.len(), 3);
        assert!(reqs[0].starts_with("POST /v1/customer-portal/license-keys/activate"));
        assert!(reqs[0].contains(ORG) && reqs[0].contains("Cova · PC"));
        assert!(reqs[2].contains(r#""activation_id""#));
        // Gizli API anahtarı gönderilmez.
        assert!(
            reqs.iter()
                .all(|r| !r.to_lowercase().contains("authorization"))
        );
    }

    #[tokio::test]
    async fn device_limit_is_reported() {
        let base = serve(true, Arc::new(Mutex::new(Vec::new()))).await;
        let c = PolarClient::with_base(cfg(), &base).unwrap();
        assert_eq!(
            c.activate("KEY-123", "x").await,
            Err(PolarError::ActivationLimit)
        );
    }

    #[tokio::test]
    async fn unreachable_server_is_a_network_error() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let c = PolarClient::with_base(cfg(), &format!("http://127.0.0.1:{port}")).unwrap();
        let err = c.validate("KEY-123", ACT).await.unwrap_err();
        assert_eq!(err, PolarError::Network);
        assert!(!err.to_string().contains("KEY-123"));
    }
}
