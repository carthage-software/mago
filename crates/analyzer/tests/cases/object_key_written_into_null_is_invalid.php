<?php

declare(strict_types=1);

/**
 * @param array<string, int>|null $values
 */
function object_key_written_into_nullable_array(?array $values, stdClass $key): void
{
    // @mago-expect analysis:invalid-array-index
    $values[$key] = 1;
}

function object_key_written_into_null(stdClass $key): void
{
    $values = null;
    // @mago-expect analysis:invalid-array-index
    $values[$key] = 1;
}

/**
 * @param array<string, int>|null $values
 */
function string_key_written_into_nullable_array(?array $values, string $key): void
{
    $values[$key] = 1;
}
