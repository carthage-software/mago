<?php

declare(strict_types=1);

function array_map_void_callback_log(int $value): void
{
    echo $value;
}

/**
 * @return array{a: null}
 */
function array_map_void_callback_holds_null(): array
{
    return array_map('array_map_void_callback_log', ['a' => 1]);
}

/**
 * @return list<null>
 */
function array_map_void_callback_over_two_arrays(): array
{
    return array_map('array_map_void_callback_log', [1], [2]);
}
