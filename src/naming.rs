pub(crate) fn snake_case(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_lowercase())
    {
        return value.to_owned();
    }

    let mut characters: Vec<char> = value
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();

    if let Some(first) = characters.first_mut() {
        *first = first.to_ascii_uppercase();
    }

    let mut snake = String::with_capacity(characters.len() + 4);

    for (index, character) in characters.iter().enumerate() {
        snake.push(*character);

        if characters
            .get(index + 1)
            .is_some_and(char::is_ascii_uppercase)
        {
            snake.push('_');
        }
    }

    snake.to_lowercase()
}

pub(crate) fn studly_case(value: &str) -> String {
    value
        .split('_')
        .map(|word| {
            let mut characters = word.chars();

            characters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + characters.as_str()
            })
        })
        .collect()
}

pub(crate) fn type_basename(type_name: &str) -> &str {
    let path = type_name
        .split_once('<')
        .map_or(type_name, |(path, _)| path);

    path.rsplit_once("::").map_or(path, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::{snake_case, studly_case, type_basename};

    #[test]
    fn it_studly_cases_like_laravels_str_studly() {
        assert_eq!(studly_case("contact_form"), "ContactForm");
        assert_eq!(studly_case("contactForm"), "ContactForm");
        assert_eq!(studly_case("ContactForm"), "ContactForm");
        assert_eq!(studly_case("_contact__form_"), "ContactForm");
    }

    #[test]
    fn it_snake_cases_like_laravels_str_snake() {
        assert_eq!(snake_case("ProfileForm"), "profile_form");
        assert_eq!(snake_case("HTMLForm"), "h_t_m_l_form");
        assert_eq!(snake_case("Profile_Form"), "profile__form");
        assert_eq!(snake_case("profile"), "profile");
        assert_eq!(snake_case(""), "");
    }

    #[test]
    fn it_takes_the_last_path_segment_of_a_type_name() {
        assert_eq!(type_basename("app::forms::ProfileForm"), "ProfileForm");
        assert_eq!(type_basename("app::Wrapper<app::Inner>"), "Wrapper");
        assert_eq!(type_basename("ProfileForm"), "ProfileForm");
    }
}
