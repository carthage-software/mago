<?php

declare(strict_types=1);

/**
 * @param list<mixed> $list
 */
function array_column_take_list(array $list): void
{
    echo count($list);
}

/**
 * @param array<string, object> $objects
 */
function array_column_without_index_key_returns_a_list(array $objects, ?string $index): void
{
    array_column_take_list(array_column($objects, 'id'));
    /** @mago-expect analysis:possibly-invalid-argument */
    array_column_take_list(array_column($objects, 'id', $index));
    /** @mago-expect analysis:possibly-invalid-argument */
    array_column_take_list(array_column($objects, 'id', 'name'));
}
