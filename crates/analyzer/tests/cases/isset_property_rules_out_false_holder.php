<?php

declare(strict_types=1);

final class IssetPropertyInner
{
    public ?int $number = null;
    public string $name = '';
}

final class IssetPropertyOuter
{
    public IssetPropertyInner|false $inner = false;
}

function isset_property_rules_out_false_holder(IssetPropertyOuter $outer): string
{
    return isset($outer->inner->number) ? $outer->inner->name : '';
}
