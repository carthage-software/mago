<?php

declare(strict_types=1);

final class PropertyWriteOnPossibleAlias
{
    public ?string $value = null;
}

function property_write_on_possible_alias_keeps_type(
    PropertyWriteOnPossibleAlias $object,
    PropertyWriteOnPossibleAlias $other,
): int {
    if ($object->value === null) {
        return 0;
    }

    $other->value = 'a';

    return strlen($object->value);
}

function property_write_on_possible_alias_adds_null(
    PropertyWriteOnPossibleAlias $object,
    PropertyWriteOnPossibleAlias $other,
): int {
    if ($object->value === null) {
        return 0;
    }

    $other->value = null;

    // @mago-expect analysis:possibly-null-argument
    return strlen($object->value);
}
