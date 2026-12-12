<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function finally_try_only(mixed $first, mixed $second): void
{
    try {
        if (!is_string($first) && !is_int($second)) {
            throw new RuntimeException('Missing.');
        }
    } finally {
        if (is_string($first) || is_int($second)) {
            echo 'checked';
        }
    }
}

function finally_entry_fact(mixed $value): void
{
    if (!is_string($value)) {
        return;
    }

    try {
        echo strlen($value);
    } finally {
        // @mago-expect analysis:redundant-type-comparison,redundant-condition
        if (is_string($value)) {
            echo 'still a string';
        }
    }
}
