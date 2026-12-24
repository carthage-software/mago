<?php

declare(strict_types=1);

/**
 * @template T of callable
 *
 * @param T $callable
 */
function is_scalar_of_callable_template(callable $callable): string
{
    if (is_scalar($callable)) {
        return $callable;
    }

    return '';
}

function is_scalar_of_callable(callable $callable): string
{
    if (is_scalar($callable)) {
        return $callable;
    }

    return '';
}
