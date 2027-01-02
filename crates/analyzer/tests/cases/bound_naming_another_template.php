<?php

declare(strict_types=1);

/**
 * @template V
 * @template TList of list<V>
 */
class Groups
{
    /** @var TList|null */
    public static ?array $last = null;

    /** @param TList $first */
    public function __construct(
        public array $first,
    ) {}

    /** @return TList */
    public function first(): array
    {
        \Mago\confirm($this->first, "('TList.groups extends list<('V.groups extends mixed)>)");

        return $this->first;
    }

    /** @return V|null */
    public function one(): mixed
    {
        return $this->first[0] ?? null;
    }
}

/** @extends Groups<int, list<int>> */
final class Numbers extends Groups {}

function narrowed(mixed $value): void
{
    if (!$value instanceof Groups) {
        return;
    }

    \Mago\confirm($value->first(), 'list<mixed>');
    \Mago\confirm($value->first, 'list<mixed>');
    \Mago\confirm(Groups::$last, 'list<mixed>|null');
}

function inherited(mixed $value): void
{
    if (!$value instanceof Numbers) {
        return;
    }

    \Mago\confirm($value->first(), 'list<int>');
    \Mago\confirm($value->first, 'list<int>');
    \Mago\confirm($value->one(), 'int|null');
}
