<?php

declare(strict_types=1);

/**
 * @template T of 1.5
 *
 * @param T $value
 */
function float_template_compare(float $value): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $value < 2.0;
}

/**
 * @template T of 1.5
 *
 * @param T $value
 */
function float_template_identical(float $value): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $value === 1.5;
}
