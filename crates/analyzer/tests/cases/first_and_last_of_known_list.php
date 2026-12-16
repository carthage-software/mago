<?php

declare(strict_types=1);

/**
 * @param 1 $first
 * @param 'x' $last
 * @param 1 $reset
 * @param 'x' $end
 */
function known_list_takes(int $first, string $last, int $reset, string $end): void
{
    echo $first . $last . $reset . $end;
}

function known_list_calls(): void
{
    $list = [1, 'x'];
    $other = [1, 'x'];

    known_list_takes(array_first([1, 'x']), array_last([1, 'x']), reset($list), end($other));
}
