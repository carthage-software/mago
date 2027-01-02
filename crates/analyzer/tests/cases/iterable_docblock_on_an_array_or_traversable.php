<?php

declare(strict_types=1);

namespace IterableDocblockOnAnArrayOrTraversable;

/** @return iterable<int, string> */
function rows(): array|\Traversable
{
    return ['a'];
}

/** @return iterable<int, string> */
function collection(): array|\ArrayObject
{
    return ['a'];
}

/** @return iterable<int, string> */
function traversable(): \Traversable // @mago-expect analysis:docblock-type-mismatch
{
    return new \ArrayIterator(['a']);
}

final class Table
{
    /** @param iterable<int, string> $rows */
    public function __construct(
        private array|\Traversable $rows,
    ) {}

    public function join(): string
    {
        $joined = '';
        foreach ($this->rows as $row) {
            $joined .= $row;
        }

        return $joined;
    }
}

\Mago\confirm(rows(), 'iterable<int, string>');
\Mago\confirm(collection(), 'ArrayObject<array-key, mixed>|array<array-key, mixed>');
\Mago\confirm(traversable(), 'Traversable<mixed, mixed>');
