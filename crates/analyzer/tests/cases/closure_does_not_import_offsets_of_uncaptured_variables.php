<?php

declare(strict_types=1);

/**
 * @param array<string, int> $attributes
 */
function closure_parameter_shadows_offset(array $attributes, string $code): Closure
{
    $attributes[$code] = 1;

    return function (string $code) use ($attributes): ?int {
        return isset($attributes[$code]) ? $attributes[$code] : null;
    };
}

/**
 * @param array<string, int> $attributes
 */
function closure_captures_offset(array $attributes, string $code): Closure
{
    $attributes[$code] = 1;

    return function () use ($attributes, $code): int {
        // @mago-expect analysis:redundant-condition
        return isset($attributes[$code]) ? $attributes[$code] : 0;
    };
}
