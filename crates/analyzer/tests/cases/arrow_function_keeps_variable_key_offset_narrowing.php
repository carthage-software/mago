<?php

declare(strict_types=1);

/**
 * @param array<string, ?string> $map
 */
function arrow_function_keeps_variable_key_offset_narrowing(array $map, string $key): string
{
    if (($map[$key] ?? null) === null) {
        return 'none';
    }

    $arrow = fn(): string => $map[$key];

    return $arrow();
}

/**
 * @param array<string, ?string> $map
 */
function arrow_function_parameter_hides_the_key(array $map, string $key): string
{
    if (($map[$key] ?? null) === null) {
        return 'none';
    }

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    $arrow = fn(string $key): string => $map[$key];

    return $arrow('other');
}
