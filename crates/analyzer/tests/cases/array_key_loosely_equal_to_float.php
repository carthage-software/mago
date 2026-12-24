<?php

declare(strict_types=1);

function array_key_loosely_equal_take(int|string $value): void
{
    echo $value;
}

/**
 * @param array-key $key
 */
function array_key_loosely_equal_to_float(int|string $key): void
{
    if ($key == 1.0) {
        array_key_loosely_equal_take($key);
    }
}
