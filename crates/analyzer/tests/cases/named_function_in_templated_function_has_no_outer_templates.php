<?php

declare(strict_types=1);

/**
 * @template T of int
 *
 * @param T $x
 */
function named_function_in_templated_function(mixed $x): int
{
    /**
     * @param T $value
     */
    function named_function_in_templated_function_inner(mixed $value): void
    {
        echo 'inner';
    }

    $double = /** @param T $value */ static fn (mixed $value): int => $value * 2;

    return $double($x);
}
