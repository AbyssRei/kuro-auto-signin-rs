use crate::models::KuroError;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct IniDoc {
    sections: HashMap<String, HashMap<String, String>>,
}

impl IniDoc {
    pub fn load_from_file(path: &Path) -> Result<Self, KuroError> {
        let text = fs::read_to_string(path)
            .map_err(|e| KuroError::Other(format!("读取 INI 失败: {e}")))?;
        Ok(Self::parse(&text))
    }

    pub fn parse(text: &str) -> Self {
        let mut doc = IniDoc::default();
        let mut current = String::new();

        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                current = line[1..line.len() - 1].trim().to_string();
                continue;
            }

            let (k, v) = if let Some((k, v)) = line.split_once('=') {
                (k, v)
            } else if let Some((k, v)) = line.split_once(':') {
                (k, v)
            } else {
                continue;
            };

            let key = k.trim().to_string();
            let val = v.trim().to_string();

            doc.sections
                .entry(current.clone())
                .or_default()
                .insert(key, val);
        }

        doc
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .get(section)
            .and_then(|m| m.get(key))
            .map(|s| s.as_str())
    }

    pub fn section(&self, section: &str) -> Option<&HashMap<String, String>> {
        self.sections.get(section)
    }
}

pub fn parse_bool(s: &str) -> Option<bool> {
    let v = s.trim().to_lowercase();
    match v.as_str() {
        "1" | "true" | "yes" | "y" | "on" => Some(true),
        "0" | "false" | "no" | "n" | "off" => Some(false),
        _ => None,
    }
}
