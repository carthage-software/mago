<?php

declare(strict_types=1);

/**
 * @template TKey of array-key
 * @template TValue
 */
final class StaticBoundsCollection
{
    /**
     * @param array<TKey, TValue> $items
     */
    public function __construct(
        public array $items,
    ) {}

    /**
     * @template TFlatMapKey of array-key
     * @template TFlatMapValue
     *
     * @param callable(TValue, TKey): array<TFlatMapKey, TFlatMapValue> $callback
     *
     * @return static<TFlatMapKey, TFlatMapValue>
     */
    public function flatMap(callable $callback): static
    {
        $items = [];
        foreach ($this->items as $key => $value) {
            foreach ($callback($value, $key) as $flat_key => $flat_value) {
                $items[$flat_key] = $flat_value;
            }
        }

        return new static($items);
    }
}

function static_bounds_any_array(): array
{
    return [1 => new stdClass()];
}

/**
 * @param StaticBoundsCollection<int, string> $collection
 *
 * @return StaticBoundsCollection<array-key, mixed>
 */
function static_bounds_flat_map(StaticBoundsCollection $collection): StaticBoundsCollection
{
    return $collection->flatMap(fn(string $_value): array => static_bounds_any_array());
}
