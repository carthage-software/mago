<?php

declare(strict_types=1);

function issue_2838_takes_int(int $value): void
{
    echo $value;
}

/**
 * @param array{a: int, b: string} $shape
 * @param list{int, int} $pair
 * @param array{a: int, b?: string} $optional
 */
function issue_2838_known_counts(array $shape, array $pair, array $optional): void
{
    $sets = ['a', 1, 'b', 2];
    issue_2838_takes_int(count($sets) / 2);
    issue_2838_takes_int(sizeof($pair) / 2);

    /** @var 2 $shape_count */
    $shape_count = count($shape);
    /** @var int<1, 2> $optional_count */
    $optional_count = count($optional);
    /** @var 0 $empty_count */
    $empty_count = count([]);

    echo $shape_count + $optional_count + $empty_count;

    if (count($sets) === 3) {
        echo 'never';
    }
}
