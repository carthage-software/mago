<?php

declare(strict_types=1);

/**
 * @param array{x: array{y: int}}|int $value
 */
function nested_isset_keeps_scalar_alternative_of_parent(array|int $value): null
{
    if (!isset($value['x']['y'])) {
        return $value['x'];
    }

    return null;
}
