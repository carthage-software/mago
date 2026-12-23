<?php

declare(strict_types=1);

/**
 * @param array{a: int, b?: string}|Traversable<string, float> $named
 */
function spread_of_union_keeps_shape_keys_optional(array|Traversable $named): int|float|null
{
    $values = [...$named];

    return $values['a'] ?? null;
}

/**
 * @param array{a: int, b?: string}|Traversable<string, float> $named
 */
function spread_of_union_keeps_an_earlier_value(array|Traversable $named): int|float
{
    $values = ['a' => true, ...$named];

    // @mago-expect analysis:invalid-return-statement
    return $values['a'];
}
