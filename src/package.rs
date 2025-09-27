use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AurPackage {
    #[serde(rename = "Name")]
    pub name: String,

    #[serde(rename = "Version")]
    pub version: String,

    #[serde(rename = "Description")]
    pub description: Option<String>,

    #[serde(rename = "Maintainer")]
    pub maintainer: Option<String>,

    #[serde(rename = "NumVotes")]
    pub votes: u32,

    #[serde(rename = "Popularity")]
    pub popularity: f64,

    #[serde(rename = "OutOfDate")]
    pub out_of_date: Option<u64>,

    #[serde(rename = "URL")]
    pub url: Option<String>,

    #[serde(rename = "URLPath")]
    pub url_path: String,
}

impl AurPackage {
    pub fn display_name(&self) -> String {
        format!("{} {}", self.name, self.version)
    }

    pub fn is_out_of_date(&self) -> bool {
        self.out_of_date.is_some()
    }

    pub fn short_description(&self, max_len: usize) -> String {
        match &self.description {
            Some(desc) if desc.len() > max_len => {
                format!("{}...", &desc[..max_len.saturating_sub(3)])
            }
            Some(desc) => desc.clone(),
            None => "No description".to_string(),
        }
    }

    pub fn clone_url(&self) -> String {
        format!("https://aur.archlinux.org{}.git", self.url_path)
    }
}
