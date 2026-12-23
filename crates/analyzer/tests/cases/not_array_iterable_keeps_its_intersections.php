<?php

declare(strict_types=1);

interface NotArrayIterableHasName
{
    public function name(): string;
}

/**
 * @param iterable<int, string>&NotArrayIterableHasName $value
 */
function not_array_iterable_keeps_its_intersections(iterable $value): string
{
    if (is_array($value)) {
        return '';
    }

    return $value->name();
}
