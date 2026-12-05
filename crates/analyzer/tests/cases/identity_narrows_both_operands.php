<?php

declare(strict_types=1);

interface A
{
}

interface B
{
}

function takes_a(A $_a): void
{
}

function objects(A $x, B $y): void
{
    if ($x === $y) {
        takes_a($y);
    }
}

/**
 * @param list<A> $x
 * @param list<B> $y
 */
function lists(array $x, array $y): void
{
    if ($x === $y) {
        foreach ($y as $item) {
            takes_a($item);
        }
    }
}
