<?php

declare(strict_types=1);

/**
 * @param array{1: 0} $_values
 */
function array_plain_variable_key_take_incremented(array $_values): void
{
}

/**
 * @param array{'b': 'b'} $_values
 */
function array_plain_variable_key_take_assigned(array $_values): void
{
}

/**
 * @param array{0: 0} $_values
 */
function array_plain_variable_key_take_offset(array $_values): void
{
}

function array_plain_variable_key_read_after_value(): void
{
    $index = 0;
    array_plain_variable_key_take_incremented([$index => $index++]);

    $key = 'a';
    array_plain_variable_key_take_assigned([$key => ($key = 'b')]);

    $values = [0];
    array_plain_variable_key_take_offset([$values[0] => $values[0]++]);
}
