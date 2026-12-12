use anyhow::{Result, bail, ensure};

#[derive(Debug, Clone)]
pub struct InstagramRuntimeConfig {
    api_version: String,
    webhook_verify_token: String,
    app_secret: String,
}

impl InstagramRuntimeConfig {
    pub fn new(
        api_version: String,
        webhook_verify_token: String,
        app_secret: String,
    ) -> Result<Self> {
        if !api_version.starts_with('v')
            || !api_version[1..]
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
        {
            bail!("Invalid INSTAGRAM_API_VERSION");
        }

        ensure!(
            !webhook_verify_token.trim().is_empty(),
            "INSTAGRAM_WEBHOOK_VERIFY_TOKEN cannot be empty"
        );
        ensure!(
            !app_secret.trim().is_empty(),
            "INSTAGRAM_APP_SECRET cannot be empty"
        );

        Ok(Self {
            api_version,
            webhook_verify_token,
            app_secret,
        })
    }

    pub fn api_version(&self) -> &str {
        &self.api_version
    }

    pub fn webhook_verify_token(&self) -> &str {
        &self.webhook_verify_token
    }

    pub fn app_secret(&self) -> &str {
        &self.app_secret
    }
}
