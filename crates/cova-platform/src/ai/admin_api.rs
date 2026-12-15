//! Anthropic Admin API istemcisi (ARCHITECTURE.md §8.A, kaynak 2: AdminApi).
//!
//! Organizasyonun token kullanımını ve aylık maliyetini okur. Anahtar yalnızca
//! işletim sistemi kasasında durur; bu modül onu çağrı başına alır, saklamaz,
//! günlüğe ya da hata metnine yazmaz. Yanıt ayrıştırma `cova_core::ai::admin`
//! içindedir; burada yalnızca HTTP vardır.

use std::time::Duration;

use cova_core::ai::CLAUDE_PROVIDER;
use cova_core::ai::admin::{
    API_BASE, API_VERSION, BucketWidth, cost_report_path, parse_cost_report, parse_usage_report,
    status_message, usage_report_path,
};
use cova_core::ai::time::{floor_to_hour, start_of_month};
use cova_core::model::{AiUsage, Confidence, DataSource, EpochMs, TokenCounts, UsageWindowKind};

/// Sayfalı yanıtlarda okunacak en fazla sayfa.
const MAX_PAGES: usize = 10;
const DAY_MS: u64 = 86_400_000;

/// Kullanıcıya gösterilebilir hata. Anahtar ya da yanıt gövdesi içermez.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AdminError {
    #[error("{0}")]
    Status(String),
    #[error("Anthropic API'ye ulaşılamadı. İnternet bağlantısını kontrol edin.")]
    Network,
    #[error("Admin API yanıtı okunamadı: {0}")]
    Parse(String),
    #[error("HTTP istemcisi kurulamadı.")]
    Client,
}

/// Admin API istemcisi.
#[derive(Debug, Clone)]
pub struct AdminClient {
    http: reqwest::Client,
    base: String,
}

impl AdminClient {
    /// Gerçek uç (`https://api.anthropic.com`).
    pub fn new() -> Result<Self, AdminError> {
        Self::with_base(API_BASE)
    }

    /// Testlerde yerel bir sunucuya yönlendirmek için.
    pub fn with_base(base: &str) -> Result<Self, AdminError> {
        let mut b = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("Cova/", env!("CARGO_PKG_VERSION")));
        if base.starts_with("http://127.0.0.1") {
            b = b.no_proxy();
        }
        Ok(Self {
            http: b.build().map_err(|_| AdminError::Client)?,
            base: base.trim_end_matches('/').to_owned(),
        })
    }

    async fn get(&self, key: &str, path: &str) -> Result<String, AdminError> {
        let resp = self
            .http
            .get(format!("{}{path}", self.base))
            .header("x-api-key", key)
            .header("anthropic-version", API_VERSION)
            .send()
            .await
            .map_err(|_| AdminError::Network)?;
        let status = resp.status().as_u16();
        if !resp.status().is_success() {
            return Err(AdminError::Status(status_message(status)));
        }
        resp.text().await.map_err(|_| AdminError::Network)
    }

    async fn tokens(
        &self,
        key: &str,
        start: EpochMs,
        end: EpochMs,
        width: BucketWidth,
    ) -> Result<TokenCounts, AdminError> {
        let mut total = TokenCounts::default();
        let mut page: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let body = self
                .get(key, &usage_report_path(start, end, width, page.as_deref()))
                .await?;
            let p = parse_usage_report(&body).map_err(AdminError::Parse)?;
            total.add(&p.tokens);
            match p.next_page {
                Some(next) => page = Some(next),
                None => break,
            }
        }
        Ok(total)
    }

    async fn cost(&self, key: &str, start: EpochMs, end: EpochMs) -> Result<u64, AdminError> {
        let mut total = 0u64;
        let mut page: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let body = self
                .get(key, &cost_report_path(start, end, page.as_deref()))
                .await?;
            let p = parse_cost_report(&body).map_err(AdminError::Parse)?;
            total = total.saturating_add(p.usd_micros);
            match p.next_page {
                Some(next) => page = Some(next),
                None => break,
            }
        }
        Ok(total)
    }

    /// Son 5 saatin ve bu ayın okumaları.
    pub async fn fetch(&self, key: &str, now: EpochMs) -> Result<Vec<AiUsage>, AdminError> {
        let session_start = floor_to_hour(now.saturating_sub(5 * 3_600_000));
        let month_start = start_of_month(now);
        let next_month = start_of_month(month_start + 32 * DAY_MS);

        let session_tokens = self
            .tokens(key, session_start, now, BucketWidth::Hour)
            .await?;
        let month_tokens = self.tokens(key, month_start, now, BucketWidth::Day).await?;
        let month_cost = self.cost(key, month_start, now).await?;

        let mut session = AiUsage::new(
            CLAUDE_PROVIDER,
            UsageWindowKind::Session5h,
            DataSource::AdminApi,
            Confidence::Exact,
            now,
        );
        session.tokens = Some(session_tokens);
        let mut month = AiUsage::new(
            CLAUDE_PROVIDER,
            UsageWindowKind::Monthly,
            DataSource::AdminApi,
            Confidence::Exact,
            now,
        );
        month.tokens = Some(month_tokens);
        month.cost_usd_micros = Some(month_cost);
        month.resets_at_ms = Some(next_month);
        Ok(vec![session, month])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Her isteğe yola göre yanıt veren küçük bir HTTP/1.1 sunucusu.
    async fn serve(status: u16, seen: Arc<Mutex<Vec<String>>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let seen = seen.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
                    seen.lock().push(req);
                    let body = if path.contains("cost_report") {
                        r#"{"data":[{"results":[{"amount":"250","currency":"USD"}]}],"has_more":false}"#.to_owned()
                    } else if path.contains("page=p2") {
                        r#"{"data":[{"results":[{"uncached_input_tokens":1,"output_tokens":1}]}],"has_more":false}"#.to_owned()
                    } else {
                        r#"{"data":[{"results":[{"uncached_input_tokens":100,"output_tokens":40,"cache_read_input_tokens":7}]}],"has_more":true,"next_page":"p2"}"#.to_owned()
                    };
                    let reason = if status == 200 { "OK" } else { "Error" };
                    let resp = format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });
        format!("http://127.0.0.1:{}", addr.port())
    }

    /// 2026-12-15T10:20:30Z
    const NOW: u64 = 1_797_330_030_000;

    #[tokio::test]
    async fn fetches_session_month_and_cost_with_paging() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let base = serve(200, seen.clone()).await;
        let c = AdminClient::with_base(&base).unwrap();
        let usages = c.fetch("sk-ant-admin01-test", NOW).await.unwrap();
        assert_eq!(usages.len(), 2);
        let session = &usages[0];
        assert_eq!(session.window, UsageWindowKind::Session5h);
        assert_eq!(session.source, DataSource::AdminApi);
        // İki sayfa toplanır: 100+1 girdi, 40+1 çıktı.
        let t = session.tokens.unwrap();
        assert_eq!((t.input, t.output, t.cache_read), (101, 41, 7));
        let month = &usages[1];
        assert_eq!(month.window, UsageWindowKind::Monthly);
        assert_eq!(month.cost_usd_micros, Some(2_500_000));
        // 1 Ocak 2027 00:00 UTC
        assert_eq!(month.resets_at_ms, Some(1_798_761_600_000));

        let reqs = seen.lock();
        assert_eq!(reqs.len(), 5, "2 saatlik + 2 günlük sayfa + 1 maliyet");
        let first = reqs[0].to_ascii_lowercase();
        assert!(first.contains("x-api-key: sk-ant-admin01-test"));
        assert!(first.contains("anthropic-version: 2026-10-21"));
        assert!(first.contains("user-agent: cova/"));
        assert!(reqs[0].contains("starting_at=2026-12-15T05%3A00%3A00Z"));
        assert!(reqs[2].contains("bucket_width=1d"));
    }

    #[tokio::test]
    async fn http_errors_become_safe_messages() {
        let base = serve(401, Arc::new(Mutex::new(Vec::new()))).await;
        let c = AdminClient::with_base(&base).unwrap();
        let err = c.fetch("sk-ant-admin01-gizli", NOW).await.unwrap_err();
        let text = err.to_string();
        assert!(text.contains("401"));
        assert!(!text.contains("gizli"));
    }

    #[tokio::test]
    async fn unreachable_server_is_a_network_error() {
        // Dinlemeyen bir port.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let c = AdminClient::with_base(&format!("http://127.0.0.1:{port}")).unwrap();
        assert_eq!(c.fetch("k", NOW).await.unwrap_err(), AdminError::Network);
    }
}
