<?php

declare(strict_types=1);

final class NullsafeNumberComparison
{
    public int $count = 0;

    public function ok(): bool
    {
        return true;
    }
}

function nullsafe_greater_than_narrows_receiver(?NullsafeNumberComparison $value): bool
{
    // @mago-expect analysis:possibly-null-operand
    return $value?->count > 0 && $value->ok();
}

function nullsafe_reversed_less_than_narrows_receiver(?NullsafeNumberComparison $value): bool
{
    // @mago-expect analysis:possibly-null-operand
    return 0 < $value?->count && $value->ok();
}

function nullsafe_at_least_one_narrows_receiver(?NullsafeNumberComparison $value): bool
{
    // @mago-expect analysis:possibly-null-operand
    return $value?->count >= 1 && $value->ok();
}

function nullsafe_at_least_zero_keeps_receiver_nullable(?NullsafeNumberComparison $value): bool
{
    // @mago-expect analysis:possibly-null-operand,possible-method-access-on-null
    return $value?->count >= 0 && $value->ok();
}

function nullsafe_less_than_one_keeps_receiver_nullable(?NullsafeNumberComparison $value): bool
{
    // @mago-expect analysis:possibly-null-operand,possible-method-access-on-null
    return $value?->count < 1 && $value->ok();
}
