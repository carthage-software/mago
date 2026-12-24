<?php

declare(strict_types=1);

/**
 * @param list{0: string, 1?: string, 2?: string} $parts
 */
function list_count_not_one(array $parts): string
{
    if (count($parts) === 1) {
        return '';
    }

    return $parts[1];
}

/**
 * @param list{0: string, 1?: string, 2?: string} $parts
 */
function list_count_not_two_keeps_optional_items(array $parts): string
{
    if (count($parts) === 2) {
        return $parts[1];
    }

    return $parts[2] ?? $parts[0];
}
