<?php

declare(strict_types=1);

final class NullsafeCoalesceReader
{
    /** @return list<int> */
    public function info(): array
    {
        return [];
    }

    public function self(): self
    {
        return $this;
    }
}

/** @return list<int> */
function nullsafe_coalesce_in_if(): array
{
    if (rand(0, 1) === 1) {
        $r = new NullsafeCoalesceReader();
    }

    return $r?->info() ?? [];
}

/** @return list<int> */
function nullsafe_coalesce_chained(): array
{
    if (rand(0, 1) === 1) {
        $r = new NullsafeCoalesceReader();
    }

    return $r?->self()?->info() ?? [];
}
