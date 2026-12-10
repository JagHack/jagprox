//! Port of `aliasManager.js`: chat command aliases (`/bw4` → `/play bedwars_four_four`)
//! from `aliases.json`, which the launcher's Aliases page edits. Reloaded on change.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde_json::Value;

use crate::log::log;

pub const DEFAULT_ALIASES: &str = include_str!("../../../aliases.json");

#[derive(Clone)]
pub struct Aliases {
    path: PathBuf,
    map: Arc<RwLock<HashMap<String, String>>>,
}

/// Lowercases keys and drops non-string values.
fn normalize(value: &Value) -> HashMap<String, String> {
    value
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.to_lowercase(), v.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn parse(text: &str) -> Result<HashMap<String, String>, serde_json::Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(normalize(&serde_json::from_str::<Value>(text)?))
}

/// The aliases in `data_dir/aliases.json`, sorted, for the launcher's alias lists.
/// Empty if the file is missing or invalid.
pub fn list(data_dir: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(data_dir.join("aliases.json")).unwrap_or_default();
    let mut pairs: Vec<_> = parse(&text).unwrap_or_default().into_iter().collect();
    pairs.sort();
    pairs
}

impl Aliases {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("aliases.json");
        let aliases = Self {
            path,
            map: Arc::new(RwLock::new(HashMap::new())),
        };
        if !aliases.path.exists() {
            log("aliases.json not found. Creating it from the defaults.");
            let _ = crate::file_util::write_file_atomic(&aliases.path, DEFAULT_ALIASES);
        }
        aliases.reload();
        aliases
    }

    /// Fixed aliases for tests.
    pub fn from_map(map: HashMap<String, String>) -> Self {
        Self {
            path: PathBuf::new(),
            map: Arc::new(RwLock::new(map)),
        }
    }

    fn reload(&self) {
        match std::fs::read_to_string(&self.path)
            .map_err(|e| e.to_string())
            .and_then(|t| parse(&t).map_err(|e| e.to_string()))
        {
            Ok(map) => {
                log(format!(
                    "Successfully loaded {} aliases from aliases.json.",
                    map.len()
                ));
                *self.map.write().unwrap_or_else(|e| e.into_inner()) = map;
            }
            // Keep the previous aliases if the file is mid-edit or invalid.
            Err(e) => log(format!("[ERROR] Failed to load or parse aliases.json: {e}")),
        }
    }

    /// The target of an alias (case-insensitive). Words after an alias are passed
    /// on: with `/w` → `/msg`, `/w Bob hi` becomes `/msg Bob hi`.
    pub fn get(&self, message: &str) -> Option<String> {
        let lower = message.to_lowercase();
        let map = self.map.read().unwrap_or_else(|e| e.into_inner());
        if let Some(target) = map.get(&lower) {
            return Some(target.clone());
        }
        map.iter()
            .filter(|(k, _)| {
                lower.starts_with(k.as_str())
                    && lower
                        .get(k.len()..)
                        .is_some_and(|rest| rest.starts_with(' '))
            })
            .max_by_key(|(k, _)| k.len())
            .and_then(|(k, target)| Some(format!("{target}{}", message.get(k.len()..)?)))
    }

    /// Every alias, sorted.
    pub fn all(&self) -> Vec<(String, String)> {
        let map = self.map.read().unwrap_or_else(|e| e.into_inner());
        let mut pairs: Vec<_> = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        pairs.sort();
        pairs
    }

    /// Adds or replaces (`Some`) or removes (`None`) an alias and saves aliases.json.
    /// Refuses to touch a file that doesn't parse, so a hand edit is never lost.
    pub fn set(&self, alias: &str, target: Option<&str>) -> Result<(), String> {
        let alias = alias.to_lowercase();
        let mut map = self.map.write().unwrap_or_else(|e| e.into_inner());
        if !self.path.as_os_str().is_empty() {
            let text = std::fs::read_to_string(&self.path).unwrap_or_else(|_| "{}".into());
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            let mut file = match serde_json::from_str::<Value>(text) {
                Ok(Value::Object(file)) => file,
                _ => return Err("aliases.json is not valid JSON; fix or delete it first".into()),
            };
            file.retain(|k, _| k.to_lowercase() != alias);
            if let Some(target) = target {
                file.insert(alias.clone(), Value::String(target.to_string()));
            }
            let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
            crate::file_util::write_file_atomic(&self.path, &json).map_err(|e| e.to_string())?;
        }
        match target {
            Some(target) => map.insert(alias, target.to_string()),
            None => map.remove(&alias),
        };
        Ok(())
    }

    /// Reloads when the launcher saves new aliases.
    pub fn watch(&self) -> tokio::task::JoinHandle<()> {
        let aliases = self.clone();
        crate::file_util::watch_file(self.path.clone(), move || aliases.reload())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_lowercased_and_bom_is_ignored() {
        let map = parse("\u{feff}{\"/BW4\": \"/play bedwars_four_four\", \"/x\": 5}").unwrap();
        assert_eq!(
            map.get("/bw4").map(String::as_str),
            Some("/play bedwars_four_four")
        );
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn extra_words_are_passed_on_to_the_longest_alias() {
        let aliases = Aliases::from_map(HashMap::from([
            ("/w".to_string(), "/msg".to_string()),
            ("/w x".to_string(), "/play x".to_string()),
        ]));
        assert_eq!(aliases.get("/W Bob hi").as_deref(), Some("/msg Bob hi"));
        assert_eq!(aliases.get("/w x").as_deref(), Some("/play x"));
        assert_eq!(aliases.get("/w x 2").as_deref(), Some("/play x 2"));
        assert_eq!(aliases.get("/wx"), None);
        aliases.set("/W", None).unwrap();
        assert_eq!(aliases.get("/w Bob"), None);
    }

    #[test]
    fn default_aliases_parse() {
        assert!(!parse(DEFAULT_ALIASES).unwrap().is_empty());
    }
}
