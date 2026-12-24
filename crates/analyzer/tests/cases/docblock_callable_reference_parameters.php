<?php

declare(strict_types=1);

/**
 * @return callable(int&): void
 */
function docblock_callable_reference_parameters_unnamed(): callable
{
    return static function (int &$value): void {
        $value++;
    };
}

/**
 * @param callable($key, &$value): void $callback
 */
function docblock_callable_reference_parameters_untyped(callable $callback): void
{
    $value = 1;
    // @mago-expect analysis:mixed-assignment
    $callback('key', $value);
}
