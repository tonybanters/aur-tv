use crate::package::AurPackage;
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::Deserialize;

const AUR_BASE_URL: &str = "https://aur.archlinux.org/rpc";

#[derive(Debug, Deserialize)]
struct AurResponse {
    #[serde(rename = "type")]
    response_type: String,
    resultcount: u32,
    results: Vec<AurPackage>,
}

pub struct AurClient {
    client: Client,
}

impl AurClient {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("aurman/0.1.0")
                .build()
                .expect("Failed to create HTTP client"),
        }
    }

    pub async fn get_package_info(&self, name: &str) -> Result<Option<AurPackage>> {
        let url = format!("{}?v=5&type=info&arg={}", AUR_BASE_URL, name);

        #[derive(serde::Deserialize)]
        struct InfoResponse {
            #[serde(rename = "type")]
            response_type: String,
            results: Vec<AurPackage>,
        }

        let response = self
            .client
            .get(&url)
            .send()
            .await?
            .json::<InfoResponse>()
            .await?;

        Ok(response.results.into_iter().next())
    }

    pub async fn info(&self, package_names: &[String]) -> Result<Vec<AurPackage>> {
        if package_names.is_empty() {
            return Ok(Vec::new());
        }

        let args = package_names.join("&arg[]=");
        let url = format!("{}?v=5&type=info&arg[]={}", AUR_BASE_URL, args);

        let response = self
            .client
            .get(&url)
            .send()
            .await?
            .json::<AurResponse>()
            .await?;

        if response.response_type != "multiinfo" {
            return Err(anyhow!("Invalid response type: {}", response.response_type));
        }

        Ok(response.results)
    }

    pub async fn get_updates(&self) -> Result<Vec<AurPackage>> {
        // TODO: Compare with locally installed AUR packages
        // For now, return empty list
        Ok(Vec::new())
    }
}
