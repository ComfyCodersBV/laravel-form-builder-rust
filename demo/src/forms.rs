use serde_json::json;
use tranquil_tools_form_builder::{
    Checkbox, Color, Email, FormConfig, FormDefinition, Hidden, Number, Password, Text, Textarea,
    Toggle,
};

pub struct ProfileForm;

impl FormDefinition for ProfileForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(
                Text::make("name")
                    .label("Name")
                    .required(true)
                    .max_length(100),
            )
            .field(Email::make("email").label("Email").required(true))
            .field(
                Textarea::make("bio")
                    .label("About you")
                    .rows(4)
                    .help("Shown on your public profile.")
                    .column_span_full(),
            )
            .field(Number::make("age").label("Age").min_value(0).max_value(150))
            .field(
                Password::make("password")
                    .label("New password")
                    .stored(true)
                    .removable(true),
            )
            .field(Checkbox::make("newsletter").checkbox_label("Send me the newsletter"))
            .field(Toggle::make("public").label("Public profile").on(true))
            .field(
                Color::make("favourite_colour")
                    .label("Favourite colour")
                    .default("#4f46e5"),
            )
            .field(Hidden::make("timezone").default("Europe/Amsterdam"))
            .action("/profile")
            .method("PUT")
            .columns(2)
            .fill(json!({
                "name": "Ada Lovelace",
                "email": "ada@example.com",
            }))
    }
}
