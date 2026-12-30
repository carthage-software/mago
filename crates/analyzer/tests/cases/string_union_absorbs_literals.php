<?php

declare(strict_types=1);

/**
 * @param numeric-string $numeric
 * @param truthy-string $truthy
 */
function string_union_absorbs_literals(string $numeric, string $truthy, string $string, bool $a, bool $b): void
{
    if ($numeric) {
    } else {
    }

    \Mago\confirm($a ? $numeric : $string, 'string');
    \Mago\confirm($a ? ($b ? '0' : $truthy) : $string, 'string');
    \Mago\confirm($a ? '0' : $truthy, "string('0')|truthy-string");
}
