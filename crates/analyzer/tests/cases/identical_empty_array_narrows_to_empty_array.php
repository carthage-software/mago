<?php

declare(strict_types=1);

function identical_empty_array_element(array &$metadata): void
{
    /** @mago-expect analysis:possibly-undefined-string-array-index */
    if ([] === $metadata['divisions']) {
        $metadata['divisions']['x'] = 'y';
    }
}

function not_identical_empty_array_exit(mixed $value): array
{
    if ([] !== $value) {
        return [];
    }

    $value['x'] = 'y';

    return $value;
}

function identical_empty_array_in_union(string|array $value): array
{
    if ([] === $value) {
        return $value;
    }

    return [];
}
