<?php

declare(strict_types=1);

/**
 * @template TKey
 *
 * @param array<TKey, int> $values
 *
 * @return array<TKey, int>
 */
function same(array $values): array
{
    return $values;
}

/**
 * @template TKey
 */
final class Holder
{
    /**
     * @param array<TKey, int> $values
     */
    public function take(array $values): int
    {
        return count($values);
    }
}
