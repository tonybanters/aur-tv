use anyhow::Result;
use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};
use reqwest::Client;
use std::process::Command;

const PACKAGES_URL: &str = "https://aur.archlinux.org/packages.gz";

pub struct SimplePackageList {
    package_names: Vec<String>,
    client: Client,
}

impl SimplePackageList {
    pub async fn new() -> Result<Self> {
        let mut list = Self {
            package_names: Vec::new(),
            client: Client::new(),
        };
        list.load_package_names().await?;
        Ok(list)
    }

    async fn load_package_names(&mut self) -> Result<()> {
        println!("Downloading package list...");
        let response = self.client.get(PACKAGES_URL).send().await?.bytes().await?;

        use flate2::read::GzDecoder;
        use std::io::Read;

        let mut decoder = GzDecoder::new(&response[..]);
        let mut contents = String::new();
        decoder.read_to_string(&mut contents)?;

        self.package_names = contents.lines().map(|s| s.trim().to_string()).collect();
        println!("Loaded {} package names", self.package_names.len());
        Ok(())
    }

    pub fn search_optimized(&self, query: &str) -> Vec<String> {
        if query.len() < 2 {
            return Vec::new();
        }

        let candidates: Vec<&String> = self
            .package_names
            .iter()
            .filter(|name| name.contains(&query[..2]))
            .collect();

        let matcher = SkimMatcherV2::default();
        let mut scored: Vec<(String, i64)> = candidates
            .into_iter()
            .filter_map(|name| {
                matcher
                    .fuzzy_match(name, query)
                    .map(|score| (name.clone(), score))
            })
            .collect();

        scored.sort_by(|a, b| b.1.cmp(&a.1));
        scored.into_iter().take(100).map(|(name, _)| name).collect()
    }
    pub fn search_with_fuzzy(&self, query: &str) -> Vec<String> {
        if query.len() < 2 {
            return Vec::new();
        }

        use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};
        let matcher = SkimMatcherV2::default();

        let mut scored: Vec<(String, i64)> = self
            .package_names
            .iter()
            .filter_map(|name| {
                matcher
                    .fuzzy_match(name, query)
                    .map(|score| (name.clone(), score))
            })
            .collect();

        scored.sort_by(|a, b| b.1.cmp(&a.1));
        scored.into_iter().take(100).map(|(name, _)| name).collect()
    }

    pub fn search_with_fzf(&self, query: &str) -> Vec<String> {
        println!("Searching for: '{}'", query);
        if query.is_empty() || query.len() < 2 {
            return Vec::new();
        }

        let input = self.package_names.join("\n");
        println!("About to call fzf...");

        let output = Command::new("fzf")
            .arg("--filter")
            .arg(query)
            .arg("--no-sort")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                if let Some(stdin) = child.stdin.as_mut() {
                    let _ = stdin.write_all(input.as_bytes());
                }
                child.wait_with_output()
            });

        println!("fzf call completed");

        match output {
            Ok(output) => String::from_utf8_lossy(&output.stdout)
                .lines()
                .take(100)
                .map(|s| s.to_string())
                .collect(),
            Err(_) => self
                .package_names
                .iter()
                .filter(|name| name.contains(query))
                .take(100)
                .cloned()
                .collect(),
        }
    }

    pub async fn get_package_details(
        &self,
        name: &str,
    ) -> Result<Option<crate::package::AurPackage>> {
        let url = format!("https://aur.archlinux.org/rpc?v=5&type=info&arg={}", name);

        #[derive(serde::Deserialize)]
        struct InfoResponse {
            results: Vec<crate::package::AurPackage>,
        }

        let response: InfoResponse = self.client.get(&url).send().await?.json().await?;
        Ok(response.results.into_iter().next())
    }
}
