<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $value
 *
 * @return resource|null
 */
function is_resource_on_template(mixed $value)
{
    if (is_resource($value)) {
        return $value;
    }

    return null;
}
