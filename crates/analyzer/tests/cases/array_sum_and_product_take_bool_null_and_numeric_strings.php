<?php

declare(strict_types=1);

/**
 * @param list<int|bool|null> $values
 */
function sum_flags(array $values): int
{
    return array_sum($values) + array_product($values);
}

function sum_numeric_strings(): float|int
{
    return array_sum(['1.5', '2', 3]) + array_product(['2.5', 2]);
}
