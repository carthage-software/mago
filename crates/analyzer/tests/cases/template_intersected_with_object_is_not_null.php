<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T&Countable $value
 *
 * @return T&Countable
 */
function countable($value)
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $value ?? 0;
}
