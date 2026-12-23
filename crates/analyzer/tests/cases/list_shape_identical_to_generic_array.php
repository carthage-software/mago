<?php

declare(strict_types=1);

/**
 * @param list{string} $values
 */
function list_shape_identical_take_one(array $values): void
{
    echo $values[0];
}

/**
 * @param list<string> $values
 */
function list_shape_identical_take_strings(array $values): void
{
    echo count($values);
}

/**
 * @param list{0: string, 1?: stdClass, 2?: string} $row
 * @param array<int, string> $expected
 */
function list_shape_identical_drops_items_that_cannot_fit(array $row, array $expected): void
{
    if ($row === $expected) {
        list_shape_identical_take_one($row);
    }
}

/**
 * @param list{0?: int, ...<string>} $row
 * @param array<int, string> $expected
 */
function list_shape_identical_can_be_empty(array $row, array $expected): void
{
    if ($row === $expected) {
        list_shape_identical_take_strings($row);
    }
}

/**
 * @param list{0: string, ...<string|int>} $row
 * @param array<int, string> $expected
 */
function list_shape_identical_narrows_the_rest(array $row, array $expected): void
{
    if ($row === $expected) {
        list_shape_identical_take_strings($row);
    }
}
