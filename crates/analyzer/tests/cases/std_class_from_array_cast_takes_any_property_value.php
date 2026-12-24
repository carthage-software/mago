<?php

declare(strict_types=1);

function std_class_cast_write(): string
{
    $s = (object) ['r' => []];
    $s->r = 'a';

    return $s->r;
}

function std_class_cast_new_property(): int
{
    $s = (object) ['r' => []];
    $s->count = 1;

    return $s->count;
}

final class StdClassCastDeclared
{
    public int $r = 0;
}

function std_class_declared_property_still_checked(StdClassCastDeclared $declared): void
{
    $declared->r = 'a';
}
