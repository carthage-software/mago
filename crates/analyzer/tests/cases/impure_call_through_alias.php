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

function impure_call_on_another_object_of_the_same_class(
    ImpureCallThroughAliasHolder $first,
    ImpureCallThroughAliasHolder $second,
): int {
    if ($first->value === null) {
        return 0;
    }

    $second->reset();

    return strlen($first->value);
}

function impure_call_through_alias_chain(ImpureCallThroughAliasHolder $holder): int
{
    $first = $holder;
    $second = $first;
    if ($holder->value === null) {
        return 0;
    }

    $second->reset();

    // @mago-expect analysis:possibly-null-argument
    return strlen($holder->value);
}

function impure_call_on_original_forgets_alias(ImpureCallThroughAliasHolder $holder): int
{
    $alias = $holder;
    if ($alias->value === null) {
        return 0;
    }

    $holder->reset();

    // @mago-expect analysis:possibly-null-argument
    return strlen($alias->value);
}

function impure_call_through_reassigned_alias(ImpureCallThroughAliasHolder $holder): int
{
    $alias = $holder;
    $alias = new ImpureCallThroughAliasHolder();
    if ($holder->value === null) {
        return 0;
    }

    $alias->reset();

    return strlen($holder->value);
}
