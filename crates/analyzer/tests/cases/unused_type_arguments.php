<?php

declare(strict_types=1);

namespace UnusedTypeArguments;

/** @param float<0, 1> $ratio */
function scale(float $ratio): float
{
    \Mago\confirm($ratio, 'float');

    return $ratio;
}

/** @param list<int, string> $numbers */
function sum(array $numbers): int
{
    \Mago\confirm($numbers, 'list<int>');

    return array_sum($numbers);
}
