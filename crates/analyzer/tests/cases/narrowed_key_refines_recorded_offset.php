<?php

declare(strict_types=1);

function narrowed_key_refines_recorded_offset_take(string $value): void
{
    echo $value;
}

/**
 * @param array{foo: ?string, bar: int} $values
 * @param 'foo'|'bar' $key
 */
function narrowed_key_refines_recorded_offset(array $values, string $key): void
{
    if ($values[$key] !== null && $key === 'foo') {
        narrowed_key_refines_recorded_offset_take($values[$key]);
    }

    if ($values[$key] !== null) {
        if ($key === 'foo') {
            narrowed_key_refines_recorded_offset_take($values[$key]);
        }
    }
}
