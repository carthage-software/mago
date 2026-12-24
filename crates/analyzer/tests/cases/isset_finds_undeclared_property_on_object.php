<?php

declare(strict_types=1);

class IssetFoundPropertyHolder
{
    public string $a = '';
}

final class IssetFoundPropertyFinalHolder
{
    public string $a = '';
}

function isset_finds_undeclared_property(IssetFoundPropertyHolder $holder): void
{
    if (isset($holder->zz)) {
        $holder->zz = 'x';
    }
}

function property_exists_finds_undeclared_property(IssetFoundPropertyHolder $holder): void
{
    if (property_exists($holder, 'zz')) {
        $holder->zz = 'x';
    }
}

function negated_property_exists_does_not_find_it(IssetFoundPropertyHolder $holder): void
{
    if (!property_exists($holder, 'zz')) {
        // @mago-expect analysis:non-existent-property
        $holder->zz = 'x';
    }
}

function isset_on_final_class_without_the_property(IssetFoundPropertyFinalHolder $holder): bool
{
    // @mago-expect analysis:non-existent-property
    return isset($holder->zz);
}
