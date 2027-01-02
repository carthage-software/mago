<?php

declare(strict_types=1);

function search_for_false(string|false $first, int|false|null $second): void
{
    if (in_array(false, [$first, $second], true)) {
        \Mago\confirm($first, 'false|string');

        return;
    }

    \Mago\confirm($first, 'string');
    \Mago\confirm($second, 'int|null');
}

function search_for_null(?string $first, ?int $second): int
{
    if (in_array(null, [$first, $second], true)) {
        return 0;
    }

    return strlen($first) + $second;
}

function search_in_one_value(?string $only): void
{
    if (in_array(null, [$only], true)) {
        \Mago\confirm($only, 'null');
    } else {
        \Mago\confirm($only, 'string');
    }
}

function search_in_computed_values(bool $flag, ?int $number): void
{
    if (!in_array(true, [$flag, $number !== null], true)) {
        \Mago\confirm($flag, 'false');
        \Mago\confirm($number, 'null');
    }
}

function search_in_unpacked_values(?int $number): void
{
    if (!in_array(null, [$number, ...[1]], true)) {
        \Mago\confirm($number, 'int|null');
    }
}
