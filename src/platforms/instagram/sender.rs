use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

use crate::{core::message::OutgoingMessage, platforms::sender::PlatformSender};

use super::{
    accounts::{InstagramAccount, InstagramAccountManager},
    config::InstagramRuntimeConfig,
};

pub struct InstagramSender {
    client: Client,
    api_version: String,
    accounts: Arc<InstagramAccountManager>,
}

impl InstagramSender {
    pub fn new(
        accounts: Arc<InstagramAccountManager>,
        config: &InstagramRuntimeConfig,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .context("Failed to create Instagram HTTP client")?;

        Ok(Self {
            client,
            api_version: config.api_version().to_string(),
            accounts,
        })
    }

    pub async fn send(&self, message: &OutgoingMessage) -> Result<Value> {
        if message.platform != "instagram" {
            bail!("InstagramSender cannot send platform: {}", message.platform);
        }

        let account = self.accounts.get(&message.account_id)?;
        self.send_with_account(account, message).await
    }

    async fn send_with_account(
        &self,
        account: &InstagramAccount,
        message: &OutgoingMessage,
    ) -> Result<Value> {
        if message.account_id != account.account_id {
            bail!("Message account ID does not match selected Instagram account");
        }

        if message.recipient_id.trim().is_empty() {
            bail!("Instagram recipient ID is empty");
        }

        if message.text.trim().is_empty() {
            bail!("Instagram message text is empty");
        }

        let url = format!(
            "https://graph.facebook.com/{}/{}/messages",
            self.api_version, account.account_id
        );

        let payload = json!({
            "recipient": {
                "id": message.recipient_id
            },
            "message": {
                "text": message.text
            }
        });

        let response = self
            .client
            .post(url)
            .bearer_auth(account.access_token())
            .json(&payload)
            .send()
            .await
            .context("Failed to send Instagram API request")?;

        let status = response.status();
        let body = response
            .text()
            .await
            .context("Failed to read Instagram API response")?;

        let result: Value =
            serde_json::from_str(&body).unwrap_or_else(|_| json!({ "raw_response": body }));

        if !status.is_success() {
            bail!("Instagram API returned HTTP {}: {}", status, result);
        }

        if result.get("error").is_some() {
            bail!("Instagram API returned an error: {}", result);
        }

        Ok(result)
    }
}

#[async_trait]
impl PlatformSender for InstagramSender {
    fn platform_name(&self) -> &'static str {
        "instagram"
    }

    async fn send(&self, message: &OutgoingMessage) -> Result<()> {
        InstagramSender::send(self, message).await.map(|_| ())
    }
}
