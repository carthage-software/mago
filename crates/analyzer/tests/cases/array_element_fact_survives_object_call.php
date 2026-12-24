<?php

declare(strict_types=1);

final class ArrayElementFactBox
{
    public int $count = 0;
}

function array_element_fact_touch(ArrayElementFactBox $box): void
{
    $box->count++;
}

/**
 * @param array<string, int|string> $values
 */
function array_element_fact_survives_object_call(array $values, string $key, ArrayElementFactBox $box): int
{
    if (!isset($values[$key]) || !is_int($values[$key])) {
        return 0;
    }

    array_element_fact_touch($box);

    return $values[$key];
}

