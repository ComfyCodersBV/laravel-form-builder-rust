use serde_json::json;
use tranquil_tools_form_builder::{
    Checkbox, Checkboxes, Color, Date, DateTime, Email, FormConfig, FormDefinition, Hidden, Money,
    Number, Password, Select, Tags, Text, Textarea, Time, Toggle, Wysiwyg,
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
            .field(
                Date::make("birthday")
                    .label("Birthday")
                    .min_date("1900-01-01")
                    .max_date("2026-12-31")
                    .validate_bounds(true),
            )
            .field(
                Time::make("call_from")
                    .label("Call me from")
                    .min("08:00")
                    .max("18:00"),
            )
            .field(
                DateTime::make("next_call_at")
                    .label("Next call")
                    .disabled_weekdays([0, 6]),
            )
            .field(
                Select::make("country")
                    .label("Country")
                    .options(json!({ "nl": "Netherlands", "be": "Belgium" }))
                    .required(true),
            )
            .field(
                Select::make("city")
                    .label("City")
                    .options_for(
                        "country",
                        json!({
                            "nl": { "ams": "Amsterdam", "rtm": "Rotterdam" },
                            "be": [
                                { "id": "bru", "name": "Brussels" },
                                { "id": "lie", "name": "Liège", "disabled": true },
                            ],
                        }),
                    )
                    .required(true),
            )
            .field(
                Checkboxes::make("contact_by")
                    .label("Contact me by")
                    .options(json!({ "email": "Email", "phone": "Phone" }))
                    .inline(true),
            )
            .field(
                Tags::make("interests")
                    .label("Interests")
                    .max(5)
                    .column_span_full(),
            )
            .field(
                Money::make("hourly_rate_cents")
                    .label("Hourly rate")
                    .min_value(10)
                    .max_value(500),
            )
            .field(
                Wysiwyg::make("signature")
                    .label("Email signature")
                    .profile("email")
                    .column_span_full(),
            )
            .action("/profile")
            .method("PUT")
            .columns(2)
            .fill(json!({
                "name": "Ada Lovelace",
                "email": "ada@example.com",
            }))
    }
}
