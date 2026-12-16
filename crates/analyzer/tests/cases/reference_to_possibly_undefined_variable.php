<?php

declare(strict_types=1);

function reference_push_maybe_undefined(bool $flag): void
{
    if ($flag) {
        $items = [];
    }

    // @mago-expect analysis:possibly-null-argument
    array_push($items, 1);
}

/**
 * @throws RuntimeException
 */
function reference_may_throw(int $value): int
{
    if ($value > 1) {
        throw new RuntimeException('x');
    }

    return $value;
}

function reference_unshift_after_try(int $value): void
{
    try {
        $items = [reference_may_throw($value)];
    } catch (RuntimeException) {
    }

    // @mago-expect analysis:possibly-null-argument
    array_unshift($items, 1);
}

function reference_out_parameter(bool $flag, string $subject): int
{
    if ($flag) {
        $matches = [];
    }

    preg_match('/a/', $subject, $matches);

    return count($matches);
}

function reference_defined(): int
{
    $items = [];
    array_push($items, 1);

    return count($items);
}
