<?php

declare(strict_types=1);

function string_key_may_overwrite_integer_key(string $key): string
{
    $values = [5 => 'a', $key => 'b'];
    if ($values[5] === 'a') {
        return 'a';
    }

    return 'b';
}

/**
 * @param 'foo'|'bar' $key
 */
function string_key_may_overwrite_integer_key_literal(string $key): string
{
    $values = [5 => 'a', $key => 'b'];

    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:redundant-condition
    if ($values[5] === 'a') {
        return 'a';
    }

    return 'b';
}
