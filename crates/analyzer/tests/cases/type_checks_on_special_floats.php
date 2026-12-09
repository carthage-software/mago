<?php

declare(strict_types=1);

/**
 * @param nan-float $value
 *
 * @return true
 */
function nan_is_float(float $value): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return is_float($value);
}

/**
 * @param positive-infinite-float $value
 *
 * @return true
 */
function infinity_is_numeric(float $value): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return is_numeric($value);
}
