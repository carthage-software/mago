<?php

declare(strict_types=1);

final class NullsafeChainBox
{
    public function count(): int
    {
        return 1;
    }
}

final class NullsafeChainHolder
{
    public ?NullsafeChainBox $maybe = null;
}

function nullsafe_chain_needs_int(int $value): void
{
    echo $value;
}

function nullsafe_chain(?NullsafeChainHolder $holder): void
{
    // @mago-expect analysis:possible-method-access-on-null,possibly-null-argument
    nullsafe_chain_needs_int($holder?->maybe->count());
}
