<?php

declare(strict_types=1);

/**
 * @param array<string, int> $values
 *
 * @return non-empty-array<string, int>
 */
function array_is_list_rejected(array $values): array
{
    if (array_is_list($values)) {
        return ['a' => 1];
    }

    return $values;
}

/**
 * @param array{name?: string} $values
 */
function array_is_list_rejected_shape(array $values): string
{
    if (!array_is_list($values)) {
        return $values['name'];
    }

    return '';
}
