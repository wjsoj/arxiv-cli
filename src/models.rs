use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paper {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub abstract_text: Option<String>,
    pub categories: Vec<String>,
    pub submitted: Option<String>,
    pub abs_url: String,
    pub pdf_url: String,
}

impl Paper {
    pub fn abs_url(id: &str) -> String {
        format!("https://arxiv.org/abs/{id}")
    }
    pub fn pdf_url(id: &str) -> String {
        format!("https://arxiv.org/pdf/{id}")
    }
}
