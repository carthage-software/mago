<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $value
 */
function class_of(mixed $value): string
{
    return $value::class;
}

function class_of_mixed(mixed $value): string
{
    return $value::class;
}
