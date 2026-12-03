<?php

declare(strict_types=1);

use Illuminate\Http\Request;
use Illuminate\Support\HtmlString;
use Illuminate\Validation\ValidationException;
use Orchestra\Testbench\Foundation\Application;
use TranquilTools\FormBuilder\AbstractForm;
use TranquilTools\FormBuilder\Fields\Checkbox;
use TranquilTools\FormBuilder\Fields\Color;
use TranquilTools\FormBuilder\Fields\Email;
use TranquilTools\FormBuilder\Fields\Hidden;
use TranquilTools\FormBuilder\Fields\Number;
use TranquilTools\FormBuilder\Fields\Password;
use TranquilTools\FormBuilder\Fields\Text;
use TranquilTools\FormBuilder\Fields\Textarea;
use TranquilTools\FormBuilder\Fields\Toggle;
use TranquilTools\FormBuilder\FormBuilderServiceProvider;
use TranquilTools\FormBuilder\FormConfig;

require getcwd() . '/vendor/autoload.php';

$fixtures = __DIR__;
$outputFile = $argv[1] ?? "{$fixtures}/php-props.json";
$validationOutputFile = $argv[2] ?? "{$fixtures}/php-validation.json";
$scenarios = json_decode(file_get_contents("{$fixtures}/scenarios.json"), true, flags: JSON_THROW_ON_ERROR);
$validationScenarios = json_decode(file_get_contents("{$fixtures}/validation-scenarios.json"), true, flags: JSON_THROW_ON_ERROR);

$app = Application::create(
    options: [
        'extra' => [
            'providers' => [
                FormBuilderServiceProvider::class,
            ],
            'dont-discover' => [
                '*',
            ],
        ],
    ],
);

$app['config']->set('app.url', 'http://localhost');

final class ProfileForm extends AbstractForm
{
    public function fields(): array
    {
        return [
            Text::make('name')->label('Name')->required()->maxLength(100),
            Email::make('email')->label('Email')->required(),
            Textarea::make('bio')->label('About you')->rows(4)->help('Shown on your public profile.')->columnSpanFull(),
            Number::make('age')->label('Age')->minValue(0)->maxValue(150),
            Password::make('password')->label('New password')->stored()->removable(),
            Checkbox::make('newsletter')->checkboxLabel('Send me the newsletter'),
            Toggle::make('public')->label('Public profile')->on(),
            Color::make('favourite_colour')->label('Favourite colour')->default('#4f46e5'),
            Hidden::make('timezone')->default('Europe/Amsterdam'),
        ];
    }

    public function configure(FormConfig $form): void
    {
        $form
            ->action('/profile')
            ->method('PUT')
            ->columns(2)
            ->fill([
                'name' => 'Ada Lovelace',
                'email' => 'ada@example.com',
            ]);
    }
}

function everythingForm(): FormConfig
{
    return FormConfig::make([
        Text::make('title')
            ->label('Title')
            ->placeholder('Your title')
            ->help('Use <b>bold</b> & "quotes"')
            ->default('Untitled')
            ->class('col-a')
            ->inputClass('input-a')
            ->columnSpan(2)
            ->required()
            ->rules(['string', 'nullable'])
            ->maxLength(120)
            ->minLength(3)
            ->prepend('@')
            ->append('.nl')
            ->tooltip('Shown on the page')
            ->autocomplete()
            ->uppercase()
            ->suggestions(['alpha', 'beta', 'alpha', '', 3])
            ->theme(['label' => 'font-bold'])
            ->theme(['help' => 'italic', 'label' => 'font-black'])
            ->attributes(['data-test' => 'title', 'spellcheck' => false]),
        Text::make('kind')->type('email')->type('unknown'),
        Text::make('secret_text')->password(),
        Text::make('contact')->email()->wrapperClass('wrapper-b'),
        Text::make('nickname')
            ->helpText('a < b')
            ->hideLabel()
            ->hideLabel(false)
            ->disabled()
            ->readonly()
            ->disabled(false)
            ->readonly(false)
            ->columnSpanFull()
            ->columnWidth('8rem')
            ->autocomplete('nickname')
            ->tooltip(['text' => 'Tip', 'icon' => 'info'])
            ->uppercase()
            ->uppercase(false)
            ->suggestions([])
            ->theme([]),
        Text::make('handle')->hideLabel()->markRequired()->helpText('plain')->help('<i>html</i>'),
        Text::make('user.name')->label('User name'),
        Textarea::make('bio')->rows(0)->help(new HtmlString('<em>raw</em>')),
        Email::make('email')->required()->maxLength(255)->markRequired(false)->default(null),
        Password::make('password')->stored()->removable()->autocomplete(false)->minLength(8),
        Password::make('pin')->removable(true, 'clear_pin')->stored(false),
        Hidden::make('token')->default('abc')->attributes(['data-hidden' => true]),
        Number::make('age')
            ->minValue(18)
            ->maxValue(120.5)
            ->step(0.5)
            ->stepper()
            ->prepend('€')
            ->markRequired()
            ->default(30)
            ->columnSpan(30),
        Number::make('stock')
            ->unsigned()
            ->step('any')
            ->stepper(false)
            ->attributes(['decrementLabel' => 'Less'])
            ->columnSpan(0)
            ->required(false),
        Checkbox::make('terms')->checkboxLabel('I agree')->checked()->required()->value('yes')->falseValue('no'),
        Checkbox::make('news')->checked(false)->value(1)->falseValue(0),
        Toggle::make('active')->on()->value(true)->falseValue(false),
        Toggle::make('paused')->on(false)->default(['a' => [], 'b' => 1]),
        Color::make('colour')->default('#ff0000'),
    ])
        ->id('everything')
        ->action('/everything')
        ->method('PUT')
        ->class('space-y-6')
        ->locale('nl')
        ->resetOnSuccess()
        ->submitOnChange()
        ->validateSteps()
        ->stepParam('stap')
        ->errorBag('profile')
        ->columns(9)
        ->fill([
            'title' => 'Hello',
            'settings' => [],
            'user' => [
                'name' => 'Ada',
                'roles' => ['admin'],
            ],
        ]);
}

function conditionsForm(): FormConfig
{
    return FormConfig::make([
        Text::make('country'),
        Text::make('region')->if('country', 'nl'),
        Text::make('city')->if('region', ['north', 'south']),
        Text::make('street')->if('city', [true, null, 3, 1.5, 'x', '1', false]),
        Text::make('first')->if('second', true),
        Text::make('second')->if('first', false),
        Text::make('raw')->if('form.country === "nl"'),
        Text::make('swapped')->if('form.a')->if('country', 'be'),
        Text::make('replaced')->if('country', 'be')->if('form.x'),
        Text::make('dup')->if('country', 'nl'),
        Text::make('dup')->if('country', 'be'),
        Text::make('after_dup')->if('dup', 'yes'),
        Text::make('loop')->if('loop', 1),
        Text::make('quoted')->if('say "hi"/now', 'é'),
    ])->columns(20);
}

function queryForm(string $method, ?bool $fillFromQuery): FormConfig
{
    $form = FormConfig::make([
        Text::make('title'),
        Text::make('tags'),
        Text::make('user.name'),
        Text::make('user_name'),
        Number::make('count'),
        Text::make('missing'),
    ])
        ->method($method)
        ->class(['a', 'b'])
        ->columns(0)
        ->stepParam('')
        ->errorBag('')
        ->fill([
            'title' => 'Saved',
            'user' => ['name' => 'Ada'],
        ]);

    if (is_null($fillFromQuery)) {
        return $form;
    }

    return $form->fillFromQuery($fillFromQuery);
}

function checkoutForm(): FormConfig
{
    return FormConfig::make([
        Text::make('action')->rules(['required', 'in:rebook,return,split']),
        Text::make('destination')->if('action', ['rebook', 'split'])->rules(['required', 'string']),
        Text::make('district')->if('destination', 'Paris, France')->required(),
        Checkbox::make('express')->label('Express'),
        Text::make('courier')->label('Courier')->if('express', true)->required(),
        Number::make('quantity')->label('Quantity')->rules(['required', 'integer'])->minValue(1)->maxValue(10),
        Number::make('weight')->rules(['nullable', 'numeric'])->maxValue(99.5),
        Text::make('code')->uppercase()->rules(['alpha_num'])->maxLength(4),
        Email::make('contact.email')->label('Contact email')->rules(['nullable', 'email']),
        Password::make('secret')->rules(['nullable'])->minLength(8)->removable(),
        Toggle::make('agree')->rules(['accepted']),
    ])
        ->labelsAsAttributes()
        ->errorBag('checkout');
}

function validationForm(string $scenario): FormConfig
{
    return match ($scenario) {
        'everything' => everythingForm(),
        'conditions' => conditionsForm(),
        'definition', 'themed_definition' => ProfileForm::make(),
        'checkout' => checkoutForm(),
    };
}

function validationResult(FormConfig $form, array $input): array
{
    try {
        return [
            'values' => (object) $form->validate(Request::create('/', 'POST', $input)),
        ];
    } catch (ValidationException $exception) {
        return [
            'bag' => $exception->errorBag,
            'errors' => (object) $exception->errors(),
        ];
    }
}

function scenarioForm(string $scenario): array
{
    return match ($scenario) {
        'everything', 'themed_everything' => everythingForm()->jsonSerialize(),
        'bare' => FormConfig::make([Text::make('title')])->jsonSerialize(),
        'conditions' => conditionsForm()->jsonSerialize(),
        'definition', 'themed_definition' => ProfileForm::make()->jsonSerialize(),
        'get_query' => queryForm('get', null)->jsonSerialize(),
        'get_query_opted_out' => queryForm('GET', false)->jsonSerialize(),
        'post_query_ignored' => queryForm('POST', null)->jsonSerialize(),
        'post_query_opted_in' => queryForm('POST', true)->jsonSerialize(),
    };
}

function configureScenario(\Illuminate\Foundation\Application $app, string $scenario): void
{
    $themed = str_starts_with($scenario, 'themed_');

    $app['config']->set('form-builder.theme', [
        'wrapper' => $themed ? 'space-y-2' : null,
        'label' => $themed ? 'font-bold' : null,
        'help' => null,
        'error' => $themed ? '' : null,
        'required' => null,
    ]);
    $app['config']->set('form-builder.required_indicator', ! $themed);
    $app['config']->set('form-builder.validation.label_attributes', $themed);
    $app->setLocale($themed ? 'nl' : 'en');
}

$props = [];

foreach ($scenarios as $scenario => $query) {
    configureScenario($app, $scenario);
    $app->instance('request', Request::create("/forms/{$scenario}?{$query}"));

    $props[$scenario] = scenarioForm($scenario);
}

$validation = [];

foreach ($validationScenarios as $scenario => $inputs) {
    configureScenario($app, $scenario);

    $validation[$scenario] = [
        'rules' => (object) validationForm($scenario)->getRules(),
        'attributes' => (object) validationForm($scenario)->getAttributes(),
        'results' => array_map(fn (array $input): array => validationResult(validationForm($scenario), $input), $inputs),
    ];
}

file_put_contents(
    $outputFile,
    json_encode($props, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n",
);

file_put_contents(
    $validationOutputFile,
    json_encode($validation, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n",
);
