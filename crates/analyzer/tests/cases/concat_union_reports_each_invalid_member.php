<?php

declare(strict_types=1);

final class ConcatUnionCart {}

final class ConcatUnionName
{
    public function __toString(): string
    {
        return 'name';
    }
}

/**
 * @param array<string, int>|ConcatUnionCart $array_or_cart
 */
function concat_union_reports_each_invalid_member(
    int|ConcatUnionCart $int_or_cart,
    array|ConcatUnionCart $array_or_cart,
    int|ConcatUnionName $int_or_name,
): void {
    // @mago-expect analysis:possibly-invalid-operand
    echo 'b: ' . $int_or_cart;
    // @mago-expect analysis:array-to-string-conversion,invalid-operand
    echo 'c: ' . $array_or_cart;
    // @mago-expect analysis:implicit-to-string-cast
    echo 'g: ' . $int_or_name;
}
