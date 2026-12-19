<?php

declare(strict_types=1);

/**
 * @param array{0: 'x'}|'xbc' $value
 */
function nested_string_offset_write_takes_result(array|string $value): void
{
    echo is_string($value) ? $value : $value[0];
}

/**
 * @param array{key: 'abc'|array{}} $values
 */
function nested_string_offset_write_updates_the_string(array $values): void
{
    $values['key'][0] = 'x';

    nested_string_offset_write_takes_result($values['key']);
}

/**
 * @template T of 'abc'|array{}
 *
 * @param T $value
 */
function nested_string_offset_write_on_a_template(array|string $value): string
{
    $value[0] = 'x';
    nested_string_offset_write_takes_result($value);

    return $value[0];
}
