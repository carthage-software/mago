<?php

declare(strict_types=1);

/** @return non-falsy-string */
function get_debug_type_name(mixed $value): string
{
    return get_debug_type($value);
}
