<?php

declare(strict_types=1);

function haystack_needs_int(int $value): void
{
    echo $value;
}

/**
 * @param array<string, string> $map
 */
function haystack_needs_string_map(array $map): void
{
    echo count($map);
}

/**
 * @param list<int|false> $values
 * @param array<string, string|null> $map
 */
function haystack_narrowing(array $values, array $map): void
{
    if (!in_array(false, $values, true) && $values !== []) {
        haystack_needs_int($values[0]);
    }

    if (!in_array(null, $map, true)) {
        haystack_needs_string_map($map);
    }

    if (in_array(false, $values, true) && $values !== []) {
        // @mago-expect analysis:possibly-false-argument
        haystack_needs_int($values[0]);
    }
}
