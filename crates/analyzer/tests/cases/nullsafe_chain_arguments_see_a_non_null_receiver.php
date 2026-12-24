<?php

declare(strict_types=1);

final class NullsafeChainReceiver
{
    public string $field = 'Y';

    public ?NullsafeChainReceiver $next = null;

    public function echo(string $s): string
    {
        return $s;
    }

    public function self(): self
    {
        return $this;
    }
}

function nullsafe_chain_direct(?NullsafeChainReceiver $e): ?string
{
    return $e?->echo($e->field);
}

function nullsafe_chain_method(?NullsafeChainReceiver $e): ?string
{
    return $e?->self()->echo($e->field);
}

function nullsafe_chain_property(?NullsafeChainReceiver $e): ?string
{
    return $e?->next->echo($e->field);
}

function nullsafe_chain_not_skipped(?NullsafeChainReceiver $e): string
{
    return ($e ?? new NullsafeChainReceiver())->echo($e->field);
}
