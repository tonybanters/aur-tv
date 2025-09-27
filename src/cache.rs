use crate::package::AurPackage;
use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const PACKAGES_URL: &str = "https://aur.archlinux.org/packages.gz";
const AUR_RPC_URL: &str = "https://aur.archlinux.org/rpc";
const CACHE_DIR: &str = ".cache/aur-tv";
const CACHE_FILE: &str = "packages.json";
const CACHE_MAX_AGE_HOURS: u64 = 24; // Refresh daily

#[derive(Serialize, Deserialize)]
struct CacheData {
    packages: Vec<AurPackage>,
    last_updated: u64,
}

pub struct PackageCache {
    cache_path: PathBuf,
    client: Client,
}

impl PackageCache {
    pub fn new() -> Result<Self> {
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let cache_dir = home_dir.join(CACHE_DIR);
        fs::create_dir_all(&cache_dir)?;

        Ok(Self {
            cache_path: cache_dir.join(CACHE_FILE),
            client: Client::builder().user_agent("aur-tv/0.1.0").build()?,
        })
    }

    pub async fn get_packages(&self) -> Result<Vec<AurPackage>> {
        if self.is_cache_fresh()? {
            println!("Loading packages from cache...");
            self.load_from_cache()
        } else {
            println!("Downloading fresh package data...");
            let packages = self.download_all_packages().await?;
            self.save_to_cache(&packages)?;
            Ok(packages)
        }
    }

    fn is_cache_fresh(&self) -> Result<bool> {
        if !self.cache_path.exists() {
            return Ok(false);
        }

        let cache_data: CacheData = serde_json::from_str(&fs::read_to_string(&self.cache_path)?)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let age_hours = (now - cache_data.last_updated) / 3600;

        Ok(age_hours < CACHE_MAX_AGE_HOURS)
    }

    fn load_from_cache(&self) -> Result<Vec<AurPackage>> {
        let cache_data: CacheData = serde_json::from_str(&fs::read_to_string(&self.cache_path)?)?;
        Ok(cache_data.packages)
    }

    fn save_to_cache(&self, packages: &[AurPackage]) -> Result<()> {
        let cache_data = CacheData {
            packages: packages.to_vec(),
            last_updated: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        };

        fs::write(&self.cache_path, serde_json::to_string(&cache_data)?)?;
        Ok(())
    }

    async fn download_all_packages(&self) -> Result<Vec<AurPackage>> {
        // Step 1: Get list of all package names
        println!("Downloading package list...");
        let package_names = self.get_package_names().await?;
        println!("Found {} packages", package_names.len());

        // Step 2: Fetch package details in batches (AUR API limit is ~200 per request)
        let mut all_packages = Vec::new();
        let batch_size = 100; // Conservative batch size

        for (i, chunk) in package_names.chunks(batch_size).enumerate() {
            println!(
                "Fetching batch {}/{}",
                i + 1,
                (package_names.len() + batch_size - 1) / batch_size
            );

            let mut packages = self.get_package_info(chunk).await?;
            all_packages.append(&mut packages);

            // Rate limiting - wait between requests
            tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
        }

        Ok(all_packages)
    }

    async fn get_package_names(&self) -> Result<Vec<String>> {
        let response = self.client.get(PACKAGES_URL).send().await?.bytes().await?;

        // Decompress gzip data
        use flate2::read::GzDecoder;
        use std::io::Read;

        let mut decoder = GzDecoder::new(&response[..]);
        let mut contents = String::new();
        decoder.read_to_string(&mut contents)?;

        // Parse package names (one per line)
        Ok(contents
            .lines()
            .map(|line| line.trim().to_string())
            .collect())
    }

    async fn get_package_info(&self, package_names: &[String]) -> Result<Vec<AurPackage>> {
        if package_names.is_empty() {
            return Ok(Vec::new());
        }

        let args = package_names.join("&arg[]=");
        let url = format!("{}?v=5&type=info&arg[]={}", AUR_RPC_URL, args);

        #[derive(Deserialize)]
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

        if response.response_type != "multiinfo" {
            return Ok(Vec::new());
        }

        Ok(response.results)
    }
}
