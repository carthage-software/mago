<?php

declare(strict_types=1);

function next_item(): mixed
{
    return null;
}

function in_while(): void
{
    /** @var mixed $item */
    $item = next_item();
    while (is_array($item) && !empty($item['name'])) {
        /** @var mixed $item */
        $item = next_item();
    }
}

function assigned(): bool
{
    /** @var mixed $item */
    $item = next_item();
    $named = is_array($item) && !empty($item['name']);

    return $named;
}

/** @param array<string, mixed>|null $item */
function nullable_array(?array $item): void
{
    while ($item !== null && !empty($item['name'])) {
        $item = null;
    }
}
