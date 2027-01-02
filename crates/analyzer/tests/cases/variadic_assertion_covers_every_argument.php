<?php

declare(strict_types=1);

/** @assert string $values */
function assert_all_strings(mixed ...$values): void
{
    if (array_filter($values, is_string(...)) !== $values) {
        exit(1);
    }
}

/** @assert-if-true string $values */
function are_all_strings(mixed ...$values): bool
{
    return $values !== [] && array_filter($values, is_string(...)) === $values;
}

/** @assert-if-true float $value */
function is_a_float(mixed $value): bool
{
    return is_float($value);
}

/** @assert-if-true !float $value */
function is_no_float(mixed $value): bool
{
    return !is_float($value);
}

function unconditional_variadic_assertion(int|string $first, int|string $second, int|string $third): void
{
    assert_all_strings($first, $second);
    \Mago\confirm($first, 'string');
    \Mago\confirm($second, 'string');
    \Mago\confirm($third, 'int|string');
}

function conditional_variadic_assertion(int|string $first, int|string $second): void
{
    if (are_all_strings($first, $second)) {
        \Mago\confirm($first, 'string');
        \Mago\confirm($second, 'string');
    } else {
        \Mago\confirm($first, 'int|string');
        \Mago\confirm($second, 'int|string');
    }

    if (!are_all_strings($first)) {
        \Mago\confirm($first, 'int');
    }
}

/** @param list<int|string> $items */
function unpacked_variadic_assertion(array $items): void
{
    if (are_all_strings(...$items)) {
        \Mago\confirm($items, 'list<int|string>');
    }
}

function reports_on_every_argument(string $string, int $int): void
{
    // @mago-expect analysis:impossible-type-comparison
    if (are_all_strings($string, $int)) {
        return;
    }

    // @mago-expect analysis:redundant-type-comparison(2)
    if (are_all_strings($string, 'x' . $string, trim($string), $string)) {
        return;
    }

    // @mago-expect analysis:impossible-type-comparison
    if (is_a_float($int)) {
        return;
    }

    // @mago-expect analysis:redundant-type-comparison
    // @mago-expect analysis:redundant-condition
    if (is_no_float($int)) {
        return;
    }
}
