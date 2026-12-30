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
    // @mago-expect analysis:docblock-type-contradiction(2)
    if (is_array($value)) {
        return '';
    }

    return $value->name();
}
