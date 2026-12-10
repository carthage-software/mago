<?php

declare(strict_types=1);

/**
 * @param non-empty-list<int> $list
 * @return list<int>
 */
function self_assignment_keeps_offset_facts(array $list): array
{
    $key = array_key_last($list);
    $list = $list;
    $list[$key] = 5;

    return $list;
}

/**
 * @param array<string, int|string> $values
 */
function self_assignment_keeps_narrowed_offset(array $values, string $key): int
{
    if (!isset($values[$key]) || !is_int($values[$key])) {
        return 0;
    }

    $values = $values;

    return $values[$key];
}

/**
 * @param array<array-key, int> $values
 * @return list<int>
 */
function self_assignment_still_applies_var_docblock(array $values): array
{
    /** @var list<int> $values */
    $values = $values;

    return $values;
}
