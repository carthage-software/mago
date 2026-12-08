<?php

declare(strict_types=1);

/**
 * @param array{a: int, b: string}|array{} $shape
 */
function truthy_check_early_return(array $shape): string
{
    if (!$shape) {
        return '';
    }

    return $shape['b'];
}

/**
 * @param array{a: int, b: string}|array{} $shape
 */
function truthy_check_if(array $shape): int
{
    if ($shape) {
        return $shape['a'];
    }

    return 0;
}

/**
 * @param array{a: int, b: string}|array{} $shape
 */
function truthy_check_not_empty(array $shape): string
{
    return !empty($shape) ? $shape['b'] : '';
}
