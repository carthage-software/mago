<?php

declare(strict_types=1);

/**
 * @param 1|10 $value
 */
function min_max_of_array_cover_every_element(int $value): bool
{
    $smallest = min([$value, 5]);
    $largest = max([$value, 5]);

    return $smallest === 5 || $largest === 5;
}
