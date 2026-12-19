<?php

declare(strict_types=1);

/**
 * @param array<string, mixed> $values
 */
function parse_str_result_takes_string_keys(array $values): int
{
    return count($values);
}

/**
 * @param array<array-key, mixed> $values
 */
function parse_str_result_takes_any_keys(array $values): int
{
    return count($values);
}

function parse_str_result_keys_may_be_ints(string $query): int
{
    $result = [];
    $multibyte = [];
    parse_str($query, $result);
    mb_parse_str($query, $multibyte);

    return parse_str_result_takes_any_keys($result) + parse_str_result_takes_any_keys($multibyte);
}

function parse_str_result_is_not_string_keyed(): int
{
    $result = [];
    parse_str('0=1', $result);

    return parse_str_result_takes_string_keys($result); // @mago-expect analysis:less-specific-argument
}
