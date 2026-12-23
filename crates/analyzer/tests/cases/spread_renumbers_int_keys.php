<?php

declare(strict_types=1);

/**
 * @param array<positive-int, string> $positive
 */
function spread_renumbers_int_keys_after_a_string_key(array $positive): void
{
    foreach (['id' => 1, ...$positive] as $key => $_) {
        if ($key === 0) {
            echo 'renumbered';
        }
    }
}

/**
 * @param array<positive-int, string> $positive
 */
function spread_does_not_overwrite_a_known_int_key(array $positive): int
{
    $values = [10 => 1, ...$positive];

    return $values[10];
}
