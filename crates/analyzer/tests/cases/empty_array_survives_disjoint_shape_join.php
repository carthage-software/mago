<?php

declare(strict_types=1);

/**
 * @param array{a: int}|array{} $first
 */
function joined(array $first, bool $pick): string
{
    $value = $pick ? $first : ['c' => true];

    if ($value === []) {
        return 'empty';
    }

    return 'full';
}

/**
 * @param list<array{a: int}|array{}> $items
 */
function appended(array $items): int
{
    $items[] = ['c' => true];

    $empty = 0;
    foreach ($items as $item) {
        if ($item === []) {
            $empty++;
        }
    }

    return $empty;
}

/**
 * @param list<array{a: int}|array{}> $items
 */
function appended_scalar(array $items): int
{
    $items[] = 5;

    $empty = 0;
    foreach ($items as $item) {
        if ($item === []) {
            $empty++;
        }
    }

    return $empty;
}
