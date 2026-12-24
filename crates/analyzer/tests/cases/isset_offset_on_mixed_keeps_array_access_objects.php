<?php

declare(strict_types=1);

function isset_offset_on_mixed(mixed $value): string
{
    if (isset($value['a'])) {
        if ($value instanceof ArrayAccess) {
            return 'object';
        }

        return 'array';
    }

    return 'none';
}

function not_empty_offset_on_mixed(mixed $value): string
{
    if (!empty($value['a'])) {
        if ($value instanceof ArrayAccess) {
            return 'object';
        }

        return 'array';
    }

    return 'none';
}
