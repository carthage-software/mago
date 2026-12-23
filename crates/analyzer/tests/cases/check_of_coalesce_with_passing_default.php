<?php

declare(strict_types=1);

/**
 * @param array{k?: int|string} $values
 */
function failed_check_of_coalesce_with_passing_default(array $values): int
{
    if (!is_string($values['k'] ?? '')) {
        return $values['k'];
    }

    return 0;
}

function passed_check_of_coalesce_with_passing_default(?int $value): int
{
    if (is_string($value ?? '')) {
        return 0;
    }

    return $value;
}
