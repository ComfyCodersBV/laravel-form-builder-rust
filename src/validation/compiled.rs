use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use laravel::validation::regex::Regex;

const MAX_PATTERNS: usize = 256;

type Compiled = Result<Regex, String>;

static PATTERNS: LazyLock<Mutex<HashMap<String, Compiled>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn compiled(key: String, compile: impl FnOnce() -> Compiled) -> Compiled {
    if let Some(found) = PATTERNS
        .lock()
        .ok()
        .and_then(|patterns| patterns.get(&key).cloned())
    {
        return found;
    }

    let result = compile();

    if let Ok(mut patterns) = PATTERNS.lock() {
        if patterns.len() >= MAX_PATTERNS {
            patterns.clear();
        }

        patterns.insert(key, result.clone());
    }

    result
}
