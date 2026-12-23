<?php

declare(strict_types=1);

/**
 * @param array<string, ?int> $values
 */
function unset_offset_of_nullable_generic_array_can_hold_null(array $values): null
{
    if (!isset($values['k']) && array_key_exists('k', $values)) {
        return $values['k'];
    }

    return null;
}
