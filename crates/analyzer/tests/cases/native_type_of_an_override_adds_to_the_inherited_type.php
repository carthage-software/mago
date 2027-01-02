<?php

declare(strict_types=1);

interface OverriddenContract
{
    /** @return string */
    public function name();

    /** @return non-empty-string */
    public function key();

    /** @return static */
    public function with();

    /** @return iterable<int, string> */
    public function rows();

    /** @return string */
    public function id();

    /** @return array{a: int} */
    public function row();
}

final class OverridingContract implements OverriddenContract
{
    public function name(): ?string
    {
        return null;
    }

    public function key(): int|string
    {
        return 1;
    }

    public function with(): ?self
    {
        return null;
    }

    public function rows(): array|Traversable|null
    {
        return null;
    }

    public function id(): string
    {
        return 'a';
    }

    public function row(): ?array
    {
        return null;
    }
}

function overriding_contract(OverridingContract $value): void
{
    \Mago\confirm($value->name(), 'null|string');
    \Mago\confirm($value->key(), 'int|non-empty-string');
    \Mago\confirm($value->with(), 'OverridingContract|null');
    \Mago\confirm($value->id(), 'string');
    \Mago\confirm($value->row(), 'array{\'a\': int}|null');
}
