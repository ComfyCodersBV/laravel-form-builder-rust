const PRESENCE_RULES: [&str; 4] = ["filled", "nullable", "required", "sometimes"];

const CONDITIONAL_REQUIRED_RULES: [&str; 8] = [
    "required_if",
    "required_if_accepted",
    "required_if_declined",
    "required_unless",
    "required_with",
    "required_with_all",
    "required_without",
    "required_without_all",
];

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldRule {
    Named(String),
}

impl FieldRule {
    pub fn as_named(&self) -> Option<&str> {
        match self {
            Self::Named(rule) => Some(rule),
        }
    }

    pub(crate) fn exclude_unless(field: &str, values: &[String]) -> Self {
        let parameters: Vec<String> = std::iter::once(field)
            .chain(values.iter().map(String::as_str))
            .map(rule_parameter)
            .collect();

        Self::Named(format!("exclude_unless:{}", parameters.join(",")))
    }

    fn is_leading(&self) -> bool {
        self.as_named()
            .is_some_and(|rule| rule == "bail" || rule == "exclude" || rule.starts_with("exclude_"))
    }

    fn is_presence(&self) -> bool {
        self.as_named().is_some_and(|rule| {
            let name = rule.split_once(':').map_or(rule, |(name, _)| name);

            PRESENCE_RULES.contains(&rule) || CONDITIONAL_REQUIRED_RULES.contains(&name)
        })
    }
}

impl From<&str> for FieldRule {
    fn from(rule: &str) -> Self {
        Self::Named(rule.to_owned())
    }
}

impl From<String> for FieldRule {
    fn from(rule: String) -> Self {
        Self::Named(rule)
    }
}

fn rule_parameter(parameter: &str) -> String {
    if !parameter.contains(',') && !parameter.contains('"') {
        return parameter.to_owned();
    }

    format!("\"{}\"", parameter.replace('"', "\"\""))
}

pub(crate) fn presence_first(rules: &[FieldRule]) -> Vec<&FieldRule> {
    let leading = rules.iter().filter(|rule| rule.is_leading());
    let presence = rules
        .iter()
        .filter(|rule| !rule.is_leading() && rule.is_presence());
    let rest = rules
        .iter()
        .filter(|rule| !rule.is_leading() && !rule.is_presence());

    leading.chain(presence).chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::{FieldRule, presence_first};

    #[test]
    fn it_quotes_exclusion_parameters_like_php() {
        let values = vec![
            "Paris, France".to_owned(),
            "say \"hi\"".to_owned(),
            "x".to_owned(),
        ];
        let rule = FieldRule::exclude_unless("city", &values);

        assert_eq!(
            rule.as_named(),
            Some("exclude_unless:city,\"Paris, France\",\"say \"\"hi\"\"\",x")
        );
    }

    fn ordered(rules: &[&str]) -> Vec<String> {
        let rules: Vec<FieldRule> = rules.iter().copied().map(FieldRule::from).collect();

        presence_first(&rules)
            .into_iter()
            .filter_map(FieldRule::as_named)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn it_puts_exclusions_and_bail_first_then_presence_rules() {
        assert_eq!(
            ordered(&[
                "string",
                "required_if:kind,other",
                "exclude_unless:kind,other",
                "bail",
                "nullable",
                "required_array_keys:a",
            ]),
            [
                "exclude_unless:kind,other",
                "bail",
                "required_if:kind,other",
                "nullable",
                "string",
                "required_array_keys:a",
            ]
        );
    }
}
