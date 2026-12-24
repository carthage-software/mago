<?php

declare(strict_types=1);

function past_minimum(): float
{
    $i = PHP_INT_MIN;
    $i--;

    return $i;
}

function past_maximum(): float
{
    $i = PHP_INT_MAX;
    $i++;

    return $i;
}
