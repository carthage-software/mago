<?php

declare(strict_types=1);

/**
 * @param list{'pipe', 'r'} $descriptor
 *
 * @return list{'pipe', 'r', 7, 8}
 */
function padded(array $descriptor): array
{
    return $descriptor + [5, 6, 7, 8];
}

/**
 * @param list{0: int, 1?: string} $short
 *
 * @return list{int, string|'b', 'c'}
 */
function filled(array $short): array
{
    return $short + ['a', 'b', 'c'];
}
