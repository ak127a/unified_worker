use anyhow::{Result, anyhow};
use reqwest::Client;
use std::process::{Command, Stdio};
use std::time::Duration;
use uw_shared::*;

#[derive(Clone)]
pub struct ApiClient {
    base_url: String,
    http: Client,
}

impl ApiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("reqwest client");
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            http,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn health(&self) -> bool {
        self.http
            .get(format!("{}/api/health", self.base_url))
            .timeout(Duration::from_millis(800))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    /// Ensures the constant background server `unified-worker-server` is running.
    /// If not reachable, spawns it detached next to the UI binary (or via PATH).
    pub async fn ensure_daemon_running(&self) {
        if self.health().await {
            return;
        }
        let sibling = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("unified-worker-server")));

        let bin = sibling
            .filter(|p| p.is_file())
            .unwrap_or_else(|| std::path::PathBuf::from("unified-worker-server"));

        let _ = Command::new(bin)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if self.health().await {
                break;
            }
        }
    }

    pub async fn get_status(&self) -> Result<DaemonStatus> {
        let r = self
            .http
            .get(format!("{}/api/status", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn get_config(&self) -> Result<AppConfig> {
        let r = self
            .http
            .get(format!("{}/api/config", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn save_config(&self, cfg: &AppConfig) -> Result<AppConfig> {
        let r = self
            .http
            .put(format!("{}/api/config", self.base_url))
            .json(cfg)
            .send()
            .await?;
        if !r.status().is_success() {
            return Err(anyhow!("Failed to save config: {}", r.text().await.unwrap_or_default()));
        }
        Ok(r.json().await?)
    }

    pub async fn test_slack(
        &self,
        slack_token_dir: String,
        slack_workspace_url: Option<String>,
    ) -> Result<TestSlackResponse> {
        let r = self
            .http
            .post(format!("{}/api/config/test-slack", self.base_url))
            .json(&TestSlackRequest {
                slack_token_dir,
                slack_workspace_url,
            })
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn test_logseq(&self, logseq_journal_dir: String) -> Result<TestLogseqResponse> {
        let r = self
            .http
            .post(format!("{}/api/config/test-logseq", self.base_url))
            .json(&TestLogseqRequest { logseq_journal_dir })
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn list_models(&self) -> Result<Vec<String>> {
        let r = self
            .http
            .get(format!("{}/api/models", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn list_tasks(&self) -> Result<Vec<Task>> {
        let r = self
            .http
            .get(format!("{}/api/tasks", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn create_task(&self, req: &CreateTaskRequest) -> Result<Task> {
        let r = self
            .http
            .post(format!("{}/api/tasks", self.base_url))
            .json(req)
            .send()
            .await?;
        if !r.status().is_success() {
            return Err(anyhow!("{}", r.text().await.unwrap_or_default()));
        }
        Ok(r.json().await?)
    }

    pub async fn delete_task(&self, id: &str) -> Result<()> {
        self.http
            .delete(format!("{}/api/tasks/{id}", self.base_url))
            .send()
            .await?;
        Ok(())
    }

    pub async fn start_task(&self, id: &str) -> Result<Task> {
        let r = self
            .http
            .post(format!("{}/api/tasks/{id}/start", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn respond_task(
        &self,
        id: &str,
        action: HumanAction,
        instructions: Option<String>,
    ) -> Result<Task> {
        let r = self
            .http
            .post(format!("{}/api/tasks/{id}/respond", self.base_url))
            .json(&RespondTaskRequest {
                action,
                instructions,
            })
            .send()
            .await?;
        if !r.status().is_success() {
            return Err(anyhow!("{}", r.text().await.unwrap_or_default()));
        }
        Ok(r.json().await?)
    }

    pub async fn abort_task(&self, id: &str) -> Result<()> {
        self.http
            .post(format!("{}/api/tasks/{id}/abort", self.base_url))
            .send()
            .await?;
        Ok(())
    }

    pub async fn send_slack_reply(
        &self,
        id: &str,
        message: String,
        mark_done: bool,
    ) -> Result<SlackReplyResponse> {
        let r = self
            .http
            .post(format!("{}/api/tasks/{id}/slack-reply", self.base_url))
            .json(&SlackReplyRequest {
                message,
                mark_done: Some(mark_done),
                confirmed: true,
            })
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn mark_task_done(&self, id: &str) -> Result<Task> {
        let r = self
            .http
            .post(format!("{}/api/tasks/{id}/mark-done", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn get_task_session(&self, id: &str) -> Result<TaskSessionView> {
        let r = self
            .http
            .get(format!("{}/api/tasks/{id}/session", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn send_session_message(&self, id: &str, message: String) -> Result<()> {
        let r = self
            .http
            .post(format!("{}/api/tasks/{id}/session/message", self.base_url))
            .json(&SessionMessageRequest {
                message,
                from_task_id: None,
            })
            .send()
            .await?;
        if !r.status().is_success() {
            return Err(anyhow!("{}", r.text().await.unwrap_or_default()));
        }
        Ok(())
    }

    pub async fn trigger_sync(&self) -> Result<SyncResponse> {
        let r = self
            .http
            .post(format!("{}/api/sync", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }

    pub async fn seed_demo(&self) -> Result<Vec<Task>> {
        let r = self
            .http
            .post(format!("{}/api/demo/seed", self.base_url))
            .send()
            .await?;
        Ok(r.json().await?)
    }
}
