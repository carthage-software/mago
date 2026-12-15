<?php

declare(strict_types=1);

/** @return list{'a', 'b', null, null} */
function array_pad_literal_right(): array
{
    return array_pad(['a', 'b'], 4, null);
}

/** @return list{null, 'a', 'b'} */
function array_pad_literal_left(): array
{
    return array_pad(['a', 'b'], -3, null);
}

/** @return list{'a', 'b'} */
function array_pad_literal_unchanged(): array
{
    return array_pad(['a', 'b'], 2, null);
}

function array_pad_keeps_guaranteed_items(string $foo): string
{
    [$a, $b] = array_pad(explode(':', $foo), 2, null);

    return $a . (string) $b;
}

/**
 * @param list{0: int, 1?: int} $shape
 *
 * @return list{int, int|null, null}
 */
function array_pad_shape_right(array $shape): array
{
    return array_pad($shape, 3, null);
}

/**
 * @param list{0: int, 1?: int} $shape
 *
 * @return list{null, int|null, int}
 */
function array_pad_shape_left(array $shape): array
{
    return array_pad($shape, -3, null);
}
