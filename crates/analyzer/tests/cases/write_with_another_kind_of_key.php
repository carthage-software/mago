<?php

declare(strict_types=1);

namespace WriteWithAnotherKindOfKey;

/** @param array<string, int> $counts */
function add_int_key(array $counts, int $id): void
{
    $counts[$id] = 1;

    \Mago\confirm($counts, 'non-empty-array<int|string, int>');

    foreach ($counts as $key => $_) {
        \Mago\confirm($key, 'int|string');
    }
}

/** @param array<int, int> $counts */
function add_string_key(array $counts, string $name): void
{
    $counts["name:{$name}"] = 1;

    \Mago\confirm($counts, 'non-empty-array<int|truthy-non-decimal-int-string, int>');
}
