<?php

declare(strict_types=1);

class SubclassBase
{
    final public function __construct() {}
}

class SubclassChild extends SubclassBase
{
}

class SubclassOther
{
}

enum SubclassEnum
{
    case One;
}

function subclass_takes_base(SubclassBase $base): void
{
    echo $base::class;
}

/**
 * @param class-string<SubclassBase> $name
 */
function subclass_takes_name(string $name): void
{
    echo $name;
}

/**
 * @param class-string<SubclassBase> $name
 */
function subclass_negations(
    SubclassBase $base,
    SubclassBase|SubclassOther $either,
    string $name,
    DateTimeInterface $date,
    SubclassEnum $case,
): void {
    if (!is_subclass_of($base, SubclassBase::class)) {
        subclass_takes_base($base);
    }

    if (!is_subclass_of($either, SubclassBase::class) && $either instanceof SubclassBase) {
        subclass_takes_base($either);
    }

    if (!is_subclass_of($name, SubclassBase::class)) {
        subclass_takes_name($name);
    }

    if (!is_subclass_of($date, DateTime::class) && $date instanceof DateTime) {
        echo $date->format('Y');
    }

    if (!is_subclass_of($case, SubclassEnum::class)) {
        echo $case->name;
    }
}

function subclass_child_always_passes(SubclassChild $child): void
{
    if (is_subclass_of($child, SubclassBase::class)) {
        subclass_takes_base($child);
    }
}

function subclass_guard(string $name): SubclassBase
{
    if (!is_subclass_of($name, SubclassBase::class, true)) {
        return new SubclassBase();
    }

    return new $name();
}
