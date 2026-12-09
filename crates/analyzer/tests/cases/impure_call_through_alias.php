<?php

declare(strict_types=1);

final class ImpureCallThroughAliasHolder
{
    public ?string $value = null;
    public ?ImpureCallThroughAliasHolder $child = null;

    public function reset(): void
    {
        $this->value = null;
    }
}

final class ImpureCallThroughAliasOther
{
    public function touch(): void {}
}

function impure_call_through_alias(ImpureCallThroughAliasHolder $holder): int
{
    $alias = $holder;
    if ($holder->value === null) {
        return 0;
    }

    $alias->reset();

    // @mago-expect analysis:possibly-null-argument
    return strlen($holder->value);
}

function impure_call_through_property_alias(ImpureCallThroughAliasHolder $holder): int
{
    $child = $holder->child;
    if ($child === null || $child->value === null) {
        return 0;
    }

    $holder->child?->reset();

    // @mago-expect analysis:possibly-null-argument
    return strlen($child->value);
}

function impure_call_on_unrelated_class(ImpureCallThroughAliasHolder $holder, ImpureCallThroughAliasOther $other): int
{
    if ($holder->value === null) {
        return 0;
    }

    $other->touch();

    return strlen($holder->value);
}
