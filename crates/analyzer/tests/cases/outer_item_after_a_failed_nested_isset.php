<?php

declare(strict_types=1);

/** @param list<array{id: int, name: string}> $rows */
function default_for_a_row(array $rows): int
{
    if (!isset($rows[0]['name'])) {
        $row = $rows[0] ?? [];

        return count($row);
    }

    return 2;
}

/** @param array{x: array{y?: int}}|null $value */
function outer_item_of_a_nullable_shape(?array $value): string
{
    if (isset($value['x']['y'])) {
        return 'y';
    } elseif (isset($value['x'])) {
        return 'x';
    } else {
        return 'none';
    }
}

/** @param array{x: array{y?: int}}|null $value */
function null_passes_a_negated_isset(?array $value): string
{
    if (!isset($value['x']['y'])) {
        return $value === null ? 'null' : 'no y';
    }

    return 'y';
}

/** @param array{x: array{y?: int}}|false $value */
function false_passes_a_negated_isset(array|false $value): string
{
    if (!isset($value['x']['y'])) {
        return is_array($value) ? 'no y' : 'false';
    }

    return 'y';
}

/** @param array{x: array{y?: int}}|array{z: int} $value */
function other_shape_passes_a_negated_isset(array $value): string
{
    if (!isset($value['x']['y'])) {
        return isset($value['z']) ? 'z' : 'no y';
    }

    return 'y';
}

/** @param array{x: array{y?: int}}|array{z: int} $value */
function outer_item_one_shape_lacks(array $value): string
{
    if (isset($value['x']['y'])) {
        return 'y';
    }

    return isset($value['x']) ? 'x' : 'z';
}

/** @param array{value: int}|null $result */
function default_for_an_item_of_null(?array $result): string
{
    if (isset($result['value'])) {
        return 'value';
    }

    // @mago-expect analysis:redundant-null-coalesce
    return $result['value'] ?? 'none';
}
