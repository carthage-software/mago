<?php

declare(strict_types=1);

/**
 * @return positive-int
 */
function strlen_of_non_empty_string(string $value): int
{
    if ($value === '') {
        return 1;
    }

    return strlen($value);
}
