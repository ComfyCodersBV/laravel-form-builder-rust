use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use laravel::validation::Rule;

const MAX_RULES: usize = 256;

type Compiled = Result<Rule, String>;

static RULES: LazyLock<Mutex<HashMap<String, Compiled>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn compiled(key: String, compile: impl FnOnce() -> Compiled) -> Compiled {
    if let Some(found) = RULES.lock().ok().and_then(|rules| rules.get(&key).cloned()) {
        return found;
    }

    let result = compile();

    if let Ok(mut rules) = RULES.lock() {
        if rules.len() >= MAX_RULES {
            rules.clear();
        }

        rules.insert(key, result.clone());
    }

    result
}
