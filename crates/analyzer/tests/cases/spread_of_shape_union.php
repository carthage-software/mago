<?php

declare(strict_types=1);

/**
 * @param array{type: 'a', a: int}|array{type: 'b', b: string} $event
 */
function kind(array $event): string
{
    $tagged = [...$event, 'z' => 1];

    return $tagged['type'] === 'a' ? 'first' : 'second';
}

/**
 * @param list{'pipe', 'r'}|list{'file', string, 'w'} $descriptor
 */
function opens_file(array $descriptor): bool
{
    $extended = [...$descriptor, 5];

    return $extended[0] === 'pipe';
}

/**
 * @param array{a: int}|array{b: string} $value
 *
 * @return array{a?: int, b?: string, c: 1}
 */
function tagged(array $value): array
{
    return [...$value, 'c' => 1];
}
