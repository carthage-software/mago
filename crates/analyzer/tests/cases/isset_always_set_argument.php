<?php

declare(strict_types=1);

function first(int $count, ?string $name): bool
{
    // @mago-expect analysis:redundant-isset-check
    return isset($count, $name);
}

function last(int $count, ?string $name): void
{
    // @mago-expect analysis:redundant-isset-check
    if (isset($name, $count)) {
        echo $name;
    }
}

/** @param array{id: int} $row */
function from_docblock(array $row, ?string $name): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return isset($row['id'], $name);
}

/** @param list<int> $items */
function maybe_set(array $items, ?int $count, ?string $name): bool
{
    return isset($items[0], $count, $name);
}
