<?php

declare(strict_types=1);

/**
 * @param list<int> $list
 *
 * @return list<non-negative-int>
 */
function keys_of_unpacked(array $list): array
{
    return array_keys(...[$list]);
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 */
function identity(mixed $value = null): mixed
{
    return $value;
}

function unpacked_identity(): int
{
    return identity(...[1]);
}
