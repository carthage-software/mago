<?php

declare(strict_types=1);

/**
 * @return 3
 */
function keyed_literal_sum(): int
{
    return array_sum(['a' => 1, 'b' => 2]);
}

/**
 * @return 0
 */
function empty_literal_sum(): int
{
    return array_sum([]);
}

/**
 * @return 5
 */
function list_literal_sum(): int
{
    return array_sum([1, true, null, false, 3]);
}
