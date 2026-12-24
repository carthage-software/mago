<?php

declare(strict_types=1);

/** @param array<int, ?string> $values */
function next_value(array $values, int $index): string
{
    if ($values[$index + 1] === null) {
        return '';
    }

    return $values[$index + 1];
}

/** @param array<int, ?string> $values */
function previous_value(array $values, int $index): string
{
    if (isset($values[$index - 1])) {
        return $values[$index - 1];
    }

    return '';
}

/** @param array<int, array{x: int}|int> $values */
function write_nested(array $values, int $index): void
{
    if (is_array($values[$index + 1])) {
        $values[$index + 1]['x'] = 1;
    }
}

/** @param array<int, ?string> $values */
function after_index_change(array $values, int $index): string
{
    if ($values[1 + $index] === null) {
        return '';
    }

    $index++;

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return $values[1 + $index];
}

/** @param array<int, ?string> $values */
function after_other_operand_change(array $values, int $index, int $offset): string
{
    if ($values[$index - $offset] === null) {
        return '';
    }

    $offset = 0;

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return $values[$index - $offset];
}
