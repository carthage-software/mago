<?php

declare(strict_types=1);

/**
 * @param callable(string): void $callback
 */
function closure_parameter_null_default_keeps_null(callable $callback): void
{
    $callback('x');
}

closure_parameter_null_default_keeps_null(static function ($value = null): void {
    echo strlen($value ?? '');
});
