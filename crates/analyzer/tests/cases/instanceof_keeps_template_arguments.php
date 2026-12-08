<?php

declare(strict_types=1);

/**
 * @template TKey of array-key
 * @template TValue
 */
final class Collection
{
    /**
     * @param TValue $value
     */
    public function __construct(
        private mixed $value,
    ) {}

    /** @return TValue */
    public function first(): mixed
    {
        return $this->value;
    }

    /** @param TKey $key */
    public function has(int|string $key): bool
    {
        return $key !== '';
    }
}

/**
 * @template K of array-key
 * @template V
 *
 * @param Collection<K, V>|null $items
 *
 * @return V|null
 */
function first_of(?Collection $items): mixed
{
    if ($items instanceof Collection) {
        return $items->first();
    }

    return null;
}
