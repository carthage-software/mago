<?php

declare(strict_types=1);

/** @param ($as_int is true ? (callable(int): void) : (callable(string): void)) $callback */
function each_value(callable $callback, bool $as_int = false): void
{
    // @mago-expect analysis:invalid-argument(2)
    $as_int ? $callback(1) : $callback('a');
}

function left_out_flag_has_its_default(): void
{
    each_value(static function ($value): void {
        echo strtoupper($value);
    });
}
