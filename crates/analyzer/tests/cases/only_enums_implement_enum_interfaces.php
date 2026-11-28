<?php

declare(strict_types=1);

function only_enums_backed(BackedEnum|DateTime $x): int|string
{
    if ($x instanceof BackedEnum) {
        return $x->value;
    }

    return $x->getTimestamp();
}

function only_enums_unit(UnitEnum|ArrayObject $x): string
{
    if ($x instanceof UnitEnum) {
        return $x->name;
    }

    return (string) $x->count();
}

final class OnlyEnumsFinal {}

function only_enums_final(OnlyEnumsFinal $x): void
{
    if ($x instanceof UnitEnum) {
        echo 'never';
    }
}
