<?php

declare(strict_types=1);

function getdate_weekday_is_a_name(): string
{
    return getdate()['weekday'];
}

/**
 * @return array<string, null|string>
 */
function ini_get_all_has_an_entry_per_setting(): array
{
    $settings = ini_get_all('date');
    if ($settings === false) {
        return [];
    }

    $values = [];
    foreach ($settings as $name => $setting) {
        $values[$name] = $setting['local_value'];
    }

    return $values;
}

/**
 * @return array<string, null|string>|false
 */
function ini_get_all_without_details_has_the_values(): array|false
{
    return ini_get_all('date', false);
}

function localeconv_counts_and_flags_are_ints(float $price): string
{
    $locale = localeconv();
    $number = number_format($price, $locale['frac_digits'], $locale['mon_decimal_point'], $locale['mon_thousands_sep']);

    return $locale['p_cs_precedes'] === 1 ? $locale['currency_symbol'] . $number : $number . $locale['currency_symbol'];
}

/**
 * @return array<int, int>
 */
function localeconv_mon_grouping_is_an_array(): array
{
    return localeconv()['mon_grouping'];
}

function password_get_info_of_an_unknown_hash_has_no_algo(string $hash): bool
{
    return password_get_info($hash)['algo'] === null;
}
