<?php

declare(strict_types=1);

/**
 * @return array{a: string, b: string}|null
 *
 * @ignore-nullable-return
 */
function ignored_null_row(): ?array
{
    return rand(0, 1) === 1 ? ['a' => 'x', 'b' => 'y'] : null;
}

/**
 * @return array{a: string, b: string}|false
 *
 * @ignore-falsable-return
 */
function ignored_false_row(): array|false
{
    return rand(0, 1) === 1 ? ['a' => 'x', 'b' => 'y'] : false;
}

/**
 * @return array{a: array{x: int, y: int}, b: int}|null
 *
 * @ignore-nullable-return
 */
function ignored_null_nested_row(): ?array
{
    return rand(0, 1) === 1 ? ['a' => ['x' => 1, 'y' => 2], 'b' => 3] : null;
}

/**
 * @return array{a: string, b: string}|null
 */
function null_row(): ?array
{
    return rand(0, 1) === 1 ? ['a' => 'x', 'b' => 'y'] : null;
}

/**
 * @return array{a: string, b: string}
 */
function write_to_ignored_null(): array
{
    $row = ignored_null_row();
    $row['a'] = 'z';

    return $row;
}

/**
 * @return array{a: string, b: string}
 */
function write_to_ignored_false(): array
{
    $row = ignored_false_row();
    $row['a'] = 'z';

    return $row;
}

/**
 * @return array{a: array{x: int, y: int}, b: int}
 */
function nested_write_to_ignored_null(): array
{
    $row = ignored_null_nested_row();
    $row['a']['x'] = 5;

    return $row;
}

/**
 * @return array{a: string, b: string}
 */
function write_to_null(): array
{
    $row = null_row();
    $row['a'] = 'z';

    return $row; // @mago-expect analysis:invalid-return-statement
}
