use serde_json::json;
use tranquil_tools_form_builder::{
    Button, Checkbox, Checkboxes, Color, Date, DateTime, DeleteButton, Email, File, Files,
    FormConfig, FormDefinition, Hidden, Money, Number, Password, Radio, Recaptcha, Repeater,
    Section, Select, Step, Submit, Tags, Text, Textarea, Time, Toggle, Wysiwyg,
};

pub struct ProfileForm;

impl FormDefinition for ProfileForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(
                Section::make("account")
                    .title("Account")
                    .columns(2)
                    .field(
                        Text::make("name")
                            .label("Name")
                            .required(true)
                            .max_length(100),
                    )
                    .field(Email::make("email").label("Email").required(true))
                    .field(
                        Password::make("password")
                            .label("New password")
                            .stored(true)
                            .removable(true),
                    ),
            )
            .field(
                Section::make("about")
                    .title("About you")
                    .columns(2)
                    .field(
                        Textarea::make("bio")
                            .label("About you")
                            .rows(4)
                            .help("Shown on your public profile.")
                            .column_span_full(),
                    )
                    .field(Number::make("age").label("Age").min_value(0).max_value(150))
                    .field(
                        Date::make("birthday")
                            .label("Birthday")
                            .min_date("1900-01-01")
                            .max_date("2026-12-31")
                            .validate_bounds(true),
                    )
                    .field(
                        Color::make("favourite_colour")
                            .label("Favourite colour")
                            .default("#4f46e5"),
                    )
                    .field(
                        Tags::make("interests")
                            .label("Interests")
                            .max(5)
                            .column_span_full(),
                    ),
            )
            .field(
                Section::make("contact")
                    .title("Contact")
                    .description("How and when we may reach you.")
                    .columns(2)
                    .field(Checkbox::make("newsletter").checkbox_label("Send me the newsletter"))
                    .field(
                        Checkboxes::make("contact_by")
                            .label("Contact me by")
                            .options(json!({ "email": "Email", "phone": "Phone" }))
                            .inline(true),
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
                        Time::make("call_from")
                            .label("Call me from")
                            .min("08:00")
                            .max("18:00"),
                    )
                    .field(
                        DateTime::make("next_call_at")
                            .label("Next call")
                            .disabled_weekdays([0, 6]),
                    ),
            )
            .field(Toggle::make("public").label("Public profile").on(true))
            .field(
                Section::make("public_profile")
                    .title("Public profile")
                    .when("public", true)
                    .columns(2)
                    .field(
                        Text::make("website")
                            .label("Website")
                            .required(true)
                            .max_length(100),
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
                    ),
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

pub struct BookingForm;

impl FormDefinition for BookingForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(
                Step::make("when")
                    .title("When")
                    .description("The day you arrive and how long you stay.")
                    .field(Date::make("arrival").label("Arrival").required(true))
                    .field(
                        Radio::make("stay")
                            .label("Stay")
                            .options(json!({ "night": "One night", "week": "A week or more" }))
                            .required(true),
                    ),
            )
            .field(
                Step::make("who")
                    .title("Who")
                    .columns(2)
                    .field(Text::make("guest").label("Name").required(true))
                    .field(
                        Email::make("guest_email")
                            .label("Email")
                            .rules(["required", "email"]),
                    ),
            )
            .field(
                Step::make("extras")
                    .title("Extras")
                    .when("stay", "week")
                    .field(
                        Number::make("nights")
                            .label("Nights")
                            .required(true)
                            .min_value(7),
                    ),
            )
            .field(
                Step::make("confirm")
                    .title("Confirm")
                    .field(Textarea::make("notes").label("Notes").rows(3))
                    .field(
                        Checkbox::make("terms")
                            .checkbox_label("I accept the house rules")
                            .rules(["accepted"]),
                    ),
            )
            .action("/booking")
            .method("POST")
            .validate_steps(true)
            .step_param("step")
    }
}

pub struct ShipmentForm;

impl FormDefinition for ShipmentForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Text::make("reference").label("Reference").required(true))
            .field(
                File::make("manifest")
                    .label("Manifest")
                    .required(true)
                    .accept(["application/pdf"]),
            )
            .field(
                Files::make("photos")
                    .label("Photos")
                    .preview(true)
                    .file_rules(["image", "max:2048"]),
            )
            .field(
                Repeater::make("barrels")
                    .label("Barrels")
                    .add_action_label("Add barrel")
                    .min(1)
                    .max(5)
                    .field(
                        Select::make("kind")
                            .label("Kind")
                            .options(json!({ "full": "Full", "empty": "Empty" }))
                            .required(true),
                    )
                    .field(
                        Number::make("weight")
                            .label("Weight in kg")
                            .when("kind", "full")
                            .required(true)
                            .min_value(1),
                    )
                    .field(
                        File::make("photo")
                            .label("Photo")
                            .accept(["image/png", "image/jpeg"]),
                    ),
            )
            .action("/shipment")
            .method("POST")
    }
}

pub struct ContactForm;

impl FormDefinition for ContactForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Text::make("name").label("Name").required(true))
            .field(Email::make("email").label("Email").required(true))
            .field(
                Textarea::make("message")
                    .label("Message")
                    .required(true)
                    .rows(4),
            )
            .field(Recaptcha::make().action("contact"))
            .field(Submit::make().label("Send message").icon("send"))
            .field(
                Button::named("preview")
                    .label("Preview")
                    .variant("outline")
                    .emit("preview"),
            )
            .field(
                DeleteButton::make()
                    .label("Delete draft")
                    .delete_url("/contact"),
            )
            .action("/contact")
            .method("POST")
    }
}
