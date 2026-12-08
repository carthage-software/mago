<?php

declare(strict_types=1);

/**
 * @param list{int}|false $source
 */
function first(array|false $source): ?int
{
    // @mago-expect analysis:possibly-invalid-array-access
    [$value] = $source;

    return $value;
}

/**
 * @param array{name: string}|int $source
 */
function name(array|int $source): ?string
{
    // @mago-expect analysis:possibly-invalid-array-access
    ['name' => $name] = $source;

    return $name;
}
