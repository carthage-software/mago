<?php

declare(strict_types=1);

/**
 * @template TShape of array{a: int}
 *
 * @param TShape $shape
 */
function array_cast_reads_template_bound_shape(array $shape): int
{
    $array = (array) $shape;

    return $array['a'];
}

/**
 * @template TEither of string|list<string>
 *
 * @param TEither $either
 *
 * @return list<string>
 */
function array_cast_reads_template_bound_union(string|array $either): array
{
    return (array) $either;
}
