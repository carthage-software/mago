<?php

declare(strict_types=1);

function array_merge_keeps_keys_take_int(int $value): void
{
    echo $value;
}

/**
 * @param array<lowercase-string, string> $lowercase
 * @param array<'x'|'y', string> $literals
 * @param array<positive-int, string> $positive
 */
function array_merge_keeps_keys_a_generic_array_cannot_hold(array $lowercase, array $literals, array $positive): void
{
    $merged_lowercase = array_merge(['ID' => 1, 'id' => 2], $lowercase);
    array_merge_keeps_keys_take_int($merged_lowercase['ID']);

    $merged_literals = array_merge(['id' => 1, 'x' => 2], $literals);
    array_merge_keeps_keys_take_int($merged_literals['id']);

    foreach (array_merge(['id' => 1], $positive) as $key => $_) {
        if ($key === 0) {
            echo 'renumbered';
        }
    }
}
