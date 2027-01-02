<?php

declare(strict_types=1);

function write_a_shape(string $key): bool
{
    $values = [5 => 'a', 'k' => 'c'];
    $values[$key] = 'b';

    \Mago\confirm($values[5], "string('a')|string('b')");

    return $values[5] === 'a';
}

function write_a_list(string $key): bool
{
    $values = ['a'];
    $values[$key] = 'b';

    \Mago\confirm($values[0], "string('a')|string('b')");

    return $values[0] === 'a';
}
