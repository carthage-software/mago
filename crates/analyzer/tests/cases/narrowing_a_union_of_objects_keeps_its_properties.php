<?php

declare(strict_types=1);

abstract class OwningSide
{
    public ?string $inversed_by = null;
}

final class OneToOneSide extends OwningSide {}

final class ManyToManySide extends OwningSide {}

final class SeparateSide
{
    public ?string $inversed_by = null;
}

final class CountedSide
{
    public null|int|string $inversed_by = null;
}

function narrow_to_one_member(OneToOneSide|ManyToManySide $side): string
{
    if ($side->inversed_by !== null) {
        if ($side instanceof OneToOneSide) {
            return $side->inversed_by;
        }
    }

    return '';
}

function narrow_to_the_other_member(OneToOneSide|ManyToManySide $side): string
{
    if ($side->inversed_by !== null) {
        if (!$side instanceof OneToOneSide) {
            return $side->inversed_by;
        }
    }

    return '';
}

function narrow_a_union_of_unrelated_classes(OneToOneSide|SeparateSide $side): string
{
    if (null === $side->inversed_by) {
        return '';
    }

    return match (true) {
        $side instanceof OneToOneSide => $side->inversed_by,
        $side instanceof SeparateSide => $side->inversed_by,
    };
}

function narrow_to_a_class_with_another_property_type(OneToOneSide|CountedSide $side): string
{
    if ($side->inversed_by === 5) {
        return '';
    }

    if ($side instanceof OneToOneSide) {
        return $side->inversed_by; // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    }

    return '';
}
