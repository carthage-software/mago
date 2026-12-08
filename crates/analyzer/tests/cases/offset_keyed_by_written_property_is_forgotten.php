<?php

declare(strict_types=1);

final class Holder
{
    public int $pos = 0;
}

final class Cursor
{
    private int $pos = 0;

    public function __construct(
        private readonly int $start,
    ) {}

    /** @param array<int, string|null> $items */
    public function after_own_method(array $items): string
    {
        if ($items[$this->pos] === null) {
            return '';
        }

        $this->advance();

        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $items[$this->pos];
    }

    /** @param array<int, string|null> $items */
    public function after_closure(array $items): string
    {
        if ($items[$this->pos] === null) {
            return '';
        }

        $advance = function (): void {
            $this->pos++;
        };
        $advance();

        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $items[$this->pos];
    }

    /** @param array<int, string|null> $items */
    public function after_closure_writing_captured(array $items, Holder $holder): string
    {
        if ($items[$holder->pos] === null) {
            return '';
        }

        $advance = function () use ($holder): void {
            $holder->pos = 1;
        };
        $advance();

        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $items[$holder->pos];
    }

    /** @param array<int, string|null> $items */
    public function readonly_key(array $items): string
    {
        if ($items[$this->start] === null) {
            return '';
        }

        $this->advance();

        return $items[$this->start];
    }

    private function advance(): void
    {
        $this->pos++;
    }
}

/** @param array<int, string|null> $items */
function after_increment(array $items, Holder $holder): string
{
    if ($items[$holder->pos] === null) {
        return '';
    }

    $holder->pos++;

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return $items[$holder->pos];
}

/** @param array<int, string|null> $items */
function after_decrement(array $items, Holder $holder): string
{
    if ($items[$holder->pos] === null) {
        return '';
    }

    --$holder->pos;

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return $items[$holder->pos];
}
