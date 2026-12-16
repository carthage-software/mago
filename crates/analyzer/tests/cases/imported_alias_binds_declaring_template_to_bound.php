<?php

declare(strict_types=1);

/**
 * @template T of ArrayAccess
 *
 * @phpstan-type ItemList list<T>
 */
class AliasCollection
{
    /**
     * @param ItemList $items
     *
     * @return ItemList
     */
    public function own(array $items): array
    {
        return $items;
    }
}

/**
 * @phpstan-import-type ItemList from AliasCollection
 */
final class AliasImporter
{
    /**
     * @return ItemList
     */
    public function give(): array
    {
        return [new ArrayObject()];
    }

    /**
     * @param ItemList $items
     */
    public function count(array $items): int
    {
        return count($items);
    }

    public function wrong(): int
    {
        // @mago-expect analysis:possibly-invalid-argument
        return $this->count([new stdClass()]);
    }
}
