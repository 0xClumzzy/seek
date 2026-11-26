//! Data layer: parses the bundled companies.json dataset.

use serde::Deserialize;

pub const COMPANIES_JSON: &str = include_str!("../companies.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Db {
    pub schema: serde_json::Value,
    #[serde(rename = "lastVerified")]
    pub last_verified: String,
    pub companies: Vec<Company>,
    #[serde(rename = "unverifiedNames")]
    pub unverified_names: Vec<String>,
    pub portals: Vec<Portal>,
    #[serde(rename = "governmentPrograms")]
    pub government_programs: Vec<serde_json::Value>,
    pub applying: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Company {
    pub slug: String,
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub sector: Vec<String>,
    #[serde(default)]
    pub location: Vec<String>,
    #[serde(default)]
    pub ownership: Option<String>,
    #[serde(default)]
    pub website: Option<String>,
    #[serde(default, rename = "careersUrl")]
    pub careers_url: Option<String>,
    #[serde(default, rename = "applyEmail")]
    pub apply_email: Option<String>,
    #[serde(default, rename = "attachmentNotes")]
    pub attachment_notes: Option<String>,
    #[serde(default, rename = "citizensOnly")]
    pub citizens_only: Option<bool>,
    #[serde(default, rename = "docsRequired")]
    pub docs_required: Option<Vec<String>>,
    #[serde(default, rename = "offersAttachment")]
    pub offers_attachment: Option<bool>,
    #[serde(default, rename = "offersInternship")]
    pub offers_internship: Option<bool>,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default, rename = "lastVerified")]
    pub last_verified: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Portal {
    pub name: String,
    pub url: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

impl Company {
    pub fn matches(&self, query: &str) -> bool {
        let q = query.to_lowercase();
        if q.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(&q)
            || self.slug.contains(&q)
            || self.category.contains(&q)
            || self.sector.iter().any(|s| s.to_lowercase().contains(&q))
            || self.location.iter().any(|l| l.to_lowercase().contains(&q))
            || self
                .notes
                .as_deref()
                .map(|n| n.to_lowercase().contains(&q))
                .unwrap_or(false)
            || self
                .attachment_notes
                .as_deref()
                .map(|n| n.to_lowercase().contains(&q))
                .unwrap_or(false)
    }

    pub fn location_label(&self) -> String {
        if self.location.is_empty() {
            "\u{2014}".to_string()
        } else {
            self.location.join(", ")
        }
    }
}

pub fn load() -> Db {
    serde_json::from_str(COMPANIES_JSON).expect("bundled companies.json must parse")
}

/// Re-read the dataset from disk, preferring (in order): `$BWTECH_DATA`,
/// app-local `companies.json`, then the sibling CLI source
/// `bw-tech-attach/data/companies.json`. Returns the parsed DB and the path
/// it came from. Never silently falls back: callers decide what to do on Err.
pub fn load_from_disk() -> Result<(Db, String), String> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("BWTECH_DATA") {
        candidates.push(std::path::PathBuf::from(p));
    }
    candidates.push(std::path::PathBuf::from("companies.json"));
    candidates.push(std::path::PathBuf::from(
        "/home/clumzzy/bw-tech-attach/data/companies.json",
    ));
    for path in &candidates {
        if !path.exists() {
            continue;
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: read error: {e}", path.display()))?;
        let db: Db = serde_json::from_str(&raw)
            .map_err(|e| format!("{}: parse error: {e}", path.display()))?;
        return Ok((db, path.display().to_string()));
    }
    Err(format!(
        "no companies.json found in: {}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_dataset_parses() {
        let db = load();
        assert!(db.companies.len() >= 150, "expected a broad company list");
        assert!(!db.portals.is_empty());
    }

    #[test]
    fn known_companies_present() {
        let db = load();
        for slug in ["fnb-botswana", "orange-botswana", "mascom", "btc"] {
            assert!(
                db.companies.iter().any(|c| c.slug == slug),
                "missing company {slug}"
            );
        }
    }

    #[test]
    fn matching_is_case_insensitive() {
        let db = load();
        let fnb = db.companies.iter().find(|c| c.slug == "fnb-botswana").unwrap();
        assert!(fnb.matches("FNB"));
        assert!(fnb.matches("banking") || fnb.matches("bank"));
        assert!(!fnb.matches("zzzznotfound"));
    }
}
