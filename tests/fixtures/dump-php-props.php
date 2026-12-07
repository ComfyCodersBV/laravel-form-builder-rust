<?php

declare(strict_types=1);

use Carbon\CarbonImmutable;
use Illuminate\Http\Request;
use Illuminate\Http\Client\Request as SentRequest;
use Illuminate\Support\Arr;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Route;
use Illuminate\Support\HtmlString;
use Illuminate\Validation\ValidationException;
use Orchestra\Testbench\Foundation\Application;
use TranquilTools\FormBuilder\AbstractForm;
use TranquilTools\FormBuilder\Fields\Button;
use TranquilTools\FormBuilder\Fields\Checkbox;
use TranquilTools\FormBuilder\Fields\Checkboxes;
use TranquilTools\FormBuilder\Fields\Color;
use TranquilTools\FormBuilder\Fields\Date;
use TranquilTools\FormBuilder\Fields\DateTime;
use TranquilTools\FormBuilder\Fields\DeleteButton;
use TranquilTools\FormBuilder\Fields\Display;
use TranquilTools\FormBuilder\Fields\Email;
use TranquilTools\FormBuilder\Fields\File;
use TranquilTools\FormBuilder\Fields\Files;
use TranquilTools\FormBuilder\Fields\Hidden;
use TranquilTools\FormBuilder\Fields\KeyValue;
use TranquilTools\FormBuilder\Fields\Money;
use TranquilTools\FormBuilder\Fields\Number;
use TranquilTools\FormBuilder\Fields\Password;
use TranquilTools\FormBuilder\Fields\Radio;
use TranquilTools\FormBuilder\Fields\Radios;
use TranquilTools\FormBuilder\Fields\Recaptcha;
use TranquilTools\FormBuilder\Fields\Repeater;
use TranquilTools\FormBuilder\Fields\Section;
use TranquilTools\FormBuilder\Fields\Select;
use TranquilTools\FormBuilder\Fields\Step;
use TranquilTools\FormBuilder\Fields\Submit;
use TranquilTools\FormBuilder\Fields\Tags;
use TranquilTools\FormBuilder\Fields\Text;
use TranquilTools\FormBuilder\Fields\Textarea;
use TranquilTools\FormBuilder\Fields\Time;
use TranquilTools\FormBuilder\Fields\Toggle;
use TranquilTools\FormBuilder\Fields\Translatable;
use TranquilTools\FormBuilder\Fields\Wysiwyg;
use TranquilTools\FormBuilder\FormBuilderServiceProvider;
use TranquilTools\FormBuilder\FormConfig;

require getcwd() . '/vendor/autoload.php';

if (! extension_loaded('intl')) {
    fwrite(STDERR, "The intl extension is required: without it PHP formats money and locale names differently.\n");

    exit(1);
}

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

Route::get('calendar/marked', fn () => [])->name('calendar.marked');
Route::getRoutes()->refreshNameLookups();

final class ProfileForm extends AbstractForm
{
    public function fields(): array
    {
        return [
            Section::make('account')->title('Account')->columns(2)->fields([
                Text::make('name')->label('Name')->required()->maxLength(100),
                Email::make('email')->label('Email')->required(),
                Password::make('password')->label('New password')->stored()->removable(),
            ]),
            Section::make('about')->title('About you')->columns(2)->fields([
                Textarea::make('bio')->label('About you')->rows(4)->help('Shown on your public profile.')->columnSpanFull(),
                Number::make('age')->label('Age')->minValue(0)->maxValue(150),
                Date::make('birthday')->label('Birthday')->minDate('1900-01-01')->maxDate('2026-12-31')->validateBounds(),
                Color::make('favourite_colour')->label('Favourite colour')->default('#4f46e5'),
                Tags::make('interests')->label('Interests')->max(5)->columnSpanFull(),
            ]),
            Section::make('contact')->title('Contact')->description('How and when we may reach you.')->columns(2)->fields([
                Checkbox::make('newsletter')->checkboxLabel('Send me the newsletter'),
                Checkboxes::make('contact_by')->label('Contact me by')->options(['email' => 'Email', 'phone' => 'Phone'])->inline(),
                Select::make('country')->label('Country')->options(['nl' => 'Netherlands', 'be' => 'Belgium'])->required(),
                Select::make('city')
                    ->label('City')
                    ->optionsFor('country', [
                        'nl' => ['ams' => 'Amsterdam', 'rtm' => 'Rotterdam'],
                        'be' => [
                            ['id' => 'bru', 'name' => 'Brussels'],
                            ['id' => 'lie', 'name' => 'Liège', 'disabled' => true],
                        ],
                    ])
                    ->required(),
                Time::make('call_from')->label('Call me from')->min('08:00')->max('18:00'),
                DateTime::make('next_call_at')->label('Next call')->disabledWeekdays([0, 6]),
            ]),
            Toggle::make('public')->label('Public profile')->on(),
            Section::make('public_profile')->title('Public profile')->if('public', true)->columns(2)->fields([
                Text::make('website')->label('Website')->required()->maxLength(100),
                Money::make('hourly_rate_cents')->label('Hourly rate')->minValue(10)->maxValue(500),
                Wysiwyg::make('signature')->label('Email signature')->profile('email')->columnSpanFull(),
            ]),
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

final class BookingForm extends AbstractForm
{
    public function fields(): array
    {
        return [
            Step::make('when')->title('When')->description('The day you arrive and how long you stay.')->fields([
                Date::make('arrival')->label('Arrival')->required(),
                Radio::make('stay')->label('Stay')->options(['night' => 'One night', 'week' => 'A week or more'])->required(),
            ]),
            Step::make('who')->title('Who')->columns(2)->fields([
                Text::make('guest')->label('Name')->required(),
                Email::make('guest_email')->label('Email')->rules(['required', 'email']),
            ]),
            Step::make('extras')->title('Extras')->if('stay', 'week')->fields([
                Number::make('nights')->label('Nights')->required()->minValue(7),
            ]),
            Step::make('confirm')->title('Confirm')->fields([
                Textarea::make('notes')->label('Notes')->rows(3),
                Checkbox::make('terms')->checkboxLabel('I accept the house rules')->rules(['accepted']),
            ]),
        ];
    }

    public function configure(FormConfig $form): void
    {
        $form
            ->action('/booking')
            ->method('POST')
            ->validateSteps()
            ->stepParam('step');
    }
}

final class ShipmentForm extends AbstractForm
{
    public function fields(): array
    {
        return [
            Text::make('reference')->label('Reference')->required(),
            File::make('manifest')->label('Manifest')->required()->accept('application/pdf'),
            Files::make('photos')->label('Photos')->preview()->fileRules(['image', 'max:2048']),
            Repeater::make('barrels')
                ->label('Barrels')
                ->addActionLabel('Add barrel')
                ->min(1)
                ->max(5)
                ->fields([
                    Select::make('kind')->label('Kind')->options(['full' => 'Full', 'empty' => 'Empty'])->required(),
                    Number::make('weight')->label('Weight in kg')->if('kind', 'full')->required()->minValue(1),
                    File::make('photo')->label('Photo')->accept('image/png', 'image/jpeg'),
                ]),
        ];
    }

    public function configure(FormConfig $form): void
    {
        $form
            ->action('/shipment')
            ->method('POST');
    }
}

final class ContactForm extends AbstractForm
{
    public function fields(): array
    {
        return [
            Text::make('name')->label('Name')->required(),
            Email::make('email')->label('Email')->required(),
            Textarea::make('message')->label('Message')->required()->rows(4),
            Recaptcha::make()->action('contact'),
            Submit::make()->label('Send message')->icon('send'),
            Button::make('preview')->label('Preview')->variant('outline')->emit('preview'),
            DeleteButton::make()->label('Delete draft')->deleteUrl('/contact'),
        ];
    }

    public function configure(FormConfig $form): void
    {
        $form
            ->action('/contact')
            ->method('POST');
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

function datesForm(): FormConfig
{
    return FormConfig::make([
        Date::make('published_on')
            ->label('Published on')
            ->required()
            ->minDate('2026-10-01')
            ->maxDate('2026-10-31')
            ->validateBounds()
            ->disabledWeekdays([6, 0, 0, 9, -1])
            ->disabledDates([
                '2026-10-14',
                CarbonImmutable::parse('2026-12-31'),
                ['from' => '2026-10-20', 'to' => '2026-10-22'],
            ])
            ->disabledDates([
                ['from' => '2027-06-01'],
                ['to' => '2020-01-01 10:00'],
            ])
            ->weekStartsOn(5)
            ->weekNumbers()
            ->format('d-m-Y')
            ->locale('nl'),
        Date::make('period')
            ->range()
            ->touchPicker()
            ->disabledWeekdays([0])
            ->markedDates([
                '2026-12-25 10:00',
                CarbonImmutable::parse('2026-12-31'),
                ['from' => '2026-07-20', 'to' => '2026-08-02', 'variant' => 'muted', 'label' => 'Requested'],
                ['from' => '2027-01-04', 'to' => null, 'label' => ''],
            ])
            ->markedDatesUrl('/leave/marked'),
        DateTime::make('starts_at')
            ->timezone('Europe/Amsterdam')
            ->minDate('2026-10-12 09:00')
            ->validateBounds()
            ->touchPicker()
            ->rules(['required'])
            ->minuteStep(90)
            ->hours(20, 30)
            ->weekStartsOn(1),
        Date::make('ends_on')
            ->enableTime()
            ->enableTime(false)
            ->range()
            ->range(false)
            ->touchPicker()
            ->touchPicker(false)
            ->markedDatesUrl('/x')
            ->markedDatesUrl(null)
            ->weekNumbers()
            ->weekNumbers(false)
            ->minDate('today')
            ->validateBounds()
            ->minuteStep(0)
            ->hours(-5, 3)
            ->clearable(),
        DateTime::make('meeting_at')->label('Meeting'),
        DateTime::make('date_only_at')->enableTime(false),
        Date::make('plain_on')->maxDate('2026-10-31'),
        DateTime::make('dst_at')->timezone('Europe/Amsterdam')->minDate('2026-10-25 02:30')->validateBounds(),
        DateTime::make('dst_gap_at')->timezone('Europe/Amsterdam'),
        DateTime::make('loose_bound_at')->minDate('2026-10-12 9:00')->validateBounds(),
        DateTime::make('browser_at')->minDate('2026-10-12 09:00')->validateBounds(),
        Date::make('returns_on')
            ->minDate('2026-10-05')
            ->minDateFrom('plain_on')
            ->maxDate('2026-10-31')
            ->maxDateFrom('meeting_at')
            ->validateBounds(),
    ]);
}

function timesForm(): FormConfig
{
    return FormConfig::make([
        Time::make('at'),
        Time::make('opens_at')->label('Opens at')->step(30)->min('08:00')->max('18:00'),
        Time::make('closes_at')->required()->step(0)->clearable(),
        Time::make('lunch_at')->rules(['nullable'])->step(1000)->clearable(false),
        Time::make('after_open')->rules(['after:opens_at']),
        Time::make('late_at')->max('24:00'),
        Time::make('shift_at')->min('09:00')->max('17:00')->min('08:00')->max('18:00'),
    ]);
}

function selectsForm(): FormConfig
{
    return FormConfig::make([
        Select::make('country')
            ->label('Country')
            ->options(['nl' => 'Netherlands', 'be' => 'Belgium'])
            ->clearable()
            ->searchable()
            ->required(),
        Select::make('size')->options(['S', 'M', 'L'])->multiple()->multiple(false)->clearable(false)->uniqueInRepeater()->uniqueInRepeater(false),
        Select::make('renter_id')
            ->options([12 => 'Anna', 3 => 'Bram', 'x' => 'Cor'])
            ->optionLabel('full_name')
            ->optionValue('uuid'),
        Select::make('indexed')->options([0 => 'Zero', 1 => 'One']),
        Select::make('post_id')
            ->label('Post')
            ->optionGroups([
                'Costs' => [7 => 'Rent', 2 => 'Energy'],
                'Income' => collect([
                    ['id' => 9, 'name' => 'Bar'],
                    ['id' => 4, 'name' => 'Old bar', 'disabled' => true],
                ]),
                3 => ['Lone', null, true, 1.5],
            ]),
        Select::make('unit')->options([
            ['value' => 'hall', 'label' => 'Hall'],
            Select::separator(),
            ['value' => 'attic', 'label' => 'Attic', 'disabled' => true],
            ['id' => 5, 'name' => 'Cellar', 'disabled' => true],
            ['id' => null, 'value' => 6, 'disabled' => 1],
            ['id' => 7, 'name' => 'Garage', 'disabled' => true, 'separator' => true],
            ['name' => 'Shed', 'disabled' => true],
        ]),
        Select::make('unit_map')->options([
            1 => 'Hall',
            2 => ['label' => 'Attic', 'disabled' => true],
            3 => ['label' => 'Loft', 'disabled' => '0'],
        ]),
        Select::make('direction')->options(['expense' => 'Expense', 'income' => 'Income']),
        Select::make('reason')->if('direction', 'expense')->options(['Rent', 'Energy']),
        Select::make('category')
            ->label('Category')
            ->options([['id' => '2', 'name' => 'Energy', 'disabled' => true]])
            ->optionsFor('direction', [
                'expense' => [7 => 'Rent', 2 => 'Energy'],
                'income' => [
                    ['id' => 9, 'name' => 'Bar', 'code' => '8010'],
                    ['id' => 4, 'name' => 'Old bar', 'disabled' => true],
                    Select::separator(),
                ],
                'empty' => [],
            ])
            ->optionCode()
            ->required(),
        Select::make('plan')->optionsFor('member', [
            1 => ['member' => 'Member price'],
            0 => ['guest' => 'Guest price'],
        ]),
        Select::make('tier')
            ->optionsFor('level', [['bronze'], ['silver', 'gold']])
            ->optionValue('value')
            ->optionLabel('label'),
        Select::make('labels')->multiple()->optionsFor('direction', ['income' => [9 => 'Bar', 4 => 'Rent']]),
        Select::make('accessor')
            ->options([1 => 'Alice'])
            ->searchUrl('/accessors')
            ->minSearchLength(0)
            ->selected(8010, '', '8010'),
        Select::make('owner')
            ->searchUrl('/owners')
            ->selected('user:5', 'Jane')
            ->selected(null, 'Ignored')
            ->searchUrl(null)
            ->selected(7, '')
            ->selected('x', 'X', ''),
        Select::make('styled')
            ->attributes(['searchPlaceholder' => 'Filter...', 'clearLabel' => 'Clear it'])
            ->clearable()
            ->optionCode('number')
            ->optionCode(''),
        Select::make('grade')->optionsFor('metal', [
            'rows' => [
                ['value' => 'gold', 'label' => 'Gold'],
                ['value' => 'silver', 'label' => 'Silver', 'disabled' => true],
            ],
            'keyed' => [
                7 => ['name' => 'Gold'],
                8 => ['value' => 'silver', 'name' => 'Silver'],
                'break' => ['separator' => true],
            ],
        ]),
        Select::make('alloy')->optionGroups([
            'Metals' => [
                7 => ['name' => 'Gold'],
                8 => ['value' => 'silver', 'name' => 'Silver'],
                'break' => ['separator' => true],
            ],
        ]),
    ]);
}

function choicesForm(): FormConfig
{
    return FormConfig::make([
        Radio::make('plan')->value('starter')->label('Starter')->inline()->help('A <b>hint</b>'),
        Text::make('between')->label('Between'),
        Radio::make('plan')
            ->value('pro')
            ->label('Pro')
            ->disabled()
            ->description('Monthly')
            ->link('/plans/pro', 'Details')
            ->openLinksInNewTab()
            ->tiles(),
        Radio::make('plan')->value('evil')->link('javascript:alert(1)', 'Bad', '_self'),
        Radio::make('unit')
            ->label('Unit')
            ->options([
                [
                    'value' => 1,
                    'label' => 'Hall',
                    'description' => 'Ground floor',
                    'href' => '/units/1',
                    'linkLabel' => 'Move',
                    'help' => null,
                    'extra' => 'dropped',
                ],
                [
                    'value' => 2,
                    'label' => 'Attic',
                    'href' => ' JavaScript:alert(1)',
                    'linkLabel' => 'Bad',
                    'target' => '_self',
                ],
                ['value' => 3, 'label' => null, 'disabled' => false],
                ['label' => 'No value'],
                'loose',
                5,
                true,
                null,
                ['nested'],
            ])
            ->tiles()
            ->openLinksInNewTab()
            ->required(),
        Radios::make('kind')->label('Kind')->options(['a' => 'A', 'b' => 'B'])->inline(),
        Radio::make('keyed')->options([
            'hall' => ['label' => 'Hall', 'href' => 'https://example.com/hall', 'linkLabel' => 'View'],
            'attic' => 'Attic',
            12 => ['value' => 'override'],
            13 => ['x'],
            14 => 7.5,
        ]),
        Radio::make('linked')->link('data:text/html,x', 'Bad', '_blank')->options(['a', 'b']),
        Radio::make('mail')->link('mailto:info@example.com', 'Mail')->openLinksInNewTab(),
        Radio::make('flag')->value(false)->label('Off'),
        Radio::make('flag')->value(true)->inline(false),
        Radio::make('seat')->value('window')->label('Window')->attributes(['disabled' => false]),
        Radio::make('seat')->value('aisle')->label('Aisle')->attributes(['disabled' => 0]),
        Radio::make('seat')->value('wing')->label('Wing')->attributes(['disabled' => 'yes']),
        Checkboxes::make('perms')
            ->label('Permissions')
            ->options(['read' => 'Read', 'write' => 'Write'])
            ->buttons()
            ->inline()
            ->columns(['name' => 'Name', 'scope' => 'Scope'])
            ->selectAll()
            ->optionLabel('title')
            ->optionValue('key')
            ->searchable(false)
            ->required(),
        Checkboxes::make('extras')
            ->options(['a', 'b'])
            ->buttons(false)
            ->columns(['x' => 'X'])
            ->columns([])
            ->selectAll()
            ->selectAll(false),
    ]);
}

function tagsForm(): FormConfig
{
    return FormConfig::make([
        Tags::make('to')->label('To')->emails()->suggestions('/addresses')->max(5)->required(),
        Tags::make('labels')->emails()->emails(false)->suggestions('/labels')->suggestions(''),
        Tags::make('single')->max(0)->rules(['nullable']),
        Tags::make('contact.cc')->label('Cc')->emails(),
        KeyValue::make('meta')
            ->label('Meta')
            ->keyLabel('Key')
            ->valueLabel('Value')
            ->keyPlaceholder('name')
            ->valuePlaceholder('value')
            ->maskedValuePlaceholder('••••')
            ->addActionLabel('Add row')
            ->editableKeys(false)
            ->editableValues()
            ->addable(false)
            ->deletable(false)
            ->reorderable()
            ->readonlyValueKeys(['locked'])
            ->required(),
        KeyValue::make('secrets')->maskedKeyPattern('apikey|token'),
        KeyValue::make('plain')->rules(['nullable']),
    ]);
}

function contentForm(): FormConfig
{
    return FormConfig::make([
        Money::make('price_cents')
            ->label('Price')
            ->currency('usd')
            ->locale('en-US')
            ->minValue(0.5)
            ->maxValue(1000)
            ->required(),
        Money::make('fee_cents')->label('Fee')->maxValue(12.5),
        Money::make('yen')->currency('JPY')->maxValue(5000),
        Money::make('dinar')->label('Dinar')->currency('KWD')->locale('nl')->minValue(-2.5),
        Money::make('precise')->maxValue(1.23456)->decimals(4)->currency('EUR')->unsigned(),
        Money::make('pounds')->label('Pounds')->currency('GBP')->locale('en_GB')->maxValue(5),
        Money::make('blank_locale')->locale('nl')->locale(''),
        Money::make('late_yen')->maxValue(5)->currency('JPY'),
        Money::make('inward_cents')->minValue(0.29)->maxValue(1.005),
        Money::make('inward_yen')->currency('JPY')->minValue(5.5)->maxValue(19.99),
        Money::make('odd_locale')->locale('xx')->maxValue(1000),
        Checkbox::make('translated')->label('Translated'),
        Translatable::make('title')
            ->label('Title')
            ->locales(['en', 'nl', 'en'])
            ->localeLabels(['nl' => 'Nederlands'])
            ->localeLabels(['en' => 'English', 'nl' => 'Dutch'])
            ->defaultLocale('nl')
            ->field(Text::make()->maxLength(80)->placeholder('Title'))
            ->required(),
        Translatable::make('summary')
            ->locales(['en', 'nl', 'de', 'pt_BR', 'xx', 'xx_YY'])
            ->requiredLocales(['de', 'nl', 'fr'])
            ->field(Textarea::make()->rows(3))
            ->stacked()
            ->if('translated', true),
        Translatable::make('slug')
            ->label('Slug')
            ->locales(['en', 'nl'])
            ->field(Text::make()->required())
            ->stacked(false),
        Translatable::make('amounts')
            ->locales(['en', 'nl'])
            ->field(Money::make()->maxValue(10)),
        Translatable::make('body')->label('Body')->markRequired(),
        Wysiwyg::make('message')->label('Message')->required(),
        Wysiwyg::make('notes')->editor('trix'),
        Wysiwyg::make('draft')->editor('quill'),
        Wysiwyg::make('styled')->options(['theme' => 'bubble', 'modules' => []])->editor('quill'),
        Wysiwyg::make('mail')->profile('email'),
        Wysiwyg::make('mail_styled')->profile('email')->options(['theme' => 'bubble']),
        Display::make('total')
            ->label('Total')
            ->content('<b>12</b>')
            ->expression('form.price_cents / 100')
            ->required()
            ->markRequired()
            ->if('translated', true),
        Display::make('ratio')->content(1.5)->content(null)->content(2.5),
        Display::make('data')->content(7),
    ]);
}

function sectionsForm(): FormConfig
{
    return FormConfig::make([
        Radio::make('action')->options(['rebook' => 'Rebook', 'return' => 'Return'])->required(),
        Checkbox::make('express')->label('Express'),
        Section::make()
            ->title('Contact')
            ->description('How we <reach> you')
            ->columns(3)
            ->fields([
                Text::make('email')->label('E-mail')->required()->columnSpan(2),
                Text::make('phone'),
                Section::make('address')
                    ->columns(1)
                    ->description(new HtmlString('<b>Where</b>'))
                    ->fields([
                        Text::make('city')->label('City')->required(),
                        Text::make('database_credentials.host'),
                    ]),
            ]),
        Section::make('rebooking')
            ->if('action', 'rebook')
            ->label('Rebooking')
            ->class('border')
            ->rules(['required'])
            ->markRequired()
            ->fields([
                Section::make()->if('express', true)->fields([
                    Text::make('courier')->if('express', true)->required(),
                ]),
                Text::make('reason')->label('Reason')->required()->rules(['string', 'max:20']),
                Radio::make('plan')->value('starter')->label('Starter'),
                Radio::make('plan')->value('pro')->label('Pro')->required(),
                Tags::make('cc')->label('CC')->emails(),
                Display::make('note')->content('Rebooking costs extra'),
            ]),
        Text::make('tracking')->if('courier', 'other')->required(),
        Text::make('after_reason')->if('reason', 'late')->required(),
        Section::make('empty')->columns(20),
    ])->fill(['database_credentials' => ['host' => 'db.internal']]);
}

function stepsForm(): FormConfig
{
    return FormConfig::make([
        Step::make('when')
            ->title('When')
            ->description('Pick a date')
            ->fields([
                Text::make('date')->label('Date')->required(),
                Radio::make('kind')->options(['day' => 'Day', 'week' => 'Week'])->required(),
            ]),
        Step::make('who')->title('Who')->fields([
            Section::make()->columns(2)->fields([
                Text::make('name')->label('Name')->required(),
                Email::make('email')->label('E-mail')->rules(['required', 'email']),
            ]),
        ]),
        Step::make('extra')->if('kind', 'week')->fields([
            Number::make('nights')->label('Nights')->required()->minValue(1),
        ]),
        Step::make()->fields([
            Text::make('notes'),
        ]),
    ])
        ->validateSteps()
        ->stepParam('step')
        ->fillFromQuery();
}

function filesForm(): FormConfig
{
    return FormConfig::make([
        File::make('avatar')
            ->label('Avatar')
            ->accept('image/png', 'image/jpeg')
            ->current('https://cdn.test/avatars/jane.jpg?v=2')
            ->preview(false)
            ->removable(),
        File::make('contract')->current('/files/a.pdf', 'Contract.pdf')->multiple()->rules(['nullable', 'file', 'max:2048']),
        File::make('unsafe')->current('javascript:alert(1)'),
        File::make('image_data')->current('DATA:IMAGE/png;base64,AAAA'),
        File::make('svg_data')->current('data:image/svg+xml;base64,PHN2Zz4='),
        File::make('cleared')->current('/files/b.pdf')->current(null),
        Files::make('attachments')
            ->label('Attachments')
            ->current([
                ['key' => 0, 'name' => 'offerte.pdf', 'size' => 81234, 'url' => 'https://cdn.test/files/offerte.pdf'],
                ['key' => 'logo', 'url' => 'https://cdn.test/files/logo.png?v=3'],
                ['name' => 'script.pdf', 'url' => 'javascript:alert(1)'],
                ['url' => 'data:image/png;base64,AAAA'],
                ['name' => 'logo.svg', 'url' => 'data:image/svg+xml;base64,PHN2Zz4='],
                ['size' => 12],
            ])
            ->removable()
            ->rules(['nullable', 'array', 'max:3'])
            ->fileRules(['file', 'max:10'], 'mimes:pdf|extensions:pdf'),
        Files::make('photos')->current('/files/b.jpg')->removable(true, 'drop_photos')->accept(['image/*']),
        Files::make('none')->current([])->fileRules('image'),
        Files::make('switched')->current([['key' => 'a', 'name' => 'a.pdf']])->current('/files/c.pdf'),
        Files::make('scans')->fileRules(['file', 'max:10'])->accept('image/png')->accept('application/pdf'),
        File::make('gallery')->accept('image/png')->multiple(),
        File::make('doc')->rules(['max:10']),
        File::make('signed')->required()->accept('application/pdf'),
    ]);
}

function repeaterForm(): FormConfig
{
    return FormConfig::make([
        Text::make('title')->label('Title')->required(),
        Repeater::make('barrels')
            ->label('Barrels')
            ->addActionLabel('Add barrel')
            ->itemLabel('Barrel')
            ->table()
            ->inline(false)
            ->min(1)
            ->max(3)
            ->addable(false)
            ->deletable()
            ->reorderable()
            ->rules(['required', 'max:3'])
            ->fields([
                Text::make('kind')->label('Kind')->rules(['required'])->columnWidth('8rem'),
                Text::make('seal')->if('kind', 'full'),
                Text::make('seal_number')->if('seal', 'yes')->rules(['required']),
                Number::make('weight')->if('kind', 'full')->rules(['required', 'numeric']),
                Tags::make('labels')->label('Labels'),
                Text::make('code')->uppercase()->rules(['nullable', 'string']),
                Text::make('note'),
                Select::make('country')->options(['nl' => 'Netherlands', 'be' => 'Belgium'])->uniqueInRepeater(),
                Select::make('city')->optionsFor('country', [
                    'nl' => ['ams' => 'Amsterdam'],
                    'be' => ['bru' => 'Brussels'],
                ]),
                File::make('photo')->removable()->accept('image/png'),
                Repeater::make('lots')->fields([
                    Text::make('kind'),
                    Text::make('weight')->if('kind', 'full')->rules(['required']),
                ]),
                Section::make()->fields([
                    Text::make('in_section')->required(),
                ]),
                Display::make('hint')->content('Weigh full barrels'),
            ]),
        Checkbox::make('extra')->label('Extra'),
        Repeater::make('extras')->if('extra', true)->fields([
            Text::make('name')->required(),
        ]),
        Repeater::make('plain'),
    ]);
}

function rowsForm(): FormConfig
{
    return FormConfig::make([
        Repeater::make('rows')
            ->label('Rows')
            ->min(1)
            ->max(3)
            ->min(2)
            ->fields([
                Text::make('name')->label('Name')->required(),
                Text::make('note'),
                Section::make()->title('Contact')->fields([
                    Text::make('channel')->label('Channel')->rules(['required', 'string']),
                    Text::make('phone')->label('Phone')->required()->if('channel', 'phone'),
                    Section::make()->fields([
                        Money::make('price')->label('Price'),
                        Tags::make('labels')->label('Labels'),
                    ]),
                ]),
                DateTime::make('starts_at')->label('Starts at')->timezone('Europe/Amsterdam'),
                Date::make('ends_on')->label('Ends on')->minDateFrom('starts_at')->validateBounds(),
                File::make('photo')->label('Photo')->accept('image/png'),
                Translatable::make('title')->label('Title')->locales(['en', 'nl']),
                Repeater::make('parts')->label('Parts')->max(2)->fields([
                    Text::make('part')->label('Part')->required(),
                    Money::make('cost'),
                ]),
                Display::make('hint')->content('Hint'),
            ]),
        Repeater::make('plain')->required()->max(2),
    ]);
}

function nullFilesForm(): FormConfig
{
    return FormConfig::make([
        Files::make('evidence')->required()->fileRules('file'),
        Files::make('bundle')->rules(['array'])->fileRules('file'),
    ]);
}

function looseRowsForm(): FormConfig
{
    return FormConfig::make([
        Repeater::make('rows')->fields([
            Text::make('name'),
            Text::make('kind'),
            File::make('photo')->accept('image/png')->if('kind', 'photo'),
            Money::make('price'),
        ]),
    ]);
}

function buttonsForm(): FormConfig
{
    return FormConfig::make([
        Text::make('kind'),
        Button::make()->label('Do it')->variant('secondary'),
        Button::make('archive')
            ->label('Archive')
            ->icon('archive')
            ->confirmTitle('Sure?')
            ->confirmMessage('No undo')
            ->deleteUrl('/items/1')
            ->ariaLabel('Archive item'),
        Button::make('make_rows')
            ->label('Rows')
            ->emit('make-rows')
            ->labelExpression("form.kind + ' rows'")
            ->disabledIf('!form.kind')
            ->if('kind', 'rows')
            ->attributes(['variant' => 'ghost', 'data-test' => 'rows']),
        Button::make('confirm')
            ->required()
            ->label(new HtmlString('<b>Confirm</b>'))
            ->label('Confirm plain')
            ->cancelLabel('Back'),
        Button::make('zero')->variant('0')->cancelLabel('')->confirmTitle('')->icon(''),
        Submit::make(),
        Submit::make('publish')->label(new HtmlString('<svg class="icon"></svg> <b>Publish</b>'))->class('ml-auto'),
        Submit::make('add')->label(new HtmlString('<svg></svg>'))->ariaLabel('Add')->icon('plus'),
        Submit::make('plain_save')->icon(null),
        DeleteButton::make(),
        DeleteButton::make('remove')
            ->label('Remove')
            ->deleteUrl('/items/2')
            ->confirmTitle('Remove it?')
            ->icon('trash-2')
            ->variant('destructive')
            ->disabled(),
        Button::make('unsafe')->label('Unsafe')->deleteUrl('javascript:alert(1)'),
        DeleteButton::make('scheme')->deleteUrl(" java\tscript:alert(1)"),
        Submit::make('tel')->deleteUrl('tel:+31101234567'),
    ]);
}

function recaptchaForm(): FormConfig
{
    return FormConfig::make([
        Text::make('name')->required(),
        Recaptcha::make(),
        Recaptcha::make('captcha')
            ->label('Captcha')
            ->action('contact')
            ->minScore(0.7)
            ->siteKey('own-key')
            ->required()
            ->rules(['string'])
            ->if('name', 'Ada'),
        Text::make('check')->rules(['nullable', 'recaptcha:,0.95x']),
        Submit::make(),
    ]);
}

function recaptchaAnswer(mixed $token): mixed
{
    return match ($token) {
        'good-submit' => ['success' => true, 'action' => 'submit', 'score' => 0.9],
        'good-contact' => ['success' => true, 'action' => 'contact', 'score' => 0.9],
        'low-contact' => ['success' => true, 'action' => 'contact', 'score' => 0.6],
        'edge' => ['success' => true, 'action' => 'submit', 'score' => 0.5],
        'high' => ['success' => true, 'action' => 'other', 'score' => 0.99],
        'string-score' => ['success' => true, 'action' => 'submit', 'score' => '0.9'],
        'no-score' => ['success' => true, 'action' => 'submit'],
        'truthy' => ['success' => 1, 'action' => 'submit', 'score' => 1],
        'no-success' => ['action' => 'submit', 'score' => 0.9],
        'string-success' => ['success' => 'true', 'action' => 'submit', 'score' => 0.9],
        'json-list' => Http::response('[true]', 200, ['Content-Type' => 'application/json']),
        'json-string' => Http::response('"success"', 200, ['Content-Type' => 'application/json']),
        'server-error' => Http::response(['success' => true, 'action' => 'submit', 'score' => 0.9], 500),
        'not-json' => Http::response('<html>', 200),
        'offline' => Http::failedConnection(),
        default => ['success' => false],
    };
}

function rulesForm(): FormConfig
{
    return FormConfig::make([
        Text::make('day')->rules(['nullable', 'date']),
        Text::make('starts_at')->rules(['nullable', 'date', 'after:2026-12-07 12:00']),
        Text::make('ends_at')->rules(['nullable', 'date', 'after_or_equal:starts_at']),
        Text::make('sizes')->rules(['nullable', 'array', 'in:small,medium,large']),
        Text::make('counts')->rules(['nullable', 'array', 'in:1,2']),
        Text::make('size')->rules(['nullable', 'in:small,medium,large']),
        Text::make('kind')->rules(['nullable']),
        Text::make('express')->rules(['nullable', 'boolean']),
        Text::make('weight')->rules(['required_unless:kind,null,empty,none', 'string']),
        Text::make('courier')->rules(['required_if:express,true', 'string']),
        Text::make('note')->rules(['required_if:kind,full,1', 'nullable', 'string']),
        Text::make('reason')->rules(['required_unless:kind,null']),
        Text::make('code')->uppercase()->charset('A-Z0-9'),
        Text::make('pin')->charset('a-z')->charset('0-9-')->rules(['nullable']),
        Email::make('mail')->charset('a-z@.'),
        Text::make('handle')->charset('a-z&&0-9/'),
        Text::make('digits_only')->charset('\\d'),
        Text::make('postcode')->rules(['nullable', 'size:6']),
        Text::make('quantity')->rules(['nullable', 'integer', 'size:12']),
        Text::make('ratio')->rules(['nullable', 'numeric', 'size:1.5']),
        Text::make('pair')->rules(['nullable', 'array', 'size:2']),
        Text::make('homepage')->rules(['sometimes', 'url']),
        Repeater::make('barrels')->fields([
            Text::make('kind'),
            Text::make('weight')->rules(['required_if:barrels.*.kind,full']),
        ]),
        Repeater::make('sites')->fields([
            Text::make('address')->rules(['nullable', 'url']),
            Text::make('feed')->rules(['nullable', 'url:https,ftp']),
        ]),
        Repeater::make('patterns')->fields([
            Text::make('slug')->rules(['nullable', 'regex:/^[a-z0-9-]+$/']),
            Text::make('reference')->rules(['nullable', 'regex:/^REF-\\d{4}$/i']),
            Text::make('title')->rules(['nullable', 'not_regex:/<[^>]*>/']),
            Text::make('word')->rules(['nullable', 'regex:~^\\w+$~u']),
            Text::make('ascii_word')->rules(['nullable', 'regex:/^\\w+$/']),
            Text::make('pair')->rules(['nullable', 'regex:/^(a|b),(c|d)$/']),
            Text::make('digits')->rules(['nullable', 'regex:{^\\d{2,3}$}']),
            Text::make('spaced')->rules(['nullable', "regex:/^ [a-z]+ # letters\n \\s? \\d+ $/x"]),
            Text::make('bracket')->rules(['nullable', 'regex:/^[[a]+$/']),
            Text::make('amp')->rules(['nullable', 'regex:/^[a&&b]+$/']),
            Text::make('quoted')->rules(['nullable', 'regex:/^\\Q1+1\\E$/']),
            Text::make('lines')->rules(['nullable', 'regex:/^b$/m']),
            Text::make('anchored')->rules(['nullable', 'regex:/b/A']),
            Text::make('commented')->rules(['nullable', 'regex:/^a(?#note)b$/']),
            Text::make('year')->rules(['nullable', 'regex:/^(?\'year\'\\d{4})$/']),
            Text::make('upto')->rules(['nullable', 'regex:/^a{,2}$/']),
            Text::make('braces')->rules(['nullable', 'regex:/^a{x}$/']),
            Text::make('boundary')->rules(['nullable', 'regex:/\\bcat\\b/']),
            Text::make('posix')->rules(['nullable', 'regex:/^[[:alpha:]]+$/']),
            Text::make('dot')->rules(['nullable', 'regex:/^.{3}$/u']),
            Text::make('vertical')->rules(['nullable', 'regex:/^a\\vb$/']),
            Text::make('horizontal')->rules(['nullable', 'regex:/^a\\hb$/u']),
            Text::make('nonword')->rules(['nullable', 'regex:/^[^\\W\\d]+$/']),
            Text::make('end')->rules(['nullable', 'regex:/^a\\Z/']),
            Text::make('inline')->rules(['nullable', 'regex:/^(?i)abc$/']),
            Text::make('hex')->rules(['nullable', 'regex:/^\\x{e9}$/u']),
            Text::make('nondigit')->rules(['nullable', 'regex:/^\\D+$/']),
            Text::make('dash')->rules(['nullable', 'regex:/^[\\d-]+$/']),
            Text::make('dollar')->rules(['nullable', 'regex:/^[$]+$/']),
            Text::make('upper')->rules(['nullable', 'regex:/^\\p{Lu}+$/u']),
            Text::make('letters')->rules(['nullable', 'regex:/^[[:alpha:][:digit:]]+$/u']),
            Text::make('not_letters')->rules(['nullable', 'regex:/^[[:^alpha:]]+$/u']),
            Text::make('dashes')->rules(['nullable', 'regex:/^[--a]+$/']),
            Text::make('ascii_alpha')->rules(['nullable', 'regex:/^[[:alpha:]]+$/']),
            Text::make('range_dash')->rules(['nullable', 'regex:/^[a-z-\\d]+$/']),
            Text::make('leading_bracket')->rules(['nullable', 'regex:/^[]-a]+$/']),
        ]),
    ]);
}

function validationForm(string $scenario): FormConfig
{
    return match ($scenario) {
        'everything' => everythingForm(),
        'conditions' => conditionsForm(),
        'definition', 'themed_definition' => ProfileForm::make(),
        'booking' => BookingForm::make(),
        'shipment' => ShipmentForm::make(),
        'checkout' => checkoutForm(),
        'dates', 'themed_dates' => datesForm(),
        'times', 'themed_times' => timesForm(),
        'selects', 'themed_selects' => selectsForm(),
        'choices', 'themed_choices' => choicesForm(),
        'tags', 'themed_tags' => tagsForm(),
        'content', 'themed_content' => contentForm(),
        'sections', 'themed_sections' => sectionsForm(),
        'steps' => stepsForm(),
        'files' => filesForm(),
        'repeater', 'themed_repeater' => repeaterForm(),
        'rows', 'themed_rows' => rowsForm(),
        'null_files' => nullFilesForm(),
        'loose_rows' => looseRowsForm(),
        'buttons', 'themed_buttons' => buttonsForm(),
        'recaptcha', 'unconfigured_recaptcha' => recaptchaForm(),
        'rules' => rulesForm(),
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

function recordedValidationResult(string $scenario, array $input): array
{
    if ($scenario !== 'recaptcha') {
        return validationResult(validationForm($scenario), $input);
    }

    $before = count(Http::recorded());
    $result = validationResult(validationForm($scenario), $input);

    return [
        ...$result,
        'sent' => array_map(
            function (array $pair): array {
                parse_str($pair[0]->body(), $form);

                return $form;
            },
            array_slice(Http::recorded()->all(), $before),
        ),
    ];
}

function scenarioForm(string $scenario): array
{
    return match ($scenario) {
        'everything', 'themed_everything' => everythingForm()->jsonSerialize(),
        'bare' => FormConfig::make([Text::make('title')])->jsonSerialize(),
        'conditions' => conditionsForm()->jsonSerialize(),
        'definition', 'themed_definition' => ProfileForm::make()->jsonSerialize(),
        'booking' => BookingForm::make()->jsonSerialize(),
        'shipment' => ShipmentForm::make()->jsonSerialize(),
        'contact' => ContactForm::make()->jsonSerialize(),
        'get_query' => queryForm('get', null)->jsonSerialize(),
        'get_query_opted_out' => queryForm('GET', false)->jsonSerialize(),
        'post_query_ignored' => queryForm('POST', null)->jsonSerialize(),
        'post_query_opted_in' => queryForm('POST', true)->jsonSerialize(),
        'dates', 'themed_dates' => datesForm()->jsonSerialize(),
        'times', 'themed_times' => timesForm()->jsonSerialize(),
        'selects', 'themed_selects' => selectsForm()->jsonSerialize(),
        'choices', 'themed_choices' => choicesForm()->jsonSerialize(),
        'tags', 'themed_tags' => tagsForm()->jsonSerialize(),
        'content', 'themed_content' => contentForm()->jsonSerialize(),
        'sections', 'themed_sections' => sectionsForm()->jsonSerialize(),
        'steps' => stepsForm()->jsonSerialize(),
        'files' => filesForm()->jsonSerialize(),
        'repeater', 'themed_repeater' => repeaterForm()->jsonSerialize(),
        'rows', 'themed_rows' => rowsForm()->jsonSerialize(),
        'null_files' => nullFilesForm()->jsonSerialize(),
        'loose_rows' => looseRowsForm()->jsonSerialize(),
        'buttons', 'themed_buttons' => buttonsForm()->jsonSerialize(),
        'recaptcha', 'themed_recaptcha' => recaptchaForm()->jsonSerialize(),
        'rules' => rulesForm()->jsonSerialize(),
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
    $app['config']->set('app.timezone', $themed ? 'Europe/Amsterdam' : 'UTC');
    $app['config']->set('form-builder.dates', [
        'display_format' => $themed ? 'DD-MM-YYYY' : null,
        'timezone' => $themed ? 'browser' : null,
        'validate_bounds' => $themed,
        'week_starts_on' => $themed ? 3 : null,
        'week_numbers' => $themed,
        'marked_dates_route' => $themed ? 'calendar.marked' : null,
    ]);
    $app['config']->set('form-builder.key_value.masked_key_pattern', $themed ? 'apikey|secret' : 'password|secret|token');
    $app['config']->set('form-builder.money.currency', $themed ? 'gbp' : 'EUR');
    $app['config']->set('form-builder.translatable', [
        'locales' => $themed ? ['nl', 'fy'] : null,
        'locale_names' => $themed ? ['fy' => 'Frysk'] : null,
    ]);
    $app['config']->set('form-builder.wysiwyg.default-editor', $themed ? 'trix' : 'quill');
    $editors = Arr::except($app['config']->get('form-builder.wysiwyg.editors') ?? [], 'trix');
    $app['config']->set('form-builder.wysiwyg.editors', $themed ? [...$editors, 'trix' => ['options' => ['toolbar' => false]]] : $editors);
    $app['config']->set('form-builder.wysiwyg.profiles.email', $themed ? ['bold', 'link', 'bold'] : Wysiwyg::DEFAULT_PROFILES['email']);
    $app['config']->set('form-builder.buttons.submit_icon', $themed ? 'save' : null);
    $app['config']->set('form-builder.recaptcha', [
        'site_key' => $themed ? 'themed-site-key' : 'site-key',
        'secret_key' => $scenario === 'unconfigured_recaptcha' ? '' : 'test-secret',
        'default_action' => $themed ? 'login' : 'submit',
        'default_score' => $themed ? 0.3 : 0.5,
        'enabled' => true,
    ]);
    $app->setLocale($themed ? 'nl' : 'en');
}

$props = [];

foreach ($scenarios as $scenario => $query) {
    configureScenario($app, $scenario);
    $app->instance('request', Request::create("/forms/{$scenario}?{$query}"));

    $props[$scenario] = scenarioForm($scenario);
}

$validation = [];

Http::preventStrayRequests();
Http::fake(fn (SentRequest $request) => recaptchaAnswer($request->data()['response'] ?? null));

foreach ($validationScenarios as $scenario => $inputs) {
    configureScenario($app, $scenario);

    $validation[$scenario] = [
        'rules' => (object) validationForm($scenario)->getRules(),
        'attributes' => (object) validationForm($scenario)->getAttributes(),
        'results' => array_map(fn (array $input): array => recordedValidationResult($scenario, $input), $inputs),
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
